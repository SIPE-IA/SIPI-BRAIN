mod common;

use common::postgres::IsolatedTestDb;
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn invoke(dsn: &str, input: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .args(["memory-local-stdio", "--principal", "insight-local"])
        .env("SIPIBRAIN_DATABASE_URL", dsn)
        .env_remove("SIPIBRAIN_DATA_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "{input}").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[tokio::test]
async fn verified_identity_without_scope_grant_is_denied() {
    let (db, pool) = IsolatedTestDb::new_migrated().await;
    common::mark_nexus_connected(&pool).await;
    let result = invoke(
        &db.dsn,
        json!({
            "method": "GET",
            "path": "/api/agent-memory/v1/context?client_id=client-a&project_id=project-a",
            "body": null,
        }),
    );
    assert_eq!(
        result,
        json!({"status":403,"body":{"code":"forbidden","message":"Operation not permitted."}})
    );
}

#[tokio::test]
async fn private_dispatcher_cannot_reach_human_routes() {
    let (db, pool) = IsolatedTestDb::new_migrated().await;
    common::mark_nexus_connected(&pool).await;
    let result = invoke(
        &db.dsn,
        json!({"method":"GET","path":"/api/session","body":null}),
    );
    assert_eq!(result["status"], 404);
}

#[tokio::test]
async fn private_dispatcher_routes_graph_and_hybrid_context_with_scope_enforcement() {
    let (db, pool) = IsolatedTestDb::new_migrated().await;
    common::mark_nexus_connected(&pool).await;
    let impact = invoke(
        &db.dsn,
        json!({
            "method": "GET",
            "path": "/api/agent-memory/v1/graph/entities/ent-1/impact?client_id=client-a&project_id=project-a",
            "body": null,
        }),
    );
    assert_eq!(impact["status"], 403);

    let hybrid = invoke(
        &db.dsn,
        json!({
            "method": "POST",
            "path": "/api/agent-memory/v1/hybrid-context",
            "body": {"client_id": "client-a", "project_id": "project-a", "query": "billing"},
        }),
    );
    assert_eq!(hybrid["status"], 403);
}

#[tokio::test]
async fn private_dispatcher_refuses_everything_while_nexus_is_not_connected() {
    let (db, _pool) = IsolatedTestDb::new_migrated().await;
    let result = invoke(
        &db.dsn,
        json!({
            "method": "GET",
            "path": "/api/agent-memory/v1/context?client_id=client-a&project_id=project-a",
            "body": null,
        }),
    );
    assert_eq!(result["status"], 503);
    assert_eq!(result["body"]["code"], "nexus_required");
}
