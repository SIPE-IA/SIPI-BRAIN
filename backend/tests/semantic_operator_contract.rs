mod common;

use common::TestClient;
use serde_json::{Value, json};
use sipibrain::{
    semantic_index::{
        DEFAULT_PROFILE_ID, EmbedError, EmbedFuture, EmbedKind, SemanticEmbedder, SemanticProfile,
        LocalInferenceWorker, claim_next_job, complete_claimed_job, ensure_profile, index_all_pending,
    },
    semantic_ops::{SemanticRetryResult, SemanticStatusReport},
};
use std::process::Command;

struct AlwaysFailEmbedder;

impl SemanticEmbedder for AlwaysFailEmbedder {
    fn embed<'a>(&'a self, _kind: EmbedKind, _texts: &'a [String]) -> EmbedFuture<'a> {
        Box::pin(async { Err(EmbedError::new("inference_unavailable")) })
    }
}

fn run_cli(dsn: &str, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .env("SIPIBRAIN_DATABASE_URL", dsn)
        .args(args)
        .output()
        .expect("sipibrain binary must execute")
}

#[tokio::test]
async fn operator_cli_authorizes_before_access_reports_zero_content_and_retries_idempotently() {
    let mut client = TestClient::knowledge().await;
    let profile = SemanticProfile::default_candidate();
    ensure_profile(&client.pool, &profile).await.unwrap();

    let src = client.source("Sensitive synthetic source content never shown in CLI").await;
    let rec = client
        .post(
            "/api/wikis/insight/records",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "kind": "prompt",
                "title": "SECRET_TITLE_DO_NOT_LEAK_771",
                "body_markdown": "SECRET_BODY_DO_NOT_LEAK_882",
                "project_id": null,
                "client_id": null,
                "epistemic_kind": "verified_fact",
                "source_ids": [src["id"].as_str().unwrap()]
            }),
        )
        .await;
    assert_eq!(rec.status, 201);
    let record_id = rec.body["id"].as_str().unwrap().to_owned();
    let rev_id = rec.body["head_revision_id"]
        .as_str()
        .unwrap()
        .to_owned();

    // Force the job into `failed` state with backoff in the future.
    let claimed = claim_next_job(&client.pool, DEFAULT_PROFILE_ID, 100, 60)
        .await
        .unwrap()
        .unwrap();
    complete_claimed_job(&client.pool, &AlwaysFailEmbedder, &claimed, 100, 3600)
        .await
        .unwrap();

    client.db.grant_runtime_writes(&client.pool).await;
    let dsn = client.db.runtime_dsn.as_str();

    // 1. Unauthorized programmer or missing operator is rejected BEFORE inspecting jobs.
    for bad_op in ["one", "unknown-user", ""] {
        let out = run_cli(
            dsn,
            &[
                "semantic-index",
                "status",
                "--wiki-id",
                "insight",
                "--profile-id",
                DEFAULT_PROFILE_ID,
                "--operator",
                bad_op,
            ],
        );
        assert!(
            !out.status.success(),
            "non-admin operator '{bad_op}' must be rejected"
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("Operator authorization required"),
            "unexpected stderr for operator '{bad_op}': {stderr}"
        );
        assert!(!stderr.contains(&record_id));
    }

    // 2. Authorized admin operator sees failed job with error_code and ZERO record content/credentials.
    let status_out = run_cli(
        dsn,
        &[
            "semantic-index",
            "status",
            "--wiki-id",
            "insight",
            "--profile-id",
            DEFAULT_PROFILE_ID,
            "--operator",
            "admin",
        ],
    );
    assert!(
        status_out.status.success(),
        "status failed: {}",
        String::from_utf8_lossy(&status_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&status_out.stdout);
    assert!(!stdout.contains("SECRET_TITLE_DO_NOT_LEAK_771"));
    assert!(!stdout.contains("SECRET_BODY_DO_NOT_LEAK_882"));
    assert!(!stdout.contains("Sensitive synthetic source"));
    assert!(!stdout.contains(common::PASSWORD));

    let report: SemanticStatusReport = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(report.wiki_id, "insight");
    assert_eq!(report.eligible_total, 1);
    assert_eq!(report.ready_count, 0);
    assert_eq!(report.pending_or_failed.len(), 1);
    assert_eq!(report.pending_or_failed[0].record_id, record_id);
    assert_eq!(report.pending_or_failed[0].revision_id, rev_id);
    assert_eq!(report.pending_or_failed[0].state, "failed");
    assert_eq!(
        report.pending_or_failed[0].error_code.as_deref(),
        Some("inference_unavailable")
    );

    // 3. Retry rejects obsolete revision_id.
    let obsolete = run_cli(
        dsn,
        &[
            "semantic-index",
            "retry",
            "--record-id",
            &record_id,
            "--profile-id",
            DEFAULT_PROFILE_ID,
            "--revision-id",
            "stale-rev-id",
            "--operator",
            "admin",
        ],
    );
    assert!(!obsolete.status.success());

    // 4. Retry requeues current failed head revision, and repeating is idempotent (`already_queued`).
    let first_retry = run_cli(
        dsn,
        &[
            "semantic-index",
            "retry",
            "--record-id",
            &record_id,
            "--profile-id",
            DEFAULT_PROFILE_ID,
            "--revision-id",
            &rev_id,
            "--operator",
            "admin",
        ],
    );
    assert!(first_retry.status.success());
    let first_json: SemanticRetryResult =
        serde_json::from_slice(&first_retry.stdout).unwrap();
    assert_eq!(first_json.outcome, "requeued");

    let second_retry = run_cli(
        dsn,
        &[
            "semantic-index",
            "retry",
            "--record-id",
            &record_id,
            "--profile-id",
            DEFAULT_PROFILE_ID,
            "--operator",
            "admin",
        ],
    );
    assert!(second_retry.status.success());
    let second_json: SemanticRetryResult =
        serde_json::from_slice(&second_retry.stdout).unwrap();
    assert_eq!(second_json.outcome, "already_queued");

    let job_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM semantic_index_jobs WHERE record_id = $1 AND profile_id = $2",
    )
    .bind(&record_id)
    .bind(DEFAULT_PROFILE_ID)
    .fetch_one(&client.pool)
    .await
    .unwrap();
    assert_eq!(job_count, 1, "idempotent retry must not create duplicate jobs");

    // 5. Standard wiki record listing remains completely operational during index failure/retry.
    let list_reply = client.get("/api/wikis/insight/records").await;
    assert_eq!(list_reply.status, 200);
    let items: &Vec<Value> = list_reply.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
}

