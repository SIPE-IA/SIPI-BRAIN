mod common;

use common::{FakeNexus, ORIGIN, TestClient};
use sipibrain::{
    agent_connection::Catalog, api, nexus_connection::NexusGate, semantic_search::SemanticRuntime,
};

/// A client whose router uses the real gate loaded from the database, as `serve` does.
async fn gated() -> (TestClient, NexusGate) {
    let mut c = TestClient::new().await;
    let gate = NexusGate::load(&c.pool).await.unwrap();
    c.router = api::application_with_nexus_exchange(
        c.pool.clone(),
        ORIGIN,
        &c.root,
        Catalog::default(),
        None,
        SemanticRuntime::default(),
        None,
        gate.clone(),
    )
    .await
    .unwrap();
    c.session().await;
    c.seed_accounts().await;
    c.login("admin").await;
    (c, gate)
}

#[tokio::test]
async fn without_a_nexus_url_memory_routes_are_refused() {
    let (mut c, _) = gated().await;
    for path in ["/api/wikis", "/api/memory-map", "/api/agent-memory/v1/context"] {
        let r = c.get(path).await;
        assert_eq!(r.status, 503, "{path}");
        assert_eq!(r.body["code"], "nexus_required", "{path}");
        assert_eq!(r.body["status"], "not_configured", "{path}");
    }
}

#[tokio::test]
async fn sign_in_and_connection_status_stay_open_while_blocked() {
    let (mut c, _) = gated().await;
    assert_eq!(c.get("/api/session").await.status, 200);
    let r = c.get("/api/nexus-connection").await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body["blocked"], true);
    assert_eq!(r.body["status"], "not_configured");
}

#[tokio::test]
async fn a_url_with_nothing_behind_it_stays_blocked_with_a_reason() {
    let (mut c, gate) = gated().await;
    gate.set_url(&c.pool, "admin", Some("http://127.0.0.1:9/".into())).await.unwrap();
    let r = c.get("/api/wikis").await;
    assert_eq!(r.status, 503);
    assert_eq!(r.body["status"], "unreachable");
    let view = c.get("/api/nexus-connection").await.body;
    assert_eq!(view["last_error"], "refused");
}

#[tokio::test]
async fn a_live_nexus_unblocks_memory_routes() {
    let (mut c, gate) = gated().await;
    let nexus = FakeNexus::start().await;
    gate.set_url(&c.pool, "admin", Some(nexus.url.clone())).await.unwrap();
    assert_eq!(c.get("/api/wikis").await.status, 200);
    assert_eq!(c.get("/api/nexus-connection").await.body["blocked"], false);
}

#[tokio::test]
async fn the_private_stdio_channel_follows_the_saved_status() {
    let (c, gate) = gated().await;
    assert!(!sipibrain::nexus_connection::persisted_connected(&c.pool).await);
    let nexus = FakeNexus::start().await;
    gate.set_url(&c.pool, "admin", Some(nexus.url.clone())).await.unwrap();
    assert!(sipibrain::nexus_connection::persisted_connected(&c.pool).await);
}
