use crate::{
    semantic_search::{ActivationCheck, ActivationEvidence, SemanticRuntime, set_activation_state},
    db,
    models::{ApiError, ErrorCode},
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticStatusItem {
    pub record_id: String,
    pub revision_id: String,
    pub state: String,
    pub error_code: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticStatusReport {
    pub wiki_id: String,
    pub profile_id: String,
    pub eligible_total: i64,
    pub ready_count: i64,
    pub pending_or_failed: Vec<SemanticStatusItem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticRetryResult {
    pub record_id: String,
    pub revision_id: String,
    pub profile_id: String,
    pub outcome: String,
}

async fn authorize_operator_on(
    conn: &mut PgConnection,
    operator_username: &str,
) -> Result<String, ApiError> {
    let trimmed = operator_username.trim();
    if trimmed.is_empty() {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    sqlx::query_scalar(
        "SELECT id FROM users WHERE username = $1 AND active = true AND role = 'admin'",
    )
    .bind(trimmed)
    .fetch_optional(conn)
    .await?
    .ok_or(ApiError(ErrorCode::Forbidden))
}

/// Turns semantic search and everything built on it on or off, for both channels at once.
/// Turning it on states that the operator verified the evaluation on the web and agent channels.
pub async fn set_semantic_activation(
    pool: &PgPool,
    runtime: &SemanticRuntime,
    operator_username: &str,
    enable: bool,
    web_verified: bool,
    agent_verified: bool,
) -> Result<ActivationCheck, ApiError> {
    let mut conn = pool.acquire().await?;
    let operator_id = authorize_operator_on(&mut conn, operator_username).await?;
    drop(conn);
    let evidence = enable.then(|| ActivationEvidence {
        profile_id: runtime.expected_profile_id.clone(),
        artifact_digest: runtime.deployed_artifact_digest.clone(),
        evidence_verified: web_verified && agent_verified,
        web_channel_verified: web_verified,
        agent_channel_verified: agent_verified,
    });
    set_activation_state(pool, runtime, &operator_id, enable, evidence).await
}

/// Private read-only operator status query for eligible records not yet `ready` in `(wiki_id, profile_id)`.
/// Authorizes the operator BEFORE inspecting any jobs or wiki metadata; never returns record content.
pub async fn semantic_index_status(
    pool: &PgPool,
    operator_username: &str,
    wiki_id: &str,
    profile_id: &str,
) -> Result<SemanticStatusReport, ApiError> {
    let mut tx = pool.begin().await?;
    authorize_operator_on(&mut tx, operator_username).await?;

    let wiki_exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM wikis WHERE id = $1)")
            .bind(wiki_id)
            .fetch_one(&mut *tx)
            .await?;
    if !wiki_exists {
        return Err(ApiError(ErrorCode::NotFound));
    }

    let profile_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM semantic_profiles WHERE profile_id = $1)",
    )
    .bind(profile_id)
    .fetch_one(&mut *tx)
    .await?;
    if !profile_exists {
        return Err(ApiError(ErrorCode::NotFound));
    }

    let eligible_total: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM records WHERE wiki_id = $1 AND state = 'active'",
    )
    .bind(wiki_id)
    .fetch_one(&mut *tx)
    .await?;

    let ready_count: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM records r
         JOIN semantic_index_jobs j
           ON j.record_id = r.id
          AND j.revision_id = r.head_revision_id
          AND j.profile_id = $1
         WHERE r.wiki_id = $2
           AND r.state = 'active'
           AND j.state = 'ready'
           AND EXISTS (
               SELECT 1 FROM semantic_embeddings e
               WHERE e.record_id = r.id
                 AND e.revision_id = r.head_revision_id
                 AND e.profile_id = $1
           )",
    )
    .bind(profile_id)
    .bind(wiki_id)
    .fetch_one(&mut *tx)
    .await?;

    let rows: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT
             r.id,
             r.head_revision_id,
             COALESCE(j.state, 'missing') AS job_state,
             j.error_code
         FROM records r
         LEFT JOIN semantic_index_jobs j
           ON j.record_id = r.id
          AND j.revision_id = r.head_revision_id
          AND j.profile_id = $1
         WHERE r.wiki_id = $2
           AND r.state = 'active'
           AND (
               j.state IS NULL
               OR j.state <> 'ready'
               OR NOT EXISTS (
                   SELECT 1 FROM semantic_embeddings e
                   WHERE e.record_id = r.id
                     AND e.revision_id = r.head_revision_id
                     AND e.profile_id = $1
               )
           )
         ORDER BY r.id COLLATE \"C\" ASC",
    )
    .bind(profile_id)
    .bind(wiki_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let pending_or_failed = rows
        .into_iter()
        .map(|(record_id, revision_id, state, error_code)| SemanticStatusItem {
            record_id,
            revision_id,
            state,
            error_code,
        })
        .collect();

    Ok(SemanticStatusReport {
        wiki_id: wiki_id.to_owned(),
        profile_id: profile_id.to_owned(),
        eligible_total,
        ready_count,
        pending_or_failed,
    })
}

