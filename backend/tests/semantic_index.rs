mod common;

use common::TestClient;
use serde_json::json;
use sipibrain::{
    models::ErrorCode,
    semantic_index::{
        DEFAULT_PROFILE_ID, EmbedError, EmbedFuture, EmbedKind, JobOutcome, LocalInferenceWorker,
        SEMANTIC_DIMENSION, SemanticEmbedder, SemanticProfile, claim_next_job,
        complete_claimed_job, ensure_profile, index_all_pending, reconcile_missing_jobs,
        segment_passage, uncovered_eligible_count, verify_worker_script_digest,
    },
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

struct ToggleEmbedder {
    fail: AtomicBool,
}

impl SemanticEmbedder for ToggleEmbedder {
    fn embed<'a>(&'a self, _kind: EmbedKind, texts: &'a [String]) -> EmbedFuture<'a> {
        let should_fail = self.fail.load(Ordering::SeqCst);
        Box::pin(async move {
            if should_fail {
                return Err(EmbedError::new("inference_unavailable"));
            }
            let mut vec = vec![0.0_f32; SEMANTIC_DIMENSION];
            vec[0] = 1.0;
            Ok(vec![vec; texts.len()])
        })
    }
}

#[tokio::test]
async fn profile_immutability_and_pinned_worker_digest_are_enforced() {
    let client = TestClient::knowledge().await;
    let base = SemanticProfile::default_candidate();
    ensure_profile(&client.pool, &base).await.unwrap();
    // Re-ensuring identical profile is idempotent.
    ensure_profile(&client.pool, &base).await.unwrap();

    // Mutating model_digest for an existing profile_id MUST fail.
    let mut mutated = base.clone();
    mutated.model_digest = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff".into();
    let err = ensure_profile(&client.pool, &mutated).await.unwrap_err();
    assert!(matches!(err.0, ErrorCode::ConflictChanged));

    // Worker script digest verification rejects tampered digest.
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../scripts/semantic-inference/server.py");
    assert!(verify_worker_script_digest(&script, &base.model_digest).is_ok());
    assert_eq!(
        verify_worker_script_digest(&script, "bad-digest").unwrap_err().code,
        "worker_digest_mismatch"
    );
}

#[tokio::test]
async fn durable_jobs_lease_recovery_failure_backoff_and_late_publication_guard() {
    let mut client = TestClient::knowledge().await;
    let profile = SemanticProfile::default_candidate();
    ensure_profile(&client.pool, &profile).await.unwrap();

    let src = client.source("Original source text with UNIQUE_SOURCE_SECRET_XYZ99").await;
    let rec = client
        .record(
            "Initial synthetic body for indexing lifecycle verification.",
            vec![src["id"].as_str().unwrap().into()],
        )
        .await;
    let record_id = rec["id"].as_str().unwrap().to_owned();
    let rev1_id = rec["head_revision_id"].as_str().unwrap().to_owned();

    // Job was durably enqueued inside the same business write transaction.
    let state: String = sqlx::query_scalar(
        "SELECT state FROM semantic_index_jobs WHERE revision_id = $1 AND profile_id = $2",
    )
    .bind(&rev1_id)
    .bind(DEFAULT_PROFILE_ID)
    .fetch_one(&client.pool)
    .await
    .unwrap();
    assert_eq!(state, "pending");

    // Reconcile is idempotent and inserts 0 duplicate jobs for already-enqueued revision.
    assert_eq!(
        reconcile_missing_jobs(&client.pool, DEFAULT_PROFILE_ID)
            .await
            .unwrap(),
        0
    );

    // 1. Expired lease recovery: claim job at t=100 with 10s lease, abandon it, reclaim at t=115.
    let claimed_first = claim_next_job(&client.pool, DEFAULT_PROFILE_ID, 100, 10)
        .await
        .unwrap()
        .expect("pending job must be claimable");
    assert_eq!(claimed_first.revision_id, rev1_id);
    assert_eq!(claimed_first.attempts, 1);

    // Before lease expiry (t=105), another worker cannot steal it.
    assert!(
        claim_next_job(&client.pool, DEFAULT_PROFILE_ID, 105, 10)
            .await
            .unwrap()
            .is_none()
    );

    // After lease expiry (t=115), worker recovers the expired lease.
    let reclaimed = claim_next_job(&client.pool, DEFAULT_PROFILE_ID, 115, 30)
        .await
        .unwrap()
        .expect("expired lease must be recoverable");
    assert_eq!(reclaimed.revision_id, rev1_id);
    assert_eq!(reclaimed.attempts, 2);

    // 2. Inference failure records non-sensitive error_code and backoff without corrupting embeddings.
    let embedder = Arc::new(ToggleEmbedder {
        fail: AtomicBool::new(true),
    });
    let outcome = complete_claimed_job(&client.pool, embedder.as_ref(), &reclaimed, 115, 60)
        .await
        .unwrap();
    assert_eq!(
        outcome,
        JobOutcome::Failed {
            code: "inference_unavailable"
        }
    );
    let (failed_state, err_code): (String, Option<String>) = sqlx::query_as(
        "SELECT state, error_code FROM semantic_index_jobs WHERE revision_id = $1 AND profile_id = $2",
    )
    .bind(&rev1_id)
    .bind(DEFAULT_PROFILE_ID)
    .fetch_one(&client.pool)
    .await
    .unwrap();
    assert_eq!(failed_state, "failed");
    assert_eq!(err_code.as_deref(), Some("inference_unavailable"));

    // Not claimable before backoff expires (t=150), claimable once backoff elapsed (t=180).
    assert!(
        claim_next_job(&client.pool, DEFAULT_PROFILE_ID, 150, 30)
            .await
            .unwrap()
            .is_none()
    );
    let retried = claim_next_job(&client.pool, DEFAULT_PROFILE_ID, 180, 30)
        .await
        .unwrap()
        .expect("failed job must retry after backoff");

    // 3. Late publication guard: advance the record to rev2 BEFORE rev1's inference publishes!
    let edit_reply = client
        .post(
            &format!("/api/wikis/insight/records/{record_id}/proposals"),
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "base_revision_id": rev1_id,
                "body_markdown": "Updated revision 2 body replacing revision 1.",
                "epistemic_kind": "verified_fact",
                "source_ids": [src["id"].as_str().unwrap()]
            }),
        )
        .await;
    assert_eq!(edit_reply.status, 201);
    let rev2_id = edit_reply.body["revision_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(rev1_id, rev2_id);

    // Now rev1 finishes inference late — MUST cancel as stale and write ZERO vectors for rev1!
    embedder.fail.store(false, Ordering::SeqCst);
    let late_outcome = complete_claimed_job(&client.pool, embedder.as_ref(), &retried, 185, 60)
        .await
        .unwrap();
    assert_eq!(late_outcome, JobOutcome::CancelledStale);

    let rev1_vecs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM semantic_embeddings WHERE revision_id = $1",
    )
    .bind(&rev1_id)
    .fetch_one(&client.pool)
    .await
    .unwrap();
    assert_eq!(rev1_vecs, 0, "stale revision must never publish embeddings");

    // Indexing rev2 succeeds and reaches 100 % coverage (0 uncovered active records).
    let processed = index_all_pending(&client.pool, embedder.as_ref(), DEFAULT_PROFILE_ID, 200)
        .await
        .unwrap();
    assert_eq!(processed, 1);
    assert_eq!(
        uncovered_eligible_count(&client.pool, DEFAULT_PROFILE_ID)
            .await
            .unwrap(),
        0
    );
    let rev2_vecs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM semantic_embeddings WHERE revision_id = $1",
    )
    .bind(&rev2_id)
    .fetch_one(&client.pool)
    .await
    .unwrap();
    assert!(rev2_vecs >= 1);
}

