mod common;

use argon2::{Argon2, password_hash::PasswordHasher};
use axum::{body::Body, http::Request};
use common::{ORIGIN, PASSWORD, TestClient, postgres::IsolatedTestDb};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;
use tower::ServiceExt;

async fn send(
    router: &axum::Router,
    method: &str,
    path: &str,
    cookie: &str,
    csrf: Option<&str>,
    body: Option<Value>,
) -> (u16, String, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json");
    if !cookie.is_empty() {
        builder = builder.header("cookie", cookie);
    }
    if let Some(token) = csrf {
        builder = builder
            .header("origin", ORIGIN)
            .header("X-CSRF-Token", token);
    }
    let req_body = match body {
        Some(v) => Body::from(v.to_string()),
        None => Body::empty(),
    };
    let response = router
        .clone()
        .oneshot(builder.body(req_body).unwrap())
        .await
        .unwrap();
    let status = response.status().as_u16();
    let set_cookie = response
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let json_body = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| json!({"non_json": String::from_utf8_lossy(&bytes)}));
    (status, set_cookie, json_body)
}

#[tokio::test]
async fn fresh_postgres_preserves_ordering_nulls_auth_and_denial_parity() {
    let mut c = TestClient::knowledge().await;
    sqlx::raw_sql(
        "INSERT INTO clients VALUES ('client-a','Client A');
         INSERT INTO projects VALUES ('project-a','Project A','client-a'), ('project-global','Global',NULL);",
    )
    .execute(&c.pool)
    .await
    .unwrap();

    // Insert records out of alphabetical order with mixed NULL/non-NULL client/project.
    for (title, project, client) in [
        ("Zeta note", Some("project-global"), None),
        ("Alpha RFD", Some("project-a"), Some("client-a")),
        ("Mid note", None, None),
    ] {
        let kind = if title.contains("RFD") { "rfd" } else { "note" };
        let rep = c
            .post(
                "/api/wikis/insight/records",
                json!({
                    "submission_id": uuid::Uuid::new_v4().to_string(),
                    "kind": kind,
                    "title": title,
                    "body_markdown": "Synthetic parity body: sofá",
                    "project_id": project,
                    "client_id": client,
                    "epistemic_kind": "verified_fact",
                    "source_ids": []
                }),
            )
            .await;
        assert_eq!(rep.status, 201, "{}", rep.body);
    }

    let list = c.get("/api/wikis/insight/records").await;
    assert_eq!(list.status, 200);
    let items = list.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    // Strict byte-order (C collation) ascending by record id.
    let ids: Vec<&str> = items.iter().map(|r| r["id"].as_str().unwrap()).collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(ids, sorted);

    // Search preserves UTF-8 case-insensitive substring matching.
    let search = c.get("/api/wikis/insight/records?q=SOF%C3%81").await;
    assert_eq!(search.status, 200);
    assert_eq!(search.body["items"].as_array().unwrap().len(), 3);

    // Unassigned wiki returns indistinguishable 404.
    let denied_existing = c.get("/api/wikis/estimator/records").await;
    let denied_missing = c.get("/api/wikis/does-not-exist/records").await;
    assert_eq!(denied_existing.status, 404);
    assert_eq!(denied_missing.status, 404);
    assert_eq!(denied_existing.body, denied_missing.body);
}

