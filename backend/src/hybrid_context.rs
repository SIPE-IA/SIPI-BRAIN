use crate::{
    access,
    insight_memory::{VerifiedInsightAgent, authority},
    models::{ApiError, ErrorCode, User},
    semantic_index::{EmbedKind, count_tokens, format_pgvector_literal},
    semantic_search::{self, ActivationCheck, MAX_QUERY_CHARS, SemanticRuntime},
    tech_graph::{
        DependencyDisputeView, GraphScope, ImpactDirection, ImpactEdge, ImpactEntity,
        MAX_IMPACT_HOPS, expand_graph_neighborhood_on, validate_anchor_entity_ids,
    },
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use std::collections::{HashMap, HashSet};

pub const DEFAULT_HYBRID_HOPS: i32 = 2;
pub const DEFAULT_HYBRID_LIMIT: i64 = 10;
pub const MAX_HYBRID_LIMIT: i64 = 20;
pub const MAX_ANCHOR_ENTITIES: usize = 5;
const HYBRID_ENTITY_LIMIT: i64 = 30;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WebHybridContextInput {
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub anchor_entity_ids: Vec<String>,
    pub max_hops: Option<serde_json::Value>,
    pub limit: Option<serde_json::Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentHybridContextInput {
    pub client_id: String,
    pub project_id: String,
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub anchor_entity_ids: Vec<String>,
    pub max_hops: Option<serde_json::Value>,
    pub limit: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct HybridRecordHit {
    pub record_id: String,
    pub revision_id: String,
    pub title: String,
    pub origin: String,
    pub hop_distance: i32,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct HybridContextResponse {
    pub semantic_status: String,
    pub records: Vec<HybridRecordHit>,
    pub entities: Vec<ImpactEntity>,
    pub edges: Vec<ImpactEdge>,
    pub disputes: Vec<DependencyDisputeView>,
}

fn parse_strict_int(
    raw: Option<&serde_json::Value>,
    default: i64,
    min: i64,
    max: i64,
) -> Result<i64, ApiError> {
    match raw {
        None => Ok(default),
        Some(val) => {
            let Some(n) = val.as_i64() else {
                return Err(ApiError(ErrorCode::InvalidInput));
            };
            if !(min..=max).contains(&n) {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            Ok(n)
        }
    }
}

fn validate_hybrid_params(
    raw_query: Option<&str>,
    raw_anchors: &[String],
    raw_max_hops: Option<&serde_json::Value>,
    raw_limit: Option<&serde_json::Value>,
    max_tokens: usize,
) -> Result<(Option<String>, Vec<String>, i32, i64), ApiError> {
    let anchors = validate_anchor_entity_ids(raw_anchors, MAX_ANCHOR_ENTITIES)?;
    let query = match raw_query {
        None => None,
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                if trimmed.contains('\0')
                    || trimmed.chars().count() > MAX_QUERY_CHARS
                    || count_tokens(trimmed) > max_tokens
                {
                    return Err(ApiError(ErrorCode::InvalidInput));
                }
                Some(trimmed.to_owned())
            }
        }
    };
    if query.is_none() && anchors.is_empty() {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let max_hops = parse_strict_int(
        raw_max_hops,
        i64::from(DEFAULT_HYBRID_HOPS),
        1,
        MAX_IMPACT_HOPS,
    )? as i32;
    let limit = parse_strict_int(raw_limit, DEFAULT_HYBRID_LIMIT, 1, MAX_HYBRID_LIMIT)?;
    Ok((query, anchors, max_hops, limit))
}

async fn resolve_semantic_plan(
    pool: &PgPool,
    runtime: &SemanticRuntime,
    query: Option<&str>,
    has_anchors: bool,
) -> Result<(String, Option<(String, String)>), ApiError> {
    let activation = semantic_search::evaluate_activation(pool, runtime).await?;
    let Some(query_text) = query else {
        let status = match activation {
            ActivationCheck::Enabled { .. } => "enabled",
            ActivationCheck::Disabled(_) => "unavailable",
        };
        return Ok((status.to_owned(), None));
    };

    let profile_id = match activation {
        ActivationCheck::Enabled { profile_id } => profile_id,
        ActivationCheck::Disabled(_) => {
            if has_anchors {
                return Ok(("unavailable".to_owned(), None));
            }
            return Err(ApiError(ErrorCode::ServiceUnavailable));
        }
    };

    let query_batch = vec![format!("query: {query_text}")];
    match runtime.embedder.embed(EmbedKind::Query, &query_batch).await {
        Ok(vectors) => {
            if let Some(vec) = vectors.first() {
                if let Ok(literal) = format_pgvector_literal(vec) {
                    return Ok(("enabled".to_owned(), Some((profile_id, literal))));
                }
            }
            if has_anchors {
                Ok(("unavailable".to_owned(), None))
            } else {
                Err(ApiError(ErrorCode::ServiceUnavailable))
            }
        }
        Err(err) => {
            if err.code == "query_exceeds_token_limit" || err.code == "invalid_input" {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            if has_anchors {
                Ok(("unavailable".to_owned(), None))
            } else {
                Err(ApiError(ErrorCode::ServiceUnavailable))
            }
        }
    }
}

fn parse_sources(json_raw: &str) -> Result<Vec<String>, ApiError> {
    serde_json::from_str::<Vec<String>>(json_raw).map_err(|_| ApiError(ErrorCode::InternalError))
}

async fn fetch_linked_seed_entities_on(
    conn: &mut PgConnection,
    wiki_id: &str,
    record_ids: &[String],
) -> Result<Vec<String>, ApiError> {
    if record_ids.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT entity_id
         FROM tech_entity_knowledge_links
         WHERE wiki_id = $1 AND record_id = ANY($2)
         GROUP BY entity_id
         ORDER BY entity_id COLLATE \"C\" ASC",
    )
    .bind(wiki_id)
    .bind(record_ids)
    .fetch_all(conn)
    .await?;
    Ok(ids)
}

/// Merges direct semantic hits and graph-expanded linked records using the deterministic
/// 70 % semantic / 30 % graph-expansion mixed quota (FR-009, `hybrid-context-quota.txt`):
/// - For `limit >= 3`, reserves `max(1, floor(limit * 30 / 100))` slots for distinct
///   `origin: "graph_expansion"` records and `limit - graph_quota` for `origin: "semantic"`.
/// - For `limit < 3`, reserves `0` slots for graph expansion (semantic first).
/// - Surplus slots from either bucket are redistributed to the other bucket so up to `limit`
///   unique records are returned, with semantic hits first (cosine order) followed by graph
///   expansion hits (`hop_distance ASC, record_id COLLATE "C" ASC`).
fn merge_hybrid_records(
    semantic_hits: Vec<HybridRecordHit>,
    graph_links: Vec<crate::tech_graph::ImpactLinkedRecord>,
    limit: usize,
) -> Vec<HybridRecordHit> {
    if limit == 0 {
        return Vec::new();
    }

    // Step 1: Deduplicate semantic hits preserving exact cosine order.
    let mut sem_seen: HashSet<String> = HashSet::new();
    let mut dedup_sem: Vec<HybridRecordHit> = Vec::with_capacity(semantic_hits.len());
    for hit in semantic_hits {
        if sem_seen.insert(hit.record_id.clone()) {
            dedup_sem.push(hit);
        }
    }

    // Step 2: Deduplicate graph-expanded links keeping minimal hop_distance, ordered deterministically.
    let mut best_graph: HashMap<String, HybridRecordHit> = HashMap::new();
    for link in graph_links {
        let candidate = HybridRecordHit {
            record_id: link.record_id.clone(),
            revision_id: link.revision_id,
            title: link.title,
            origin: "graph_expansion".to_owned(),
            hop_distance: link.hop_distance,
            source_ids: link.source_ids,
        };
        match best_graph.get(&link.record_id) {
            Some(existing) if existing.hop_distance <= candidate.hop_distance => {}
            _ => {
                best_graph.insert(link.record_id, candidate);
            }
        }
    }
    let mut dedup_graph: Vec<HybridRecordHit> = best_graph.into_values().collect();
    dedup_graph.sort_by(|a, b| {
        a.hop_distance
            .cmp(&b.hop_distance)
            .then_with(|| a.record_id.cmp(&b.record_id))
    });

    // Step 3: Compute mixed quota (floor(limit * 30 / 100), minimum 1 when limit >= 3).
    let graph_quota = if limit < 3 {
        0
    } else {
        ((limit * 30) / 100).max(1)
    };
    let semantic_quota = limit.saturating_sub(graph_quota);

    let mut chosen_sem: Vec<HybridRecordHit> = Vec::with_capacity(limit);
    let mut chosen_graph: Vec<HybridRecordHit> = Vec::with_capacity(limit);
    let mut selected_ids: HashSet<String> = HashSet::new();

    // Primary semantic allocation (up to 70 %).
    for hit in &dedup_sem {
        if chosen_sem.len() >= semantic_quota {
            break;
        }
        if selected_ids.insert(hit.record_id.clone()) {
            chosen_sem.push(hit.clone());
        }
    }

    // Primary graph-expansion allocation (up to 30 %, excluding already selected semantic hits).
    for hit in &dedup_graph {
        if chosen_graph.len() >= graph_quota {
            break;
        }
        if selected_ids.insert(hit.record_id.clone()) {
            chosen_graph.push(hit.clone());
        }
    }

    // Surplus redistribution: fill remaining slots from unused semantic hits first, then graph hits.
    for hit in dedup_sem {
        if chosen_sem.len() + chosen_graph.len() >= limit {
            break;
        }
        if selected_ids.insert(hit.record_id.clone()) {
            chosen_sem.push(hit);
        }
    }
    for hit in dedup_graph {
        if chosen_sem.len() + chosen_graph.len() >= limit {
            break;
        }
        if selected_ids.insert(hit.record_id.clone()) {
            chosen_graph.push(hit);
        }
    }

    chosen_sem.extend(chosen_graph);
    chosen_sem
}

pub async fn web_hybrid_context(
    pool: &PgPool,
    runtime: &SemanticRuntime,
    user: &User,
    wiki_id: &str,
    input: WebHybridContextInput,
) -> Result<HybridContextResponse, ApiError> {
    let (query_text, anchors, max_hops, limit) = validate_hybrid_params(
        input.query.as_deref(),
        &input.anchor_entity_ids,
        input.max_hops.as_ref(),
        input.limit.as_ref(),
        runtime.embedder.max_tokens(),
    )?;

    // Step 1: Authorize BEFORE checking activation or invoking inference.
    {
        let mut conn = pool.acquire().await?;
        access::wiki_access_on(&mut conn, &user.id, wiki_id, false).await?;
    }

    // Step 2: Check shared activation gate + run query embedding outside DB transaction.
    let (semantic_status, semantic_plan) =
        resolve_semantic_plan(pool, runtime, query_text.as_deref(), !anchors.is_empty()).await?;

    // Step 3: Execute semantic seed retrieval + bounded graph expansion in ONE consistent snapshot.
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    access::wiki_access_on(&mut tx, &user.id, wiki_id, false).await?;
    let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();

    let mut semantic_hits = Vec::new();
    let mut semantic_record_ids = Vec::new();
    if let Some((ref profile_id, ref query_literal)) = semantic_plan {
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
        .bind(query_literal)
        .bind(profile_id)
        .bind(wiki_id)
        .bind(&user.id)
        .bind(now_unix)
        .bind(limit)
        .fetch_all(&mut *tx)
        .await?;

        for (record_id, revision_id, title, sources_json) in rows {
            semantic_record_ids.push(record_id.clone());
            semantic_hits.push(HybridRecordHit {
                record_id,
                revision_id,
                title,
                origin: "semantic".to_owned(),
                hop_distance: 0,
                source_ids: parse_sources(&sources_json)?,
            });
        }
    }

    // Collect seed entities from explicit anchors + top semantic hits' knowledge links.
    let mut seed_entities = anchors;
    let mut seen_seeds: HashSet<String> = seed_entities.iter().cloned().collect();
    // Use top 3 semantic hits to seed graph expansion so unrelated low-rank hits don't flood the neighborhood.
    let seed_records_slice = &semantic_record_ids[..semantic_record_ids.len().min(3)];
    for eid in fetch_linked_seed_entities_on(&mut tx, wiki_id, seed_records_slice).await? {
        if seen_seeds.insert(eid.clone()) {
            seed_entities.push(eid);
        }
    }

    let expansion = expand_graph_neighborhood_on(
        &mut tx,
        GraphScope::Web {
            wiki_id,
            user_id: &user.id,
            now_unix,
        },
        &seed_entities,
        ImpactDirection::Both,
        max_hops,
        HYBRID_ENTITY_LIMIT,
        true,
    )
    .await?;
    tx.commit().await?;

    let records = merge_hybrid_records(semantic_hits, expansion.linked_records, limit as usize);
    Ok(HybridContextResponse {
        semantic_status,
        records,
        entities: expansion.entities,
        edges: expansion.edges,
        disputes: expansion.disputes,
    })
}

pub async fn agent_hybrid_context(
    pool: &PgPool,
    runtime: &SemanticRuntime,
    agent_id: &str,
    input: AgentHybridContextInput,
) -> Result<HybridContextResponse, ApiError> {
    if input.client_id.trim().is_empty() || input.project_id.trim().is_empty() {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let (query_text, anchors, max_hops, limit) = validate_hybrid_params(
        input.query.as_deref(),
        &input.anchor_entity_ids,
        input.max_hops.as_ref(),
        input.limit.as_ref(),
        runtime.embedder.max_tokens(),
    )?;

    let principal = VerifiedInsightAgent(agent_id.to_owned());

    // Step 1: Authorize verified Insight principal & live read grant BEFORE inference.
    {
        let mut conn = pool.acquire().await?;
        authority(
            &mut conn,
            &principal,
            &input.client_id,
            &input.project_id,
            None,
        )
        .await?;
    }

    // Step 2: Check shared activation gate + embed query outside DB transaction.
    let (semantic_status, semantic_plan) =
        resolve_semantic_plan(pool, runtime, query_text.as_deref(), !anchors.is_empty()).await?;

    // Step 3: Single REPEATABLE READ READ ONLY snapshot for semantic + graph expansion.
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let (wiki_id, _author_id) = authority(
        &mut tx,
        &principal,
        &input.client_id,
        &input.project_id,
        None,
    )
    .await?;

    let mut semantic_hits = Vec::new();
    let mut semantic_record_ids = Vec::new();
    if let Some((ref profile_id, ref query_literal)) = semantic_plan {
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
                   AND r.company_id IS NULL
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
        .bind(query_literal)
        .bind(profile_id)
        .bind(&wiki_id)
        .bind(&input.client_id)
        .bind(&input.project_id)
        .bind(limit)
        .fetch_all(&mut *tx)
        .await?;

        for (record_id, revision_id, title, sources_json) in rows {
            semantic_record_ids.push(record_id.clone());
            semantic_hits.push(HybridRecordHit {
                record_id,
                revision_id,
                title,
                origin: "semantic".to_owned(),
                hop_distance: 0,
                source_ids: parse_sources(&sources_json)?,
            });
        }
    }

    let mut seed_entities = anchors;
    let mut seen_seeds: HashSet<String> = seed_entities.iter().cloned().collect();
    let seed_records_slice = &semantic_record_ids[..semantic_record_ids.len().min(3)];
    for eid in fetch_linked_seed_entities_on(&mut tx, &wiki_id, seed_records_slice).await? {
        if seen_seeds.insert(eid.clone()) {
            seed_entities.push(eid);
        }
    }

    let expansion = expand_graph_neighborhood_on(
        &mut tx,
        GraphScope::Agent {
            wiki_id: &wiki_id,
            client_id: &input.client_id,
            project_id: &input.project_id,
        },
        &seed_entities,
        ImpactDirection::Both,
        max_hops,
        HYBRID_ENTITY_LIMIT,
        true,
    )
    .await?;
    tx.commit().await?;

    let records = merge_hybrid_records(semantic_hits, expansion.linked_records, limit as usize);
    Ok(HybridContextResponse {
        semantic_status,
        records,
        entities: expansion.entities,
        edges: expansion.edges,
        disputes: expansion.disputes,
    })
}
