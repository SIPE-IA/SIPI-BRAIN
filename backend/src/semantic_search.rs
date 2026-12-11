use crate::{
    access, db,
    models::{ApiError, ErrorCode, User},
    semantic_index::{
        EmbedKind, SemanticEmbedder, SemanticProfile, count_tokens, default_embedder,
        format_pgvector_literal, uncovered_eligible_count,
    },
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use std::sync::Arc;

pub const DEFAULT_LIMIT: i32 = 5;
pub const MAX_LIMIT: i32 = 20;
pub const MAX_QUERY_CHARS: usize = 512;

/// Runtime configuration for semantic search availability and inference.
/// Disabled by default (`isolated_eval_mode = false`); activation in normal service
/// requires verified evidence matching `deployed_artifact_digest` + `expected_profile_id`
/// + `expected_model_digest` AND 100 % target coverage.
#[derive(Clone)]
pub struct SemanticRuntime {
    pub embedder: Arc<dyn SemanticEmbedder>,
    pub expected_profile_id: String,
    pub expected_model_digest: String,
    pub deployed_artifact_digest: String,
    /// Strictly restricted to isolated SC-003 candidate evaluation environments.
    /// Never enabled by default in production/normal server startup.
    pub isolated_eval_mode: bool,
}

impl Default for SemanticRuntime {
    fn default() -> Self {
        let profile = SemanticProfile::configured();
        Self {
            embedder: default_embedder(),
            expected_profile_id: profile.profile_id,
            expected_model_digest: profile.model_digest.clone(),
            deployed_artifact_digest: profile.model_digest,
            isolated_eval_mode: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WebSemanticSearchInput {
    pub query: String,
    pub limit: Option<serde_json::Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentSemanticSearchInput {
    pub client_id: String,
    pub project_id: String,
    pub query: String,
    pub limit: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticSearchHit {
    pub record_id: String,
    pub revision_id: String,
    pub title: String,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticSearchResponse {
    pub results: Vec<SemanticSearchHit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActivationCheck {
    Enabled { profile_id: String },
    Disabled(&'static str),
}

/// Single shared activation gate governing BOTH web and agent semantic search channels.
pub async fn evaluate_activation(
    pool: &PgPool,
    runtime: &SemanticRuntime,
) -> Result<ActivationCheck, ApiError> {
    if runtime.isolated_eval_mode {
        let profile_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM semantic_profiles
                WHERE profile_id = $1 AND model_digest = $2
            )",
        )
        .bind(&runtime.expected_profile_id)
        .bind(&runtime.expected_model_digest)
        .fetch_one(pool)
        .await?;
        if !profile_exists {
            return Ok(ActivationCheck::Disabled("profile_missing_or_incompatible"));
        }
        return Ok(ActivationCheck::Enabled {
            profile_id: runtime.expected_profile_id.clone(),
        });
    }

    let row: Option<(bool, Option<String>, Option<String>, bool, bool, bool)> = sqlx::query_as(
        "SELECT enabled, active_profile_id, artifact_digest,
                evidence_verified, web_channel_verified, agent_channel_verified
         FROM semantic_activation_state
         WHERE id = 1",
    )
    .fetch_optional(pool)
    .await?;

    let Some((
        enabled,
        active_profile_id,
        artifact_digest,
        evidence_verified,
        web_verified,
        agent_verified,
    )) = row
    else {
        return Ok(ActivationCheck::Disabled("activation_state_missing"));
    };

    if !enabled {
        return Ok(ActivationCheck::Disabled("disabled_by_default"));
    }
    if !(evidence_verified && web_verified && agent_verified) {
        return Ok(ActivationCheck::Disabled("evidence_incomplete"));
    }
    let Some(profile_id) = active_profile_id else {
        return Ok(ActivationCheck::Disabled("profile_unset"));
    };
    let Some(stored_artifact) = artifact_digest else {
        return Ok(ActivationCheck::Disabled("artifact_unset"));
    };
    if profile_id != runtime.expected_profile_id
        || stored_artifact != runtime.deployed_artifact_digest
    {
        return Ok(ActivationCheck::Disabled("artifact_or_profile_mismatch"));
    }

    let profile_digest_matches: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM semantic_profiles
            WHERE profile_id = $1 AND model_digest = $2
        )",
    )
    .bind(&profile_id)
    .bind(&runtime.expected_model_digest)
    .fetch_one(pool)
    .await?;
    if !profile_digest_matches {
        return Ok(ActivationCheck::Disabled("model_digest_mismatch"));
    }

    // Require 100 % coverage of eligible active entries in the target database.
    let uncovered = uncovered_eligible_count(pool, &profile_id).await?;
    if uncovered > 0 {
        return Ok(ActivationCheck::Disabled("coverage_incomplete"));
    }

    Ok(ActivationCheck::Enabled { profile_id })
}

#[derive(Clone, Debug)]
pub struct ActivationEvidence {
    pub profile_id: String,
    pub artifact_digest: String,
    pub evidence_verified: bool,
    pub web_channel_verified: bool,
    pub agent_channel_verified: bool,
}

/// Enables semantic search for BOTH channels atomically ONLY when evidence, deployed digest/profile,
/// and 100 % target coverage all pass. Otherwise leaves or forces BOTH channels disabled.
pub async fn set_activation_state(
    pool: &PgPool,
    runtime: &SemanticRuntime,
    operator_id: &str,
    enable: bool,
    evidence: Option<ActivationEvidence>,
) -> Result<ActivationCheck, ApiError> {
    if !enable {
        let operator_id = operator_id.to_owned();
        db::write(pool, move |conn| {
            let operator_id = operator_id.clone();
            Box::pin(async move {
                sqlx::query(
                    "UPDATE semantic_activation_state
                     SET enabled = false, updated_by = $1, updated_at = $2
                     WHERE id = 1",
                )
                .bind(&operator_id)
                .bind(db::now())
                .execute(&mut *conn)
                .await?;
                Ok(())
            })
        })
        .await?;
        return Ok(ActivationCheck::Disabled("disabled_by_operator"));
    }

    let Some(ev) = evidence else {
        return Err(ApiError(ErrorCode::InvalidInput));
    };
    if !(ev.evidence_verified && ev.web_channel_verified && ev.agent_channel_verified) {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    if ev.profile_id != runtime.expected_profile_id
        || ev.artifact_digest != runtime.deployed_artifact_digest
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let profile_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM semantic_profiles
            WHERE profile_id = $1 AND model_digest = $2
        )",
    )
    .bind(&ev.profile_id)
    .bind(&runtime.expected_model_digest)
    .fetch_one(pool)
    .await?;
    if !profile_ok {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    if uncovered_eligible_count(pool, &ev.profile_id).await? > 0 {
        return Err(ApiError(ErrorCode::ConflictChanged));
    }

    let operator_id = operator_id.to_owned();
    let ev_clone = ev.clone();
    db::write(pool, move |conn| {
        let operator_id = operator_id.clone();
        let ev = ev_clone.clone();
        Box::pin(async move {
            sqlx::query(
                "UPDATE semantic_activation_state
                 SET enabled = true,
                     active_profile_id = $1,
                     artifact_digest = $2,
                     evidence_verified = true,
                     web_channel_verified = true,
                     agent_channel_verified = true,
                     updated_by = $3,
                     updated_at = $4
                 WHERE id = 1",
            )
            .bind(&ev.profile_id)
            .bind(&ev.artifact_digest)
            .bind(&operator_id)
            .bind(db::now())
            .execute(&mut *conn)
            .await?;
            Ok(())
        })
    })
    .await?;

    evaluate_activation(pool, runtime).await
}

fn validate_query_and_limit(
    raw_query: &str,
    raw_limit: Option<&serde_json::Value>,
    max_tokens: usize,
) -> Result<(String, i64), ApiError> {
    let trimmed = raw_query.trim();
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || trimmed.chars().count() > MAX_QUERY_CHARS
        || count_tokens(trimmed) > max_tokens
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let limit = match raw_limit {
        None => i64::from(DEFAULT_LIMIT),
        Some(val) => {
            // Strictly integer 1..=20 (reject floats, strings, booleans, nulls, out of range).
            let Some(n) = val.as_i64() else {
                return Err(ApiError(ErrorCode::InvalidInput));
            };
            if !(1..=i64::from(MAX_LIMIT)).contains(&n) {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            n
        }
    };
    Ok((trimmed.to_owned(), limit))
}

/// Web channel semantic search:
/// 1. Validates query & limit strictly (no silent truncation).
/// 2. Authorizes user session & wiki assignment BEFORE inference (404 indistinguishable if denied).
/// 3. Checks shared activation gate -> 503 if unavailable.
/// 4. Embeds query -> 503 if inference fails.
/// 5. Re-applies wiki, company permissions, active state, head revision, and exact cosine distance
///    in a single SQL read, grouping by record BEFORE applying LIMIT.
pub async fn web_semantic_search(
    pool: &PgPool,
    runtime: &SemanticRuntime,
    user: &User,
    wiki_id: &str,
    input: WebSemanticSearchInput,
) -> Result<SemanticSearchResponse, ApiError> {
    let (query_text, limit) =
        validate_query_and_limit(&input.query, input.limit.as_ref(), runtime.embedder.max_tokens())?;

    // Step 1: Authorize BEFORE invoking availability gate or model inference.
    {
        let mut conn = pool.acquire().await?;
        access::wiki_access_on(&mut conn, &user.id, wiki_id, false).await?;
    }

    // Step 2: Check shared activation gate.
    let profile_id = match evaluate_activation(pool, runtime).await? {
        ActivationCheck::Enabled { profile_id } => profile_id,
        ActivationCheck::Disabled(_) => return Err(ApiError(ErrorCode::ServiceUnavailable)),
    };

    // Step 3: Embed query outside any DB transaction/lock.
    let query_batch = vec![format!("query: {query_text}")];
    let vectors = runtime
        .embedder
        .embed(EmbedKind::Query, &query_batch)
        .await
        .map_err(|e| {
            if e.code == "query_exceeds_token_limit" || e.code == "invalid_input" {
                ApiError(ErrorCode::InvalidInput)
            } else {
                ApiError(ErrorCode::ServiceUnavailable)
            }
        })?;
    let query_literal = format_pgvector_literal(&vectors[0])
        .map_err(|_| ApiError(ErrorCode::ServiceUnavailable))?;

    // Step 4: Single read transaction re-verifying wiki access, company read permissions,
    // active head revision, and exact cosine ranking (deduplicated per record BEFORE limit).
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    access::wiki_access_on(&mut tx, &user.id, wiki_id, false).await?;
    let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();

    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT
             ranked.record_id,
             ranked.revision_id,
             ranked.title,
             COALESCE(
                 (SELECT json_agg(s.id ORDER BY s.id COLLATE \"C\")::text
                  FROM source_references f
                  JOIN original_sources s ON s.id = f.source_id
                  WHERE f.revision_id = ranked.revision_id
                    AND s.wiki_id = ranked.wiki_id),
                 '[]'
             ) AS source_ids_json
         FROM (
             SELECT
                 r.id AS record_id,
                 r.head_revision_id AS revision_id,
                 r.title AS title,
                 r.wiki_id AS wiki_id,
                 MIN(e.embedding <=> $1::vector) AS best_distance
             FROM records r
             JOIN semantic_embeddings e
               ON e.record_id = r.id
              AND e.revision_id = r.head_revision_id
              AND e.profile_id = $2
             WHERE r.wiki_id = $3
               AND r.state = 'active'
               AND (
                   r.company_id IS NULL OR EXISTS (
                       SELECT 1 FROM company_permissions p
                       WHERE p.subject_kind = 'user'
                         AND p.subject_id = $4
                         AND p.wiki_id = r.wiki_id
                         AND p.company_id = r.company_id
                         AND p.action = 'read'
                         AND p.revoked_at IS NULL
                         AND (p.expires_at IS NULL OR p.expires_at > $5)
                         AND (p.project_id IS NULL OR p.project_id = r.project_id)
                   )
               )
             GROUP BY r.id, r.head_revision_id, r.title, r.wiki_id
             ORDER BY best_distance ASC, r.id COLLATE \"C\" ASC
             LIMIT $6
         ) ranked
         ORDER BY ranked.best_distance ASC, ranked.record_id COLLATE \"C\" ASC",
    )
    .bind(&query_literal)
    .bind(&profile_id)
    .bind(wiki_id)
    .bind(&user.id)
    .bind(now_unix)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    parse_hits(rows)
}

/// Agent private channel semantic search (mTLS -> stdio -> Insight router ONLY):
/// 1. Validates query, limit, client_id, project_id strictly.
/// 2. Authorizes verified Insight principal & live read grant BEFORE inference -> 403 if denied.
/// 3. Checks shared activation gate -> 503 if unavailable.
/// 4. Embeds query -> 503 if inference fails.
/// 5. Re-applies principal, wiki, client/project grant, active head revision, epistemic kind
///    (`verified_fact` | `decision`), no open dispute, and project-scoped references in ONE SQL read.
pub async fn agent_semantic_search(
    pool: &PgPool,
    runtime: &SemanticRuntime,
    agent_id: &str,
    input: AgentSemanticSearchInput,
) -> Result<SemanticSearchResponse, ApiError> {
    if input.client_id.trim().is_empty() || input.project_id.trim().is_empty() {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let (query_text, limit) =
        validate_query_and_limit(&input.query, input.limit.as_ref(), runtime.embedder.max_tokens())?;

    // Step 1: Authorize BEFORE checking activation or calling inference.
    let _wiki_id = {
        let mut conn = pool.acquire().await?;
        authorize_insight_read(&mut conn, agent_id, &input.client_id, &input.project_id).await?
    };

    // Step 2: Check shared activation gate.
    let profile_id = match evaluate_activation(pool, runtime).await? {
        ActivationCheck::Enabled { profile_id } => profile_id,
        ActivationCheck::Disabled(_) => return Err(ApiError(ErrorCode::ServiceUnavailable)),
    };

    // Step 3: Embed query outside any DB transaction/lock.
    let query_batch = vec![format!("query: {query_text}")];
    let vectors = runtime
        .embedder
        .embed(EmbedKind::Query, &query_batch)
        .await
        .map_err(|e| {
            if e.code == "query_exceeds_token_limit" || e.code == "invalid_input" {
                ApiError(ErrorCode::InvalidInput)
            } else {
                ApiError(ErrorCode::ServiceUnavailable)
            }
        })?;
    let query_literal = format_pgvector_literal(&vectors[0])
        .map_err(|_| ApiError(ErrorCode::ServiceUnavailable))?;

    // Step 4: Single read transaction re-verifying principal, grant, scope, eligibility,
    // references, and exact cosine distance (deduplicated per record BEFORE limit).
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let wiki_id =
        authorize_insight_read(&mut tx, agent_id, &input.client_id, &input.project_id).await?;

    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT
             ranked.record_id,
             ranked.revision_id,
             ranked.title,
             ranked.source_ids_json
         FROM (
             SELECT
                 r.id AS record_id,
                 r.head_revision_id AS revision_id,
                 r.title AS title,
                 MIN(e.embedding <=> $1::vector) AS best_distance,
                 (
                     SELECT json_agg(s.id ORDER BY s.id COLLATE \"C\")::text
                     FROM source_references f
                     JOIN original_sources s ON s.id = f.source_id
                     WHERE f.revision_id = r.head_revision_id
                       AND s.wiki_id = r.wiki_id
                       AND s.project_id = r.project_id
                 ) AS source_ids_json
             FROM records r
             JOIN revisions v
               ON v.id = r.head_revision_id
              AND v.record_id = r.id
             JOIN semantic_embeddings e
               ON e.record_id = r.id
              AND e.revision_id = r.head_revision_id
              AND e.profile_id = $2
             WHERE r.wiki_id = $3
               AND r.client_id = $4
               AND r.project_id = $5
               AND r.state = 'active'
               AND v.epistemic_kind IN ('verified_fact', 'decision')
               AND NOT EXISTS (
                   SELECT 1 FROM insight_decision_disputes d
                   WHERE d.record_id = r.id
                     AND d.disputed_revision_id = r.head_revision_id
                     AND d.state = 'open'
               )
               AND NOT EXISTS (
                   SELECT 1 FROM edit_conflicts c
                   WHERE c.record_id = r.id
                     AND c.state = 'pending'
               )
               AND EXISTS (
                   SELECT 1 FROM source_references f
                   JOIN original_sources s ON s.id = f.source_id
                   WHERE f.revision_id = v.id
                     AND s.wiki_id = r.wiki_id
                     AND s.project_id = r.project_id
               )
               AND NOT EXISTS (
                   SELECT 1 FROM source_references f
                   JOIN original_sources s ON s.id = f.source_id
                   WHERE f.revision_id = v.id
                     AND (s.wiki_id <> r.wiki_id OR s.project_id IS DISTINCT FROM r.project_id)
               )
             GROUP BY r.id, r.head_revision_id, r.title
             ORDER BY best_distance ASC, r.id COLLATE \"C\" ASC
             LIMIT $6
         ) ranked
         ORDER BY ranked.best_distance ASC, ranked.record_id COLLATE \"C\" ASC",
    )
    .bind(&query_literal)
    .bind(&profile_id)
    .bind(&wiki_id)
    .bind(&input.client_id)
    .bind(&input.project_id)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    parse_hits(rows)
}

async fn authorize_insight_read(
    conn: &mut PgConnection,
    agent_id: &str,
    client_id: &str,
    project_id: &str,
) -> Result<String, ApiError> {
    sqlx::query_scalar(
        "SELECT w.id
         FROM insight_principals p
         JOIN agents a ON a.id = p.agent_id AND a.active = true
         JOIN users u ON u.id = p.author_id AND u.active = false AND u.insight_technical_author = true
         JOIN wikis w ON w.agent_id = a.id
         JOIN insight_grants g ON g.agent_id = a.id AND g.can_read = true
         JOIN projects pr ON pr.id = g.project_id AND pr.client_id = g.client_id
         WHERE a.id = $1 AND g.client_id = $2 AND g.project_id = $3",
    )
    .bind(agent_id)
    .bind(client_id)
    .bind(project_id)
    .fetch_optional(conn)
    .await?
    .ok_or(ApiError(ErrorCode::Forbidden))
}

fn parse_hits(
    rows: Vec<(String, String, String, String)>,
) -> Result<SemanticSearchResponse, ApiError> {
    let mut results = Vec::with_capacity(rows.len());
    for (record_id, revision_id, title, source_ids_json) in rows {
        let source_ids: Vec<String> = serde_json::from_str(&source_ids_json)
            .map_err(|_| ApiError(ErrorCode::InternalError))?;
        results.push(SemanticSearchHit {
            record_id,
            revision_id,
            title,
            source_ids,
        });
    }
    Ok(SemanticSearchResponse { results })
}
