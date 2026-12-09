mod common;
#[path = "common/vault.rs"]
mod vault;
use common::TestClient;
use sipibrain::{
    models::{ErrorCode, Role, SecretInput, User},
    services::{create_secret, reconcile_secret},
    windows_vault::VaultWrite,
};
use std::sync::Arc;
use vault::{CANARY, Double};

fn user() -> User {
    User {
        id: "one".into(),
        username: "one".into(),
        role: Role::Programmer,
    }
}
fn input(name: &str) -> SecretInput {
    SecretInput {
        name: name.into(),
        value: CANARY.into(),
    }
}
async fn state(c: &TestClient, name: &str) -> String {
    sqlx::query_scalar("SELECT state FROM secret_reservations WHERE creator_id='one' AND name=$1")
        .bind(name)
        .fetch_one(&c.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn two_simultaneous_requests_for_the_same_name_write_at_most_once() {
    let c = TestClient::knowledge().await;
    let writer = Arc::new(Double::new(VaultWrite::Written, Some(true)));
    let u = user();
    let (first, second) = tokio::join!(
        create_secret(&c.pool, &u, Some(writer.clone()), input("concurrent")),
        create_secret(&c.pool, &u, Some(writer.clone()), input("concurrent"))
    );
    let (ok, error) = if first.is_ok() {
        (first, second)
    } else {
        (second, first)
    };
    assert!(ok.is_ok());
    assert!(matches!(error,Err(e) if matches!(e.0,ErrorCode::SecretNameUnavailable)));
    assert_eq!(writer.writes(), 1);
    assert_eq!(state(&c, "concurrent").await, "created");
}

#[tokio::test]
async fn distinguishes_definite_failure_uncertain_write_and_lost_confirmation_without_retry() {
    let c = TestClient::knowledge().await;
    let u = user();
    let failed = Arc::new(Double::new(VaultWrite::NotWritten, Some(false)));
    let result = create_secret(&c.pool, &u, Some(failed.clone()), input("definite")).await;
    assert!(matches!(result,Err(e) if matches!(e.0,ErrorCode::LocalVaultUnavailable)));
    assert_eq!(state(&c, "definite").await, "failed");
    assert_eq!(failed.writes(), 1);
    let uncertain = Arc::new(Double::new(VaultWrite::Indeterminate, Some(false)));
    let result = create_secret(&c.pool, &u, Some(uncertain.clone()), input("unknown")).await;
    assert!(matches!(result,Err(e) if matches!(e.0,ErrorCode::CreationIndeterminate)));
    assert_eq!(state(&c, "unknown").await, "indeterminate");
    let after_probe = reconcile_secret(&c.pool, &u, uncertain.clone(), "unknown")
        .await
        .unwrap();
    assert!(!after_probe);
    assert_eq!(state(&c, "unknown").await, "indeterminate");
    let repeated = create_secret(&c.pool, &u, Some(uncertain.clone()), input("unknown")).await;
    assert!(matches!(repeated,Err(e) if matches!(e.0,ErrorCode::SecretNameUnavailable)));
    assert_eq!(uncertain.writes(), 1);
    sqlx::raw_sql(
        "CREATE FUNCTION test_stop_confirmation() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN RAISE EXCEPTION 'synthetic confirmation failure' USING ERRCODE = '23514'; END; $$;
         CREATE TRIGGER stop_confirmation BEFORE UPDATE ON secret_reservations
         FOR EACH ROW WHEN (NEW.state = 'created') EXECUTE FUNCTION test_stop_confirmation();",
    )
    .execute(&c.pool)
    .await
    .unwrap();
    let stored = Arc::new(Double::new(VaultWrite::Written, Some(true)));
    let confirmation =
        create_secret(&c.pool, &u, Some(stored.clone()), input("commit-failure")).await;
    assert!(matches!(confirmation,Err(e) if matches!(e.0,ErrorCode::CreationIndeterminate)));
    assert_eq!(state(&c, "commit-failure").await, "indeterminate");
    sqlx::query("DROP TRIGGER stop_confirmation ON secret_reservations")
        .execute(&c.pool)
        .await
        .unwrap();
    assert!(
        reconcile_secret(&c.pool, &u, stored.clone(), "commit-failure")
            .await
            .unwrap()
    );
    assert_eq!(state(&c, "commit-failure").await, "created");
    assert_eq!(stored.writes(), 1);
    for filename in ["test.db", "test.db-wal", "test.db-shm"] {
        if let Ok(bytes) = std::fs::read(c.root.join(filename)) {
            assert!(
                !bytes
                    .windows(CANARY.len())
                    .any(|part| part == CANARY.as_bytes())
            );
        }
    }
}
