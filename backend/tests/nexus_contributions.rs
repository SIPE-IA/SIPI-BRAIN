#![cfg(feature = "spec001-exchange-contract")]
mod common;

use axum::{body::Body, http::Request};
use common::{ORIGIN, TestClient};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sipibrain::{
    agent_connection::Catalog,
    api,
    models::{CompanyAction, CompanyPermissionInput, Role, SubjectKind, User},
    nexus_exchange::{Ed25519ManifestSigner, NexusExchangeRuntime},
    semantic_search::SemanticRuntime,
    services,
};
use tower::ServiceExt;

const TOKEN: &str = "synthetic-connector-token";
const SEED: &str = "0101010101010101010101010101010101010101010101010101010101010101";

async fn connected() -> TestClient {
    let mut c = TestClient::new().await;
    let seed_file = c.root.join("manifest.key");
    let public_file = c.root.join("recipient.pub");
    let config_file = c.root.join("nexus-exchange.json");
    let signer = Ed25519ManifestSigner::from_seed_hex("test", SEED).unwrap();
    std::fs::write(&seed_file, SEED).unwrap();
    std::fs::write(&public_file, signer.verifying_key_hex()).unwrap();
    std::fs::write(
        &config_file,
        json!({
            "issuer": "test",
            "audience": "nexus",
            "connector_token": TOKEN,
            "manifest_signing_key_file": seed_file,
            "recipient_public_keys": {"recipient": public_file},
        })
        .to_string(),
    )
    .unwrap();
    c.router = api::application_with_nexus_exchange(
        c.pool.clone(),
        ORIGIN,
        &c.root,
        Catalog::default(),
        None,
        SemanticRuntime::default(),
        Some(NexusExchangeRuntime::from_config_file(&config_file).unwrap()),
        sipibrain::nexus_connection::NexusGate::always_connected(),
    )
    .await
    .unwrap();
    c
}

async fn get(c: &TestClient, authorization: Option<&str>) -> (u16, Value) {
    let mut request = Request::get("/api/nexus-exchange/v1/memory-rules");
    if let Some(value) = authorization {
        request = request.header("authorization", value);
    }
    let response = c
        .router
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status().as_u16();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn the_connector_reads_the_memory_rules() {
    let c = connected().await;
    let (status, body) = get(&c, Some(&format!("Bearer {TOKEN}"))).await;
    assert_eq!(status, 200);
    assert_eq!(
        body,
        json!({
            "saved": ["decision", "note"],
            "never_saved": ["conversation", "source_code", "secrets"],
            "max_text_chars": 4000,
            "requires_rfd": true,
            "review_status_on_save": "unreviewed",
        })
    );
}

#[tokio::test]
async fn the_memory_rules_need_the_connector_token() {
    let c = connected().await;
    for authorization in [None, Some("Bearer wrong-token"), Some(TOKEN)] {
        assert_eq!(get(&c, authorization).await.0, 401, "{authorization:?}");
    }
}

async fn post(c: &TestClient, token: &str, body: &Value) -> (u16, Value) {
    let request = Request::post("/api/nexus-exchange/v1/contributions")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = c.router.clone().oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn contribution() -> Value {
    json!({
        "idempotency_key": "a".repeat(64),
        "author": "cli-1",
        "person_email": "one@example.test",
        "company_id": "company-a",
        "client_id": "client-a",
        "project_id": "project-a",
        "purpose": "estimate",
        "kind": "decision",
        "title": "Nightly reconciliation",
        "text": "MARKER statements are reconciled every night.",
        "contributed_at": "2026-12-10T10:00:00+00:00",
    })
}

/// "one" may write in company-a, whose contributions go to the `insight` wiki.
async fn with_company() -> TestClient {
    let c = connected().await;
    c.seed_accounts().await;
    for sql in [
        "INSERT INTO clients(id,display_name) VALUES('client-a','Client A'),('client-b','Client B')",
        "INSERT INTO projects(id,name,client_id) VALUES('project-a','Project A','client-a')",
        "INSERT INTO company_compartments(id,wiki_id,company_id,display_name,created_at) VALUES('cc-a','insight','company-a','Company A','2026-12-10T00:00:00Z')",
    ] {
        sqlx::query(sql).execute(&c.pool).await.unwrap();
    }
    services::designate_company_permission_manager(&c.pool, "two", "test")
        .await
        .unwrap();
    services::grant_company_permission(
        &c.pool,
        &User {
            id: "two".into(),
            username: "two".into(),
            role: Role::Programmer,
        },
        CompanyPermissionInput {
            subject_kind: SubjectKind::User,
            subject_id: "one".into(),
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: None,
            action: CompanyAction::Write,
            purpose: None,
            expires_at: None,
        },
        1_796_000_000,
    )
    .await
    .unwrap();
    services::set_receiving_compartment(&c.pool, "insight", "company-a")
        .await
        .unwrap();
    sqlx::query("INSERT INTO person_email_assignments(email,user_id,assigned_by,assigned_at) VALUES('one@example.test','one','admin','2026-12-11T00:00:00Z'),('two@example.test','two','admin','2026-12-11T00:00:00Z')")
        .execute(&c.pool)
        .await
        .unwrap();
    c
}

async fn count(c: &TestClient, table: &str) -> i64 {
    sqlx::query_scalar(&format!("SELECT count(*) FROM {table}"))
        .fetch_one(&c.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_contribution_is_stored_once_as_unreviewed_company_knowledge() {
    let c = with_company().await;
    let (status, body) = post(&c, TOKEN, &contribution()).await;
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["status"], "stored");
    let row: (String, String, String, String) = sqlx::query_as(
        "SELECT r.company_id, v.epistemic_kind, s.origin_ref, f.projected_text
         FROM records r JOIN revisions v ON v.id = r.head_revision_id
         JOIN source_references x ON x.revision_id = v.id
         JOIN original_sources s ON s.id = x.source_id
         JOIN company_fragments f ON f.revision_id = v.id
         WHERE r.id = $1",
    )
    .bind(body["record_id"].as_str().unwrap())
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(row.0, "company-a");
    assert_eq!(row.1, "assumption");
    assert_eq!(row.2, "cli-1");
    assert!(row.3.contains("MARKER"));
    assert_eq!(post(&c, TOKEN, &contribution()).await.0, 409);
    assert_eq!(count(&c, "records").await, 1);
}

#[tokio::test]
async fn a_rejected_contribution_stores_nothing_and_never_echoes_the_text() {
    let c = with_company().await;
    for (field, value, expected) in [
        ("person_email", "two@example.test", 403),
        ("person_email", "nobody@example.test", 403),
        ("company_id", "company-z", 404),
        ("client_id", "client-b", 404),
        ("kind", "prompt", 422),
        ("title", " ", 422),
        ("text", "MARKER password=Sup3rSecret", 422),
        ("idempotency_key", "short", 422),
    ] {
        let mut body = contribution();
        body[field] = json!(value);
        let (status, reply) = post(&c, TOKEN, &body).await;
        assert_eq!(status, expected, "{field}={value}");
        assert!(!reply.to_string().contains("MARKER"));
    }
    let mut long = contribution();
    long["text"] = json!("x".repeat(4001));
    assert_eq!(post(&c, TOKEN, &long).await.0, 422);
    assert_eq!(post(&c, "wrong-token", &contribution()).await.0, 401);
    for table in ["records", "original_sources", "company_fragments"] {
        assert_eq!(count(&c, table).await, 0, "{table}");
    }
}
