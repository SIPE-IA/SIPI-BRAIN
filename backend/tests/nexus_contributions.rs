#![cfg(feature = "spec001-exchange-contract")]
mod common;

use axum::{body::Body, http::Request};
use common::{ORIGIN, TestClient};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sipibrain::{
    agent_connection::Catalog,
    api,
    nexus_exchange::{Ed25519ManifestSigner, NexusExchangeRuntime},
    semantic_search::SemanticRuntime,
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
