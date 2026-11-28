mod common;
#[cfg(feature = "spec001-exchange-contract")]
#[path = "common/exchange.rs"]
mod exchange;

use common::TestClient;
#[cfg(feature = "spec001-exchange-contract")]
use exchange::{BETA_MARKER, Double, NOW, alfa, approved_config, four_rfds};
use serde_json::json;
#[cfg(feature = "spec001-exchange-contract")]
use sipibrain::{models::ExchangeReceiptState as ExchangeStatus, services::execute_exchange};

#[cfg(feature = "spec001-exchange-contract")]
#[tokio::test]
async fn exact_client_project_and_references_filter_the_four_individual_rfds() {
    let (_db, pool) = exchange::database().await;
    let request = alfa();
    let mut double = Double::allowing(&request);
    double.records = four_rfds();
    let result = execute_exchange(
        &pool,
        &mut double,
        &approved_config(),
        Some("estimator"),
        &request,
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(result.status, ExchangeStatus::Transferred);
    let references: Vec<_> = result
        .records
        .iter()
        .map(|rfd| rfd.reference.as_str())
        .collect();
    assert_eq!(references, ["RFD-001", "RFD-002", "RFD-003"]);
    for rfd in &result.records {
        assert_eq!(rfd.origin_wiki, "insight");
        assert_eq!(rfd.project_id, "project-alfa");
        assert_eq!(rfd.client_id.as_deref(), Some("client-alfa"));
        assert!(!rfd.source_id.is_empty() && !rfd.revision_id.is_empty());
        assert!(!rfd.body.contains(BETA_MARKER));
    }
    let receipt = result
        .receipt
        .expect("the receipt lists only delivered references");
    assert_eq!(receipt.requested_refs, request.references);
    assert_eq!(double.retrievals(), 1);
}

#[cfg(feature = "spec001-exchange-contract")]
#[tokio::test]
async fn missing_project_or_mismatched_decision_client_does_not_retrieve_records() {
    let (_db, pool) = exchange::database().await;
    let mut no_project = alfa();
    no_project.project_id.clear();
    let mut double = Double::allowing(&no_project);
    let invalid = execute_exchange(
        &pool,
        &mut double,
        &approved_config(),
        Some("estimator"),
        &no_project,
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(invalid.status, ExchangeStatus::Denied);
    assert!(invalid.records.is_empty());
    assert!(double.calls.is_empty());

    let request = alfa();
    let mut double = Double::allowing(&request);
    double.decision.as_mut().unwrap().request.client_id = Some("client-beta".into());
    let denied = execute_exchange(
        &pool,
        &mut double,
        &approved_config(),
        Some("estimator"),
        &request,
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(denied.status, ExchangeStatus::Denied);
    assert!(denied.records.is_empty());
    assert_eq!(double.retrievals(), 0);
}

#[tokio::test]
async fn rfd_storage_requires_project_and_matching_explicit_client_without_writes_on_rejection() {
    let mut c = TestClient::knowledge().await;
    sipibrain::pilot::seed(&c.pool).await.unwrap();
    let before = c.business_snapshot().await;
    for (project, client) in [
        (None, Some("pilot-client-alfa")),
        (Some("pilot-project-alfa"), Some("pilot-client-beta")),
    ] {
        let result = c
            .post(
                "/api/wikis/insight/records",
                json!({
                    "submission_id":uuid::Uuid::new_v4(),
                    "kind":"rfd","title":"Disallowed scope","body_markdown":"Synthetic requirement",
                    "project_id":project,"client_id":client,"epistemic_kind":"assumption","source_ids":[]
                }),
            )
            .await;
        assert_eq!(result.status, 400);
        assert_eq!(result.body["code"], "invalid_input");
        assert_eq!(c.business_snapshot().await, before);
    }
}