#[tokio::test]
async fn migrated_copy_requires_reauthentication_enforces_denials_and_preserves_data() {
    let scratch = TempDir::new().unwrap();
    let sources_dir = scratch.path().join("sources");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sqlite-006/generate.py");
    let gen_out = Command::new("python")
        .arg(&script)
        .arg(&sources_dir)
        .output()
        .expect("generate sqlite-006 fixtures");
    assert!(
        gen_out.status.success(),
        "generate.py failed: {}",
        String::from_utf8_lossy(&gen_out.stderr)
    );

    // Prepare a real Argon2id password hash on editor-a & technical-a, plus a legacy SQLite session row
    // that must NOT be carried over after cutover.
    let source_db = scratch.path().join("migrated-source.db");
    std::fs::copy(sources_dir.join("representative.db"), &source_db).unwrap();
    let real_hash = Argon2::default()
        .hash_password(PASSWORD.as_bytes())
        .unwrap()
        .to_string();
    let prep_py = r#"
import sqlite3, sys
conn = sqlite3.connect(sys.argv[1])
conn.execute("UPDATE users SET password_hash = ? WHERE id IN ('editor-a', 'technical-a')", (sys.argv[2],))
conn.execute("CREATE TABLE tower_sessions (id TEXT PRIMARY KEY, data BLOB NOT NULL, expiry_date INTEGER NOT NULL)")
conn.execute("INSERT INTO tower_sessions VALUES ('legacy-sqlite-sid-001', X'CAFEBABE', 9999999999)")
conn.commit()
conn.close()
"#;
    let prep = Command::new("python")
        .args(["-I", "-B", "-c", prep_py])
        .arg(&source_db)
        .arg(&real_hash)
        .output()
        .unwrap();
    assert!(prep.status.success());

    // Build & run the isolated `sipibrain-migrate import` against an uninitialized disposable Postgres DB.
    let target = IsolatedTestDb::new_uninitialized(true).await;
    let report_path = scratch.path().join("import-report.json");
    let migrate_manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrate/Cargo.toml");
    let imp = Command::new("cargo")
        .args(["run", "--quiet", "--manifest-path"])
        .arg(&migrate_manifest)
        .args(["--", "import", "--source"])
        .arg(&source_db)
        .arg("--report")
        .arg(&report_path)
        .env("SIPIBRAIN_DATABASE_URL", &target.dsn)
        .output()
        .expect("run sipibrain-migrate import");
    assert!(
        imp.status.success(),
        "sipibrain-migrate import failed: {}",
        String::from_utf8_lossy(&imp.stderr)
    );

    // Initialize session table on target and perform explicit operator cutover to runtime role.
    let mig_pool = sipibrain::db::init_db(&target.dsn).await.unwrap();
    sqlx::query(
        "UPDATE migration_cutover_state
         SET state = 'writes_enabled', writes_enabled_at = '2026-12-08T12:00:00Z', operator_id = 'parity-op'
         WHERE id = 1 AND state = 'validated'",
    )
    .execute(&mig_pool)
    .await
    .unwrap();
    target.grant_runtime_writes(&mig_pool).await;
    mig_pool.close().await;

    // Boot application strictly on the non-DDL runtime role!
    let runtime_pool = sipibrain::db::open_runtime(&target.runtime_dsn)
        .await
        .unwrap();
    let static_dir = scratch.path().join("dist");
    std::fs::create_dir(&static_dir).unwrap();
    std::fs::write(static_dir.join("index.html"), "<div>parity</div>").unwrap();
    let router = sipibrain::api::application(runtime_pool.clone(), ORIGIN, &static_dir)
        .await
        .unwrap();

    // 1. Legacy SQLite session cookie MUST NOT authenticate on PostgreSQL (reauthentication required).
    let (s_old, _, old_body) = send(
        &router,
        "GET",
        "/api/session",
        "sipibrain.sid=legacy-sqlite-sid-001",
        None,
        None,
    )
    .await;
    assert_eq!(s_old, 200);
    assert!(old_body["user"].is_null());

    // 2. Establish fresh session and confirm inactive technical author is denied web login.
    let (s_pre, pre_cookie, pre_body) = send(&router, "GET", "/api/session", "", None, None).await;
    assert_eq!(s_pre, 200);
    let cookie = pre_cookie.split(';').next().unwrap_or("").to_owned();
    let csrf = pre_body["csrf_token"].as_str().unwrap().to_owned();

    let (s_tech, _, _) = send(
        &router,
        "POST",
        "/api/login",
        &cookie,
        Some(&csrf),
        Some(json!({"username": "synthetic-technical-a", "password": PASSWORD})),
    )
    .await;
    assert_eq!(s_tech, 401);

    // 3. Reauthenticate as editor-a -> assigned wiki-a succeeds with exact imported records/UTF-8,
    //    unassigned wiki-b is denied (404).
    let (s_login, login_cookie, login_body) = send(
        &router,
        "POST",
        "/api/login",
        &cookie,
        Some(&csrf),
        Some(json!({"username": "synthetic-editor-a", "password": PASSWORD})),
    )
    .await;
    assert_eq!(s_login, 200, "{login_body}");
    assert!(login_cookie.contains("HttpOnly"));
    assert!(login_cookie.contains("SameSite=Strict"));
    let auth_cookie = login_cookie.split(';').next().unwrap().to_owned();
    let auth_csrf = login_body["csrf_token"].as_str().unwrap().to_owned();

    let (s_recs, _, recs_body) = send(
        &router,
        "GET",
        "/api/wikis/wiki-a/records",
        &auth_cookie,
        None,
        None,
    )
    .await;
    assert_eq!(s_recs, 200);
    let items = recs_body["items"].as_array().unwrap();
    let ids: Vec<&str> = items.iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["r-010", "r-020", "r-030"]);
    assert_eq!(items[1]["title"], "Synthetic requisito: sofá");
    assert!(items[0]["client_id"].is_null());
    assert!(items[0]["project_id"].is_null());
    assert!(items[2]["client_id"].is_null());
    assert_eq!(items[2]["project_id"], "project-global");

    let (s_denied, _, _) = send(
        &router,
        "GET",
        "/api/wikis/wiki-b/records",
        &auth_cookie,
        None,
        None,
    )
    .await;
    assert_eq!(s_denied, 404);

    // 4. Writing a new record post-cutover on the runtime role succeeds cleanly without sequence collision.
    let (s_new, _, new_body) = send(
        &router,
        "POST",
        "/api/wikis/wiki-a/records",
        &auth_cookie,
        Some(&auth_csrf),
        Some(json!({
            "submission_id": uuid::Uuid::new_v4().to_string(),
            "kind": "note",
            "title": "Post-cutover note",
            "body_markdown": "Written cleanly via runtime role",
            "project_id": null,
            "client_id": null,
            "epistemic_kind": "verified_fact",
            "source_ids": []
        })),
    )
    .await;
    assert_eq!(s_new, 201, "{new_body}");
    let max_seq: i64 = sqlx::query_scalar("SELECT max(sequence) FROM wiki_events")
        .fetch_one(&runtime_pool)
        .await
        .unwrap();
    assert!(max_seq > 23);
    runtime_pool.close().await;
}