#[tokio::test]
async fn operator_activates_only_with_both_channels_verified_and_full_coverage() {
    let mut client = TestClient::knowledge().await;
    ensure_profile(&client.pool, &SemanticProfile::default_candidate()).await.unwrap();
    let src = client.source("Synthetic source for activation").await;
    client.record("Synthetic body for activation", vec![src["id"].as_str().unwrap().into()]).await;
    client.db.grant_runtime_writes(&client.pool).await;
    let dsn = client.db.runtime_dsn.clone();
    let enabled = || async {
        sqlx::query_scalar::<_, bool>("SELECT enabled FROM semantic_activation_state WHERE id = 1")
            .fetch_one(&client.pool)
            .await
            .unwrap()
    };
    let activate = ["semantic-index", "activate", "--operator", "admin", "--web-verified", "--agent-verified"];

    // Not yet indexed: coverage is below 100 %.
    assert!(!run_cli(&dsn, &activate).status.success());
    assert!(!enabled().await);

    index_all_pending(
        &client.pool,
        &LocalInferenceWorker::from_repo_root(),
        DEFAULT_PROFILE_ID,
        time::OffsetDateTime::now_utc().unix_timestamp(),
    )
    .await
    .unwrap();

    // One channel is not enough, and only an administrator may do it.
    assert!(!run_cli(&dsn, &activate[..5]).status.success());
    let mut outsider = activate;
    outsider[3] = "nobody";
    assert!(!run_cli(&dsn, &outsider).status.success());
    assert!(!enabled().await);

    let ok = run_cli(&dsn, &activate);
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    assert!(enabled().await);

    assert!(run_cli(&dsn, &["semantic-index", "deactivate", "--operator", "admin"]).status.success());
    assert!(!enabled().await);
}
