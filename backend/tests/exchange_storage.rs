use serde_json::json;
use sipibrain::{db, models::AgentEndpoint};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};

const SEED: &str = "
    INSERT INTO agents (id, name) VALUES ('insight', 'Insight'), ('estimator', 'Estimator');
    INSERT INTO wikis (id, agent_id, name) VALUES ('wiki-insight', 'insight', 'Insight');
    INSERT INTO clients VALUES ('alfa', 'Alfa'), ('beta', 'Beta');
    INSERT INTO projects VALUES ('project-alfa', 'Project Alfa', 'alfa'),
        ('standalone', 'Standalone', NULL);
";

async fn fixture() -> (tempfile::TempDir, SqlitePool) {
    let dir = tempfile::tempdir().unwrap();
    let pool = db::open(&dir.path().join("exchange.sqlite")).await.unwrap();
    sqlx::raw_sql(SEED).execute(&pool).await.unwrap();
    (dir, pool)
}

async fn rejects(pool: &SqlitePool, sql: &str) {
    let err = sqlx::query(sql).execute(pool).await.unwrap_err();
    let code = err.as_database_error().and_then(|err| err.code());
    assert_eq!(
        code.and_then(|code| code.parse::<u16>().ok())
            .map(|code| code & 0xff),
        Some(19),
        "expected a constraint violation for {sql}: {err}"
    );
}

#[test]
fn endpoint_model_rejects_credentials_and_requester_approval_fields() {
    let input = json!({
        "agent_id": "insight",
        "destination": "127.0.0.1",
        "port": 8082,
        "protocol": "https",
        "responsible_id": "owner-1",
        "contract_ref": "contract-1",
        "authorization_ref": "auth-1"
    });
    let endpoint: AgentEndpoint = serde_json::from_value(input.clone()).unwrap();
    assert_eq!(serde_json::to_value(endpoint).unwrap(), input);
    for (field, value) in [
        ("authorization", json!("synthetic")),
        ("approved", json!(true)),
    ] {
        let mut invalid = input.clone();
        invalid[field] = value;
        assert!(serde_json::from_value::<AgentEndpoint>(invalid).is_err());
    }
}

#[tokio::test]
async fn endpoint_requires_explicit_responsible_configuration() {
    let (_dir, pool) = fixture().await;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM agent_endpoints")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    sqlx::query(
        "INSERT INTO agent_endpoints
        (agent_id, destination, port, protocol, responsible_id, contract_ref, authorization_ref)
        VALUES ('insight', '127.0.0.1', 8082, 'https', 'owner-1', 'contract-1', 'auth-1')",
    )
    .execute(&pool)
    .await
    .unwrap();
    for invalid in [
        "port = 0",
        "port = 65536",
        "port = 1.5",
        "protocol = ''",
        "destination = 'https://user@example.invalid?token=synthetic'",
        "destination = '127.0.0.1' || char(0) || 'extra'",
        "responsible_id = ''",
        "contract_ref = ''",
        "authorization_ref = 'not an identifier'",
        "agent_id = 'unknown'",
    ] {
        rejects(&pool, &format!("UPDATE agent_endpoints SET {invalid}")).await;
    }
    let persisted: (String, i64, String, String) = sqlx::query_as(
        "SELECT destination, port, protocol, responsible_id FROM agent_endpoints WHERE agent_id='insight'",
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(
        persisted,
        ("127.0.0.1".into(), 8082, "https".into(), "owner-1".into())
    );
}

