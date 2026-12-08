mod common;
#[path = "common/vault.rs"]
mod vault;
use common::{ORIGIN, TestClient};
use serde_json::json;
use sipibrain::windows_vault::VaultWrite;
use std::sync::Arc;
use vault::{CANARY, Double};

const PATH: &str = "/api/secrets";

#[tokio::test]
async fn only_the_authenticated_creator_can_reserve_a_name_and_the_value_is_never_echoed() {
    let e = TestClient::knowledge().await;
    let fake = Arc::new(Double::new(VaultWrite::Written, Some(true)));
    let mut one = e.fork("one").await;
    let mut two = e.fork("two").await;
    let mut admin = e.fork("admin").await;
    for session in [&mut one, &mut two, &mut admin] {
        session.router = sipibrain::api::application_with_vault(
            session.pool.clone(),
            ORIGIN,
            &session.root,
            Some(fake.clone()),
        )
        .await
        .unwrap();
    }
    let input = json!({"name":"local-test","value":CANARY});
    let no_csrf = one
        .request("POST", PATH, input.clone(), Some(ORIGIN), false)
        .await;
    assert_eq!(no_csrf.status, 403);
    let mut invalid = input.clone();
    invalid["creator_id"] = json!("two");
    let rejection = one.post(PATH, invalid).await;
    assert_eq!(rejection.status, 400);
    assert!(!rejection.body.to_string().contains(CANARY));
    assert_eq!(admin.post(PATH, input.clone()).await.status, 403);
    let before = one.business_snapshot().await;
    let created = one.post(PATH, input.clone()).await;
    assert_eq!(
        (created.status, created.body),
        (201, json!({"name":"local-test","state":"created"}))
    );
    let repeated = one.post(PATH, input.clone()).await;
    assert_eq!(repeated.status, 409);
    assert_eq!(repeated.body["code"], "secret_name_unavailable");
    assert_eq!(two.post(PATH, input).await.status, 201);
    assert_eq!(fake.writes(), 2);
    assert_eq!(before, one.business_snapshot().await);
    let search = one
        .get(&format!("/api/wikis/insight/records?q={CANARY}"))
        .await;
    assert_eq!((search.status, search.body), (200, json!({"items": []})));
    #[cfg(feature = "spec001-exchange-contract")]
    {
        use sipibrain::{
            integrations::VerifiedAgent, models::RecordQuery, services::agent_records,
        };
        let agent = VerifiedAgent::from_authenticated_adapter("insight", "insight", "one");
        let own = agent_records(
            &one.pool,
            Some(&agent),
            RecordQuery {
                q: Some(CANARY.into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(own.is_empty());
    }
    for route in [
        PATH,
        "/api/secrets/local-test",
        "/api/secrets/local-test/reveal",
        "/api/secrets/local-test/export",
        "/api/secrets/local-test/execute",
    ] {
        let listed = one.get(route).await;
        assert!(matches!(listed.status, 404 | 405));
        assert!(!listed.body.to_string().contains(CANARY));
    }
    for method in ["PUT", "PATCH", "DELETE"] {
        let rejected = one
            .request(
                method,
                "/api/secrets/local-test",
                json!({}),
                Some(ORIGIN),
                true,
            )
            .await;
        assert!(matches!(rejected.status, 404 | 405));
    }
    let unauthenticated = TestClient::new()
        .await
        .post(PATH, json!({"name":"local-test","value":CANARY}))
        .await;
    assert!(matches!(unauthenticated.status, 401 | 403));
}

#[tokio::test]
async fn disabled_windows_backend_fails_closed_without_a_reservation() {
    let mut e = TestClient::knowledge().await;
    let r = e
        .post(PATH, json!({"name":"unavailable","value":CANARY}))
        .await;
    assert_eq!(r.status, 503);
    assert_eq!(r.body["code"], "local_vault_unavailable");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM secret_reservations")
        .fetch_one(&e.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
    assert!(!r.body.to_string().contains(CANARY));
}
