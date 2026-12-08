use crate::common::{Reply, TestClient};
use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

pub const RECORDS: &str = "/api/agent-memory/v1/records";

pub struct Fixture {
    pub client: TestClient,
    // Remove this path after the client's SQLite handles have been dropped.
    _root: tempfile::TempDir,
}

impl Fixture {
    pub async fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let client = TestClient {
            root: root.path().to_owned(),
            pool: sipibrain::db::open(&root.path().join("test.db"))
                .await
                .unwrap(),
            router: axum::Router::new(),
            cookie: String::new(),
            csrf: String::new(),
        };
        std::fs::write(root.path().join("index.html"), "synthetic").unwrap();
        let router =
            sipibrain::api::application(client.pool.clone(), crate::common::ORIGIN, root.path())
                .await
                .unwrap();
        let client = TestClient { router, ..client };
        client.seed_accounts().await;
        sqlx::raw_sql("
            INSERT INTO users (id,username,password_hash,active,role,insight_technical_author) SELECT 'insight-author','insight-author',password_hash,0,'programmer',1 FROM users WHERE id='one';
            INSERT INTO clients VALUES ('client-a','Synthetic A'),('client-b','Synthetic B');
            INSERT INTO projects VALUES ('project-a','Portal','client-a'),('project-other','Other','client-a'),('project-b','Portal','client-b');
            INSERT INTO original_sources (id,wiki_id,body,content_hash,origin_kind,origin_ref,project_id,contributor_id,received_at) VALUES
                ('source-a','insight','Synthetic decision A','hash-a','fixture','fixture-a','project-a','one','2026-11-21'),
                ('source-other','insight','Synthetic decision other','hash-other','fixture','fixture-other','project-other','one','2026-11-21'),
                ('source-b','insight','Synthetic decision B','hash-b','fixture','fixture-b','project-b','one','2026-11-21'),
                ('source-foreign','estimator','Synthetic foreign decision','hash-foreign','fixture','fixture-foreign','project-a','one','2026-11-21');
            INSERT INTO users (id,username,password_hash,active,role,insight_technical_author) SELECT 'estimator-author','estimator-author',password_hash,0,'programmer',1 FROM users WHERE id='one';
            INSERT INTO insight_principals VALUES ('insight','insight-author'),('estimator','estimator-author');
            INSERT INTO insight_grants (agent_id,client_id,project_id,can_write) VALUES ('insight','client-a','project-a',1);
            INSERT INTO insight_tasks (id,agent_id,wiki_id,client_id,project_id) VALUES
                ('synthetic-rfd-a','insight','insight','client-a','project-a'),
                ('same-scope-other-task','insight','insight','client-a','project-a'),
                ('foreign-task','estimator','estimator','client-a','project-a');
        ").execute(&client.pool).await.unwrap();
        Self {
            client,
            _root: root,
        }
    }

    pub async fn post(&self, payload: Value, mark: impl FnOnce(&mut Request<Body>)) -> Reply {
        self.send("POST", RECORDS, Some(payload), mark).await
    }

    pub async fn send(
        &self,
        method: &str,
        path: &str,
        payload: Option<Value>,
        mark: impl FnOnce(&mut Request<Body>),
    ) -> Reply {
        let mut builder = Request::builder().method(method).uri(path);
        let body = if let Some(val) = payload {
            builder = builder.header("content-type", "application/json");
            Body::from(val.to_string())
        } else {
            Body::empty()
        };
        let mut request = builder.body(body).unwrap();
        mark(&mut request);
        let response = self.client.router.clone().oneshot(request).await.unwrap();
        Reply {
            status: response.status().as_u16(),
            cookie_header: String::new(),
            body: serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                .unwrap(),
        }
    }

    pub async fn receipt_count(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM insight_record_tasks")
            .fetch_one(&self.client.pool)
            .await
            .unwrap()
    }

    pub fn payload() -> Value {
        json!({
            "client_id": "client-a", "project_id": "project-a", "task_id": "synthetic-rfd-a",
            "submission_id": "0f127988-6200-4443-9cc6-04521167a669",
            "epistemic_kind": "decision", "title": "Documented RFD decision",
            "body_markdown": "Synthetic decision A", "source_ids": ["source-a"]
        })
    }
}
