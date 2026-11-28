use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn invoke(dir: &std::path::Path, input: Value) -> Value {
    let init = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .arg("init-db")
        .env("SIPIBRAIN_DATA_DIR", dir)
        .output()
        .unwrap();
    assert!(init.status.success());
    let mut child = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .args(["memory-local-stdio", "--principal", "insight-local"])
        .env("SIPIBRAIN_DATA_DIR", dir)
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

#[test]
fn verified_identity_without_scope_grant_is_denied() {
    let dir = tempfile::tempdir().unwrap();
    let result = invoke(
        dir.path(),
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

#[test]
fn private_dispatcher_cannot_reach_human_routes() {
    let dir = tempfile::tempdir().unwrap();
    let result = invoke(
        dir.path(),
        json!({"method":"GET","path":"/api/session","body":null}),
    );
    assert_eq!(result["status"], 404);
}
