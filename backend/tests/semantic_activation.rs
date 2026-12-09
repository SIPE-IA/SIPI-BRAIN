mod common;
#[allow(dead_code)]
#[path = "common/insight_memory.rs"]
mod insight_fixture;

use axum::{body::Body, http::Request};
use common::ORIGIN;
use http_body_util::BodyExt;
use insight_fixture::Fixture;
use serde_json::{Value, json};
use sipibrain::{
    insight_memory::{VerifiedInsightAgent, private_router_with_semantic},
    models::ErrorCode,
    semantic_index::{
        DEFAULT_MODEL_DIGEST, DEFAULT_PROFILE_ID, LocalInferenceWorker, SemanticProfile,
        ensure_profile, index_all_pending,
    },
    semantic_search::{
        ActivationCheck, ActivationEvidence, SemanticRuntime, evaluate_activation,
        set_activation_state,
    },
};
use std::sync::Arc;
use tower::ServiceExt;

async fn call_agent_semantic(
    pool: sqlx::PgPool,
    runtime: SemanticRuntime,
    body: Value,
) -> (u16, Value) {
    let router = private_router_with_semantic(pool, runtime);
    let mut req = Request::builder()
        .method("POST")
        .uri("/semantic-search")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    req.extensions_mut()
        .insert(VerifiedInsightAgent("insight".into()));
    let resp = router.oneshot(req).await.unwrap();
    let status = resp.status().as_u16();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

#[tokio::test]
async fn single_activation_control_governs_both_channels_and_requires_verified_evidence_and_full_coverage() {
    // Default runtime MUST NOT enable isolated_eval_mode.
    let default_runtime = SemanticRuntime::default();
    assert!(!default_runtime.isolated_eval_mode);

    let mut f = Fixture::new().await;
    let pool = f.client.pool.clone();
    let profile = SemanticProfile::default_candidate();
    ensure_profile(&pool, &profile).await.unwrap();

    // Seed one active verified decision in insight (client-a / project-a) via Insight private write.
    let write_reply = f
        .post(Fixture::payload(), |req| {
            req.extensions_mut()
                .insert(VerifiedInsightAgent("insight".into()));
        })
        .await;
    assert_eq!(write_reply.status, 201);

    // Grant read permission for Insight agent.
    sqlx::query("UPDATE insight_grants SET can_read = true WHERE agent_id = 'insight'")
        .execute(&pool)
        .await
        .unwrap();

    // Prepare web client with the shared runtime (isolated_eval_mode = false).
    let runtime = SemanticRuntime {
        embedder: Arc::new(LocalInferenceWorker::from_repo_root()),
        expected_profile_id: DEFAULT_PROFILE_ID.into(),
        expected_model_digest: DEFAULT_MODEL_DIGEST.into(),
        deployed_artifact_digest: DEFAULT_MODEL_DIGEST.into(),
        isolated_eval_mode: false,
    };
    let web_router =
        sipibrain::api::application_with_semantic(pool.clone(), ORIGIN, &f.client.root, runtime.clone())
            .await
            .unwrap();
    f.client.router = web_router;
    f.client.session().await;
    f.client.login("one").await;

    // 1. Disabled by default on BOTH web and agent channels.
    assert_eq!(
        evaluate_activation(&pool, &runtime).await.unwrap(),
        ActivationCheck::Disabled("disabled_by_default")
    );
    let web_before = f
        .client
        .post(
            "/api/wikis/insight/semantic-search",
            json!({"query": "RFD decision", "limit": 5}),
        )
        .await;
    assert_eq!(web_before.status, 503);
    assert_eq!(web_before.body["code"], "service_unavailable");

    let (agent_status_before, agent_body_before) = call_agent_semantic(
        pool.clone(),
        runtime.clone(),
        json!({"client_id": "client-a", "project_id": "project-a", "query": "RFD decision", "limit": 5}),
    )
    .await;
    assert_eq!(agent_status_before, 503);
    assert_eq!(agent_body_before["code"], "service_unavailable");

    // 2. Enabling with incomplete coverage (record not indexed yet) MUST fail and keep both channels disabled.
    let valid_evidence = ActivationEvidence {
        profile_id: DEFAULT_PROFILE_ID.into(),
        artifact_digest: DEFAULT_MODEL_DIGEST.into(),
        evidence_verified: true,
        web_channel_verified: true,
        agent_channel_verified: true,
    };
    let err_cov = set_activation_state(
        &pool,
        &runtime,
        "admin",
        true,
        Some(valid_evidence.clone()),
    )
    .await
    .unwrap_err();
    assert!(matches!(err_cov.0, ErrorCode::ConflictChanged));

    // Index all pending records so coverage reaches 100 %.
    let indexed = index_all_pending(&pool, runtime.embedder.as_ref(), DEFAULT_PROFILE_ID, 100)
        .await
        .unwrap();
    assert_eq!(indexed, 1);

    // 3. Partial evidence (only web verified, agent NOT verified) MUST be rejected.
    let partial_evidence = ActivationEvidence {
        agent_channel_verified: false,
        ..valid_evidence.clone()
    };
    let err_partial = set_activation_state(&pool, &runtime, "admin", true, Some(partial_evidence))
        .await
        .unwrap_err();
    assert!(matches!(err_partial.0, ErrorCode::InvalidInput));

    // 4. Mismatched artifact digest MUST be rejected.
    let bad_digest = ActivationEvidence {
        artifact_digest: "deadbeef".into(),
        ..valid_evidence.clone()
    };
    let err_digest = set_activation_state(&pool, &runtime, "admin", true, Some(bad_digest))
        .await
        .unwrap_err();
    assert!(matches!(err_digest.0, ErrorCode::InvalidInput));

    // 5. Complete verified evidence + matching digests + 100 % coverage activates BOTH channels together!
    let enabled = set_activation_state(&pool, &runtime, "admin", true, Some(valid_evidence))
        .await
        .unwrap();
    assert_eq!(
        enabled,
        ActivationCheck::Enabled {
            profile_id: DEFAULT_PROFILE_ID.into()
        }
    );

    let web_after = f
        .client
        .post(
            "/api/wikis/insight/semantic-search",
            json!({"query": "RFD decision", "limit": 5}),
        )
        .await;
    assert_eq!(web_after.status, 200);
    assert_eq!(web_after.body["results"].as_array().unwrap().len(), 1);

    let (agent_status_after, agent_body_after) = call_agent_semantic(
        pool.clone(),
        runtime.clone(),
        json!({"client_id": "client-a", "project_id": "project-a", "query": "RFD decision", "limit": 5}),
    )
    .await;
    assert_eq!(agent_status_after, 200);
    assert_eq!(agent_body_after["results"].as_array().unwrap().len(), 1);

    // 6. If deployed runtime artifact digest later diverges from verified activation record, BOTH channels return 503!
    let mismatched_runtime = SemanticRuntime {
        deployed_artifact_digest: "different-release-digest".into(),
        ..runtime.clone()
    };
    assert_eq!(
        evaluate_activation(&pool, &mismatched_runtime)
            .await
            .unwrap(),
        ActivationCheck::Disabled("artifact_or_profile_mismatch")
    );
    let (agent_mismatch_status, _) = call_agent_semantic(
        pool.clone(),
        mismatched_runtime,
        json!({"client_id": "client-a", "project_id": "project-a", "query": "RFD decision", "limit": 5}),
    )
    .await;
    assert_eq!(agent_mismatch_status, 503);

    // 7. Adding a new active unindexed record drops coverage below 100 %, disabling both channels until indexed.
    let src = f.client.source("Second synthetic source").await;
    let _rec2 = f
        .client
        .record(
            "Unindexed second record breaks 100 percent coverage",
            vec![src["id"].as_str().unwrap().into()],
        )
        .await;
    assert_eq!(
        evaluate_activation(&pool, &runtime).await.unwrap(),
        ActivationCheck::Disabled("coverage_incomplete")
    );

    // 8. Disabling via the single control turns off BOTH channels cleanly.
    let disabled = set_activation_state(&pool, &runtime, "admin", false, None)
        .await
        .unwrap();
    assert_eq!(disabled, ActivationCheck::Disabled("disabled_by_operator"));
}
