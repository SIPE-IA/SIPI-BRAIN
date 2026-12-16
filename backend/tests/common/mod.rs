#![allow(dead_code)]

pub mod fake_claude;
pub mod postgres;

use std::path::PathBuf;

use argon2::{Argon2, password_hash::PasswordHasher};
use axum::{Router, body::Body, http::Request};
use http_body_util::BodyExt;
use postgres::IsolatedTestDb;
use serde_json::{Value, json};
use sqlx::{Column, PgPool, Row, TypeInfo, ValueRef};
use tower::ServiceExt;

pub const ORIGIN: &str = "http://127.0.0.1:8080";
pub const PASSWORD: &str = "Synthetic-test-only-42!";

pub struct TestClient {
    pub root: PathBuf,
    pub db: IsolatedTestDb,
    pub pool: PgPool,
    pub router: Router,
    pub cookie: String,
    pub csrf: String,
}

pub struct Reply {
    pub status: u16,
    pub body: Value,
    pub cookie_header: String,
}

impl TestClient {
    pub async fn knowledge() -> Self {
        let mut client = Self::new().await;
        client.session().await;
        client.seed_accounts().await;
        sqlx::query("INSERT INTO wiki_assignments(user_id,wiki_id,assigned_by,assigned_at) VALUES('two','insight','admin','2026-11-16T00:00:00Z')")
            .execute(&client.pool)
            .await
            .unwrap();
        client.login("one").await;
        client
    }

    pub async fn fork(&self, username: &str) -> Self {
        let pool = self.db.open_pool().await;
        let router = sipibrain::api::application(pool.clone(), ORIGIN, &self.root)
            .await
            .unwrap();
        let mut client = Self {
            root: self.root.clone(),
            db: self.db.clone(),
            pool,
            router,
            cookie: String::new(),
            csrf: String::new(),
        };
        client.session().await;
        client.login(username).await;
        client
    }

    pub async fn post(&mut self, path: &str, body: Value) -> Reply {
        self.request("POST", path, body, Some(ORIGIN), true).await
    }

    pub async fn patch(&mut self, path: &str, body: Value) -> Reply {
        self.request("PATCH", path, body, Some(ORIGIN), true).await
    }

    pub async fn get(&mut self, path: &str) -> Reply {
        self.request("GET", path, Value::Null, None, false).await
    }

    pub async fn source(&mut self, body: &str) -> Value {
        let reply = self.post("/api/wikis/insight/sources",json!({"body":body,"origin_kind":"selected_text","origin_ref":"synthetic fixture","project_id":null})).await;
        assert_eq!(
            reply.status, 201,
            "selected original source must be persisted"
        );
        reply.body
    }

    pub async fn record(&mut self, body: &str, sources: Vec<String>) -> Value {
        let reply = self.post("/api/wikis/insight/records",json!({"submission_id":uuid::Uuid::new_v4().to_string(),"kind":"prompt","title":"Synthetic prompt","body_markdown":body,"project_id":null,"client_id":null,"epistemic_kind":"assumption","source_ids":sources})).await;
        assert_eq!(
            reply.status, 201,
            "ordinary assigned contribution must commit"
        );
        reply.body
    }

    pub async fn business_snapshot(&self) -> Value {
        let mut snapshot = serde_json::Map::new();
        for (table, order_by) in [
            ("agents", "id COLLATE \"C\""),
            ("wikis", "id COLLATE \"C\""),
            (
                "wiki_assignments",
                "user_id COLLATE \"C\", wiki_id COLLATE \"C\"",
            ),
            ("clients", "id COLLATE \"C\""),
            ("projects", "id COLLATE \"C\""),
            ("records", "id COLLATE \"C\""),
            ("revisions", "id COLLATE \"C\""),
            ("original_sources", "id COLLATE \"C\""),
            (
                "source_references",
                "revision_id COLLATE \"C\", source_id COLLATE \"C\"",
            ),
            (
                "record_links",
                "source_record_id COLLATE \"C\", target_record_id COLLATE \"C\", relation COLLATE \"C\"",
            ),
            (
                "record_submissions",
                "author_id COLLATE \"C\", submission_id COLLATE \"C\"",
            ),
            ("wiki_maintenance", "wiki_id COLLATE \"C\""),
            ("knowledge_reviews", "sequence"),
            ("edit_proposals", "id COLLATE \"C\""),
            ("edit_conflicts", "id COLLATE \"C\""),
            (
                "conflict_candidates",
                "conflict_id COLLATE \"C\", proposal_id COLLATE \"C\"",
            ),
            ("conflict_resolutions", "id COLLATE \"C\""),
        ] {
            let rows = sqlx::query(&format!("SELECT * FROM {table} ORDER BY {order_by}"))
                .fetch_all(&self.pool)
                .await
                .unwrap();
            let values = rows
                .iter()
                .map(|row| {
                    let mut object = serde_json::Map::new();
                    for column in row.columns() {
                        let raw = row.try_get_raw(column.ordinal()).unwrap();
                        let value = if raw.is_null() {
                            Value::Null
                        } else {
                            match raw.type_info().name() {
                                "BOOL" => json!(row.get::<bool, _>(column.ordinal())),
                                "INT4" => json!(row.get::<i32, _>(column.ordinal())),
                                "INT8" => json!(row.get::<i64, _>(column.ordinal())),
                                _ => json!(row.get::<String, _>(column.ordinal())),
                            }
                        };
                        object.insert(column.name().into(), value);
                    }
                    Value::Object(object)
                })
                .collect();
            snapshot.insert(table.into(), Value::Array(values));
        }
        Value::Object(snapshot)
    }

