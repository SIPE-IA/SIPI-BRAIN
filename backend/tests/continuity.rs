#![cfg(feature = "spec001-exchange-contract")]
mod common;
#[path = "common/exchange.rs"]
mod exchange;

use common::TestClient;
use exchange::{BETA_MARKER, Double, MEDIATOR, NOW, alfa, four_rfds};
use serde_json::json;
use sipibrain::{
    config::ExchangeConfig,
    integrations::{VerifiedAgent, resume_context},
    models::{ExchangeReceiptState, RecordQuery},
    services::contribute_as_agent,
};

#[tokio::test]
async fn a_fresh_conversation_recovers_own_context_and_mediated_rfds_after_reopen() {
    let c = TestClient::knowledge().await;
    sqlx::raw_sql(
        "INSERT INTO wiki_assignments VALUES ('one','estimator','admin','2026-12-01T00:00:00Z');
         INSERT INTO clients VALUES ('client-alfa','Alfa');
         INSERT INTO projects VALUES ('project-alfa','Alfa','client-alfa');",
    )
    .execute(&c.pool)
    .await
    .unwrap();
    let mut editor = c.fork("one").await;
    let source = editor
        .post(
            "/api/wikis/estimator/sources",
            json!({
                "body": "Synthetic original", "origin_kind": "selected_text",
                "origin_ref": "synthetic-source", "project_id": "project-alfa"
            }),
        )
        .await;
    assert_eq!(source.status, 201);
    let note = contribute_as_agent(
        &c.pool,
        Some(&VerifiedAgent::from_authenticated_adapter("estimator", "estimator", "one")),
        serde_json::from_value(json!({
            "submission_id": uuid::Uuid::new_v4().to_string(),
            "title": "Prior estimate", "kind": "note", "body_markdown": "Synthetic saved note",
            "epistemic_kind": "assumption", "project_id": "project-alfa", "client_id": "client-alfa",
            "source_ids": [source.body["id"]],
        })).unwrap(),
    ).await.unwrap();
    let review = editor.post(
        &format!("/api/wikis/estimator/records/{}/reviews", note.summary.id),
        json!({"revision_id": note.revision.id, "result": "verified", "note": "Synthetic review"}),
    ).await;
    assert_eq!(review.status, 201, "{}", review.body);
    drop(editor);
    c.pool.close().await;
    let reopened = sipibrain::db::open(&c.root.join("test.db")).await.unwrap();
    let request = alfa();
    let mut transport = Double::allowing(&request);
    transport.records = four_rfds();
    transport.records[0].state = sipibrain::models::RecordState::Conflicted;
    transport.records[0].review = Some(sipibrain::models::ReviewResult::NeedsReview);
    let agent = VerifiedAgent::from_authenticated_adapter("estimator", "estimator", "one");
    let config = ExchangeConfig::synthetic(&[("insight", "insight")], &["estimator"], MEDIATOR);
    let context = resume_context(
        &reopened,
        Some(&agent),
        RecordQuery {
            project_id: Some("project-alfa".into()),
            ..Default::default()
        },
        Some((&mut transport, &config, &request, NOW)),
    )
    .await
    .unwrap();
    assert_eq!(context.own.len(), 1);
    let saved = &context.own[0];
    assert_eq!(saved.summary.id, note.summary.id);
    assert_eq!(saved.revision.author_id, "one");
    assert_eq!(saved.revision.author_agent_id.as_deref(), Some("estimator"));
    assert_eq!(saved.revision.id, note.revision.id);
    assert_eq!(saved.revision.body_markdown, "Synthetic saved note");
    assert_eq!(
        serde_json::to_value(&saved.revision.epistemic_kind).unwrap(),
        "assumption"
    );
    assert_eq!(saved.sources[0].origin_ref, "synthetic-source");
    assert_eq!(saved.review.as_ref().unwrap().revision_id, note.revision.id);
    let remote = context.exchange.unwrap();
    assert_eq!(remote.status, ExchangeReceiptState::Transferred);
    assert_eq!(
        remote.records[0].epistemic_kind,
        sipibrain::models::EpistemicKind::Assumption
    );
    assert_eq!(
        remote.records[0].state,
        sipibrain::models::RecordState::Conflicted
    );
    assert_eq!(
        remote.records[0].review,
        Some(sipibrain::models::ReviewResult::NeedsReview)
    );
    assert_eq!(remote.receipt.unwrap().recipient_id, "estimator");
    assert_eq!(
        remote
            .records
            .iter()
            .map(|r| r.reference.as_str())
            .collect::<Vec<_>>(),
        ["RFD-001", "RFD-002", "RFD-003"]
    );
    assert!(remote.records.iter().all(|r| r.project_id == "project-alfa"
        && r.origin_wiki == "insight"
        && !r.body.contains(BETA_MARKER)));
    assert_eq!(transport.retrievals(), 1);
}