/// Private operator retry for a failed job on the CURRENT active head revision of `record_id`.
/// Idempotent: repeating while already `pending` or `running` returns `already_queued` / `already_running`
/// without creating a second job. Rejects ineligible records, obsolete revisions, or unauthorized operators.
pub async fn semantic_index_retry(
    pool: &PgPool,
    operator_username: &str,
    record_id: &str,
    profile_id: &str,
    expected_revision_id: Option<&str>,
) -> Result<SemanticRetryResult, ApiError> {
    let operator = operator_username.to_owned();
    let record_id = record_id.to_owned();
    let profile_id = profile_id.to_owned();
    let expected_revision = expected_revision_id.map(str::to_owned);

    db::write(pool, move |conn| {
        let (operator, record_id, profile_id, expected_revision) = (
            operator.clone(),
            record_id.clone(),
            profile_id.clone(),
            expected_revision.clone(),
        );
        Box::pin(async move {
            authorize_operator_on(conn, &operator).await?;

            let profile_exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM semantic_profiles WHERE profile_id = $1)",
            )
            .bind(&profile_id)
            .fetch_one(&mut *conn)
            .await?;
            if !profile_exists {
                return Err(ApiError(ErrorCode::NotFound));
            }

            let rec: Option<(String, String)> = sqlx::query_as(
                "SELECT head_revision_id, state FROM records WHERE id = $1",
            )
            .bind(&record_id)
            .fetch_optional(&mut *conn)
            .await?;
            let Some((head_revision_id, state)) = rec else {
                return Err(ApiError(ErrorCode::NotFound));
            };
            if state != "active" {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            if let Some(exp) = expected_revision.as_deref() {
                if exp != head_revision_id {
                    return Err(ApiError(ErrorCode::ConflictChanged));
                }
            }

            let job_state: Option<String> = sqlx::query_scalar(
                "SELECT state FROM semantic_index_jobs
                 WHERE record_id = $1 AND revision_id = $2 AND profile_id = $3",
            )
            .bind(&record_id)
            .bind(&head_revision_id)
            .bind(&profile_id)
            .fetch_optional(&mut *conn)
            .await?;

            let outcome = match job_state.as_deref() {
                Some("failed") => {
                    sqlx::query(
                        "UPDATE semantic_index_jobs
                         SET state = 'pending',
                             next_attempt_at = 0,
                             lease_expires_at = NULL,
                             error_code = NULL,
                             updated_at = $1
                         WHERE record_id = $2 AND revision_id = $3 AND profile_id = $4",
                    )
                    .bind(db::now())
                    .bind(&record_id)
                    .bind(&head_revision_id)
                    .bind(&profile_id)
                    .execute(&mut *conn)
                    .await?;
                    "requeued"
                }
                Some("pending") => "already_queued",
                Some("running") => "already_running",
                Some("ready") => return Err(ApiError(ErrorCode::ConflictChanged)),
                _ => return Err(ApiError(ErrorCode::InvalidInput)),
            };

            Ok(SemanticRetryResult {
                record_id,
                revision_id: head_revision_id,
                profile_id,
                outcome: outcome.to_owned(),
            })
        })
    })
    .await
}