#[tokio::test]
async fn multi_chunk_segmentation_and_source_passage_exclusion() {
    let mut client = TestClient::knowledge().await;
    let profile = SemanticProfile::default_candidate();
    ensure_profile(&client.pool, &profile).await.unwrap();

    // Long entry exceeding 256 tokens MUST split into >= 2 chunks without silent truncation.
    let long_body = (0..320)
        .map(|i| format!("architecturetoken{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let chunks = segment_passage("Long architecture handbook", &long_body, 256);
    assert!(
        chunks.len() >= 2,
        "long entry must produce multiple chunks, got {}",
        chunks.len()
    );

    let src = client
        .source("SOURCE_ONLY_DO_NOT_INDEX_88421 xylophone submarine barometer")
        .await;
    let rec = client
        .record(&long_body, vec![src["id"].as_str().unwrap().into()])
        .await;
    let record_id = rec["id"].as_str().unwrap().to_owned();
    let rev_id = rec["head_revision_id"].as_str().unwrap().to_owned();

    // Claimed job contains ONLY title + body_markdown, NEVER original_sources.body.
    let claimed = claim_next_job(&client.pool, DEFAULT_PROFILE_ID, 100, 60)
        .await
        .unwrap()
        .unwrap();
    assert!(!claimed.body_markdown.contains("SOURCE_ONLY_DO_NOT_INDEX_88421"));
    assert!(!claimed.title.contains("SOURCE_ONLY_DO_NOT_INDEX_88421"));

    let worker = LocalInferenceWorker::from_repo_root();
    let outcome = complete_claimed_job(&client.pool, &worker, &claimed, 100, 60)
        .await
        .unwrap();
    match outcome {
        JobOutcome::Published { chunks } => assert!(chunks >= 2),
        other => panic!("expected multi-chunk Published outcome, got {other:?}"),
    }

    let stored_chunks: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM semantic_embeddings WHERE record_id = $1 AND revision_id = $2",
    )
    .bind(&record_id)
    .bind(&rev_id)
    .fetch_one(&client.pool)
    .await
    .unwrap();
    assert!(stored_chunks >= 2);
}

#[test]
fn a_model_directory_selects_the_real_model_profile() {
    let real = SemanticProfile::for_model_dir(Some("C:/models/e5-small"));
    assert_eq!(real.profile_id, "e5-small-onnx-v1");
    assert_eq!(
        real.model_digest,
        "ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665"
    );
    assert_eq!(real.dimension, SEMANTIC_DIMENSION as i32);
    for unset in [None, Some(""), Some("  ")] {
        assert_eq!(SemanticProfile::for_model_dir(unset), SemanticProfile::default_candidate());
    }
}