    pub async fn new() -> Self {
        let root = tempfile::Builder::new()
            .prefix("sipibrain-test-")
            .tempdir()
            .unwrap()
            .keep();
        std::fs::write(root.join("index.html"), "<div id=app>fixture</div>").unwrap();
        let (db, pool) = IsolatedTestDb::new_migrated().await;
        let router = sipibrain::api::application(pool.clone(), ORIGIN, &root)
            .await
            .unwrap();
        Self {
            root,
            db,
            pool,
            router,
            cookie: String::new(),
            csrf: String::new(),
        }
    }

    pub async fn reopen(&mut self) {
        self.pool.close().await;
        self.pool = self.db.open_pool().await;
        self.router = sipibrain::api::application(self.pool.clone(), ORIGIN, &self.root)
            .await
            .unwrap();
    }

    pub async fn request(
        &mut self,
        method: &str,
        path: &str,
        body: Value,
        origin: Option<&str>,
        csrf: bool,
    ) -> Reply {
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json");
        if !self.cookie.is_empty() {
            builder = builder.header("cookie", &self.cookie);
        }
        if let Some(origin) = origin {
            builder = builder.header("origin", origin);
        }
        if csrf {
            builder = builder.header("X-CSRF-Token", &self.csrf);
        }
        let body = if method == "GET" {
            Body::empty()
        } else {
            Body::from(body.to_string())
        };
        let response = self
            .router
            .clone()
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status().as_u16();
        let cookie_header = response
            .headers()
            .get("set-cookie")
            .map(|v| v.to_str().unwrap().to_owned())
            .unwrap_or_default();
        if !cookie_header.is_empty() {
            self.cookie = cookie_header.split(';').next().unwrap().to_owned();
        }
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| json!({"non_json": String::from_utf8_lossy(&bytes)}));
        Reply {
            status,
            body,
            cookie_header,
        }
    }

    pub async fn session(&mut self) -> Reply {
        let reply = self
            .request("GET", "/api/session", Value::Null, None, false)
            .await;
        assert_eq!(
            reply.status, 200,
            "GET /api/session must establish prelogin session"
        );
        self.csrf = reply.body["csrf_token"].as_str().unwrap().to_owned();
        reply
    }

    pub async fn login(&mut self, username: &str) -> Reply {
        let reply = self
            .request(
                "POST",
                "/api/login",
                json!({"username":username,"password":PASSWORD}),
                Some(ORIGIN),
                true,
            )
            .await;
        assert_eq!(
            reply.status, 200,
            "login must authenticate an active seeded user"
        );
        self.csrf = reply.body["csrf_token"].as_str().unwrap().to_owned();
        reply
    }

    pub async fn seed_accounts(&self) {
        let hash = Argon2::default()
            .hash_password(PASSWORD.as_bytes())
            .unwrap()
            .to_string();
        for (id, role) in [
            ("admin", "admin"),
            ("one", "programmer"),
            ("two", "programmer"),
        ] {
            sqlx::query(
                "INSERT INTO users(id,username,password_hash,active,role) VALUES($1,$2,$3,true,$4)",
            )
            .bind(id)
            .bind(id)
            .bind(&hash)
            .bind(role)
            .execute(&self.pool)
            .await
            .unwrap();
        }
        for id in ["insight", "estimator"] {
            sqlx::query("INSERT INTO agents(id,name,active) VALUES($1,$2,true)")
                .bind(id)
                .bind(id)
                .execute(&self.pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO wikis(id,agent_id,name) VALUES($1,$2,$3)")
                .bind(id)
                .bind(id)
                .bind(id)
                .execute(&self.pool)
                .await
                .unwrap();
        }
        sqlx::query("INSERT INTO wiki_assignments(user_id,wiki_id,assigned_by,assigned_at) VALUES('one','insight','admin','2026-11-16T00:00:00Z')")
            .execute(&self.pool)
            .await
            .unwrap();
    }

    pub async fn assignment_count(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM wiki_assignments")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

/// Loopback stand-in for SIPI Nexus: answers `/health/ready` with 200 while `up` is true, 503 otherwise.
pub struct FakeNexus {
    pub url: String,
    pub up: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl FakeNexus {
    pub async fn start() -> Self {
        use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let up = Arc::new(AtomicBool::new(true));
        let flag = up.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else { return };
                let status = if flag.load(Ordering::SeqCst) { "200 OK" } else { "503 Service Unavailable" };
                let mut buf = [0u8; 1024];
                let _ = socket.read(&mut buf).await;
                let _ = socket
                    .write_all(format!("HTTP/1.1 {status}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").as_bytes())
                    .await;
            }
        });
        Self { url, up }
    }

    pub fn set_up(&self, value: bool) {
        self.up.store(value, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Saves a fresh `connected` status, as the running server would, for tests that spawn the stdio process.
pub async fn mark_nexus_connected(pool: &PgPool) {
    sqlx::query(
        "UPDATE nexus_connection SET url = 'http://127.0.0.1:1/', status = 'connected', last_checked_at = $1 WHERE id = 1",
    )
    .bind(sipibrain::db::now())
    .execute(pool)
    .await
    .unwrap();
}