#[tokio::test]
async fn receipt_preserves_exact_scope_and_rejects_unproven_transfer() {
    let (_dir, pool) = fixture().await;
    sqlx::query(
        r#"INSERT INTO exchange_receipts
        (id, requester_id, origin_wiki_id, recipient_id, purpose, project_id, client_id,
         requested_refs, allowed_refs, decision, mediator_id, decision_ref, decided_at,
         expires_at, recorded_at, state)
        VALUES ('receipt-1', 'estimator', 'wiki-insight', 'estimator', 'estimate Alfa',
                'project-alfa', 'alfa', '["RFD-001","RFD-002"]', '["RFD-001"]',
                'allowed', 'synthetic-mediator', 'decision-1', 100, 200, 150, 'transferred')"#,
    )
    .execute(&pool)
    .await
    .unwrap();
    for invalid in [
        "requester_id = 'unknown'",
        "origin_wiki_id = 'unknown'",
        "recipient_id = 'unknown'",
        "project_id = 'unknown'",
        "client_id = 'beta'",
        "client_id = NULL",
        "purpose = ''",
        "decision = 'approved'",
        "decision_ref = NULL",
        "mediator_id = ''",
        "expires_at = decided_at",
        "recorded_at = expires_at",
        "requested_refs = 'not json'",
        "requested_refs = '{}'",
        "allowed_refs = '[42]'",
        r#"allowed_refs = '["RFD-004"]'"#,
        r#"requested_refs = '["RFD-001","sensitive body"]'"#,
        "allowed_refs = '[]'",
        "decision = 'denied'",
    ] {
        rejects(
            &pool,
            &format!("UPDATE exchange_receipts SET {invalid} WHERE id='receipt-1'"),
        )
        .await;
    }
    let persisted: (String, String, String, i64) = sqlx::query_as(
        "SELECT decision, state, allowed_refs, expires_at FROM exchange_receipts WHERE id='receipt-1'",
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(
        persisted,
        (
            "allowed".into(),
            "transferred".into(),
            r#"["RFD-001"]"#.into(),
            200
        )
    );
}

#[tokio::test]
async fn receipt_distinguishes_denial_unavailability_and_indeterminate_outcome() {
    let (_dir, pool) = fixture().await;
    const INSERT: &str = r#"INSERT INTO exchange_receipts
        (id, requester_id, origin_wiki_id, recipient_id, purpose, project_id, requested_refs,
         allowed_refs, decision, mediator_id, decision_ref, decided_at, expires_at, recorded_at, state)
        VALUES (?, 'estimator', 'wiki-insight', 'estimator', 'synthetic', 'standalone',
        '["RFD-001"]', ?, ?, ?, ?, ?, ?, 150, ?)"#;
    for (decision, state, refs, proof) in [
        ("denied", "denied", "[]", true),
        ("unavailable", "unavailable", "[]", false),
        ("allowed", "indeterminate", r#"["RFD-001"]"#, true),
    ] {
        sqlx::query(INSERT)
            .bind(state)
            .bind(refs)
            .bind(decision)
            .bind(proof.then_some("mediator-1"))
            .bind(proof.then_some("decision-1"))
            .bind(proof.then_some(100_i64))
            .bind(proof.then_some(200_i64))
            .bind(state)
            .execute(&pool)
            .await
            .unwrap();
    }
    rejects(
        &pool,
        r#"UPDATE exchange_receipts SET allowed_refs = '["RFD-001"]' WHERE id='denied'"#,
    )
    .await;
    rejects(
        &pool,
        "UPDATE exchange_receipts SET state = 'transferred' WHERE id='unavailable'",
    )
    .await;
    let states: Vec<String> =
        sqlx::query_scalar("SELECT state FROM exchange_receipts ORDER BY state")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(states, ["denied", "indeterminate", "unavailable"]);
}

#[tokio::test]
async fn additive_migration_upgrades_existing_database_without_seeding_destinations() {
    let dir = tempfile::tempdir().unwrap();
    let previous = dir.path().join("migrations");
    std::fs::create_dir(&previous).unwrap();
    let migrations = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    for file in std::fs::read_dir(migrations).unwrap() {
        let file = file.unwrap();
        let name = file.file_name();
        if name
            .to_str()
            .unwrap()
            .split('_')
            .next()
            .unwrap()
            .parse::<u32>()
            .unwrap()
            < 12
        {
            std::fs::copy(file.path(), previous.join(name)).unwrap();
        }
    }
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new()
            .filename(dir.path().join("upgrade.sqlite"))
            .create_if_missing(true)
            .foreign_keys(true),
    )
    .await
    .unwrap();
    sqlx::migrate::Migrator::new(previous.as_path())
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(SEED).execute(&pool).await.unwrap();
    db::migrate(&pool).await.unwrap();
    let actual: (String, String, i64, i64) = sqlx::query_as(
        "SELECT agent_id, name, (SELECT count(*) FROM agent_endpoints),
         (SELECT count(*) FROM exchange_receipts) FROM wikis WHERE id = 'wiki-insight'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(actual, ("insight".into(), "Insight".into(), 0, 0));
}
