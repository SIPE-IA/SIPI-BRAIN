use axum::{
    Extension, Json, Router,
    extract::{
        Path as RoutePath, Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{StatusCode, header},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use std::collections::HashSet;

use crate::{
    access, db,
    models::{ApiError, EpistemicKind, ErrorCode, RecordInput, RecordKind, User},
    services,
};

// Only trusted in-process middleware can assert a verified service identity.
#[derive(Clone)]
pub struct VerifiedInsightAgent(pub String);

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveInput {
    client_id: String,
    project_id: String,
    task_id: String,
    submission_id: String,
    epistemic_kind: EpistemicKind,
    title: String,
    body_markdown: String,
    source_ids: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RevisionUpdateInput {
    client_id: String,
    project_id: String,
    task_id: String,
    submission_id: String,
    base_revision_id: String,
    epistemic_kind: EpistemicKind,
    body_markdown: String,
    source_ids: Vec<String>,
    explicit_substitution: bool,
    change_note: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PendingQuestionInput {
    client_id: String,
    project_id: String,
    task_id: String,
    submission_id: String,
    question_text: String,
    origin_ref: String,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskUsageInput {
    client_id: String,
    project_id: String,
    observed_models: Vec<String>,
    total_tokens: Option<i64>,
}

pub(crate) fn router(pool: PgPool) -> Router {
    Router::new()
        .route("/records", post(save))
        .route("/records/{record_id}", get(get_record_citation))
        .route("/records/{record_id}/revisions", post(update_revision))
        .route("/pending-questions", post(save_pending_question))
        .route("/tasks/{task_id}/usage", put(record_task_usage))
        .route("/context", get(context))
        .with_state(pool)
}

/// Private router used exclusively by the mTLS -> stdio channel (`local_memory_stdio.rs`).
/// Mounts `/semantic-search`, `/graph/*`, and `/hybrid-context` ONLY on the private agent channel,
/// never on the public HTTP router.
pub fn private_router_with_semantic(
    pool: PgPool,
    semantic: crate::semantic_search::SemanticRuntime,
) -> Router {
    let semantic_route = Router::new()
        .route("/semantic-search", post(agent_semantic_search_handler))
        .route("/hybrid-context", post(agent_hybrid_context_handler))
        .with_state((pool.clone(), semantic));
    let graph_routes = Router::new()
        .route("/graph/entities", post(agent_create_graph_entity_handler))
        .route("/graph/edges", post(agent_create_graph_edge_handler))
        .route("/graph/links", post(agent_create_graph_link_handler))
        .route(
            "/graph/entities/{entity_id}/impact",
            get(agent_graph_impact_handler),
        )
        .with_state(pool.clone());
    router(pool).merge(semantic_route).merge(graph_routes)
}

async fn agent_semantic_search_handler(
    State((pool, runtime)): State<(PgPool, crate::semantic_search::SemanticRuntime)>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    payload: Result<Json<crate::semantic_search::AgentSemanticSearchInput>, JsonRejection>,
) -> Result<
    (
        [(header::HeaderName, &'static str); 1],
        Json<crate::semantic_search::SemanticSearchResponse>,
    ),
    ApiError,
> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Json(input) = payload.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let response =
        crate::semantic_search::agent_semantic_search(&pool, &runtime, &agent.0, input).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(response)))
}

async fn agent_hybrid_context_handler(
    State((pool, runtime)): State<(PgPool, crate::semantic_search::SemanticRuntime)>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    payload: Result<Json<crate::hybrid_context::AgentHybridContextInput>, JsonRejection>,
) -> Result<
    (
        [(header::HeaderName, &'static str); 1],
        Json<crate::hybrid_context::HybridContextResponse>,
    ),
    ApiError,
> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Json(input) = payload.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let response =
        crate::hybrid_context::agent_hybrid_context(&pool, &runtime, &agent.0, input).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(response)))
}

async fn agent_create_graph_entity_handler(
    State(pool): State<PgPool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    payload: Result<Json<crate::tech_graph::AgentCreateEntityInput>, JsonRejection>,
) -> Result<
    (
        StatusCode,
        [(header::HeaderName, &'static str); 1],
        Json<crate::tech_graph::TechEntityDetail>,
    ),
    ApiError,
> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Json(input) = payload.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let detail = crate::tech_graph::agent_create_entity(&pool, &agent, input).await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(detail),
    ))
}

async fn agent_create_graph_edge_handler(
    State(pool): State<PgPool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    payload: Result<Json<crate::tech_graph::AgentCreateEdgeInput>, JsonRejection>,
) -> Result<
    (
        StatusCode,
        [(header::HeaderName, &'static str); 1],
        Json<crate::tech_graph::DependencyEdgeView>,
    ),
    ApiError,
> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Json(input) = payload.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let edge = crate::tech_graph::agent_create_edge(&pool, &agent, input).await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(edge),
    ))
}

async fn agent_create_graph_link_handler(
    State(pool): State<PgPool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    payload: Result<Json<crate::tech_graph::AgentCreateLinkInput>, JsonRejection>,
) -> Result<
    (
        StatusCode,
        [(header::HeaderName, &'static str); 1],
        Json<crate::tech_graph::EntityKnowledgeLinkView>,
    ),
    ApiError,
> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Json(input) = payload.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let link = crate::tech_graph::agent_link_record(&pool, &agent, input).await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(link),
    ))
}

async fn agent_graph_impact_handler(
    State(pool): State<PgPool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    RoutePath(entity_id): RoutePath<String>,
    query: Result<Query<crate::tech_graph::AgentImpactQuery>, QueryRejection>,
) -> Result<
    (
        [(header::HeaderName, &'static str); 1],
        Json<crate::tech_graph::ImpactAnalysisResponse>,
    ),
    ApiError,
> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Query(query) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let impact = crate::tech_graph::agent_impact_analysis(&pool, &agent, &entity_id, query).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(impact)))
}

pub(crate) fn validate_source_list(sources: &[String]) -> Result<(), ApiError> {
    const MAX_SOURCE_REFERENCES: usize = 32;
    if sources.is_empty()
        || sources.len() > MAX_SOURCE_REFERENCES
        || sources.iter().any(|s| s.trim().is_empty())
        || sources.iter().collect::<HashSet<_>>().len() != sources.len()
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    Ok(())
}

pub(crate) fn parse_submission_uuid(value: &str) -> Result<String, ApiError> {
    uuid::Uuid::parse_str(value)
        .map(|u| u.to_string())
        .map_err(|_| ApiError(ErrorCode::InvalidInput))
}

pub(crate) fn payload_fingerprint(value: impl Serialize) -> Result<String, ApiError> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&value).map_err(|_| ApiError(ErrorCode::InvalidInput))?)
    ))
}

pub(crate) async fn authority(
    conn: &mut PgConnection,
    agent: &VerifiedInsightAgent,
    client_id: &str,
    project_id: &str,
    write_task: Option<&str>,
) -> Result<(String, String), ApiError> {
    let sql = if write_task.is_some() {
        "SELECT w.id, p.author_id FROM insight_principals p
         JOIN agents a ON a.id=p.agent_id AND a.active = true
         JOIN users u ON u.id=p.author_id AND u.active = false AND u.insight_technical_author = true
         JOIN wikis w ON w.agent_id=a.id
         JOIN insight_grants g ON g.agent_id=a.id
         JOIN projects pr ON pr.id=g.project_id AND pr.client_id=g.client_id
         WHERE a.id=$1 AND g.client_id=$2 AND g.project_id=$3
           AND g.can_write = true AND EXISTS (
               SELECT 1 FROM insight_tasks t WHERE t.agent_id=a.id AND t.wiki_id=w.id
                AND t.client_id=g.client_id AND t.project_id=g.project_id AND t.id=$4
           )
         FOR SHARE OF a, g"
    } else {
        "SELECT w.id, p.author_id FROM insight_principals p
         JOIN agents a ON a.id=p.agent_id AND a.active = true
         JOIN users u ON u.id=p.author_id AND u.active = false AND u.insight_technical_author = true
         JOIN wikis w ON w.agent_id=a.id
         JOIN insight_grants g ON g.agent_id=a.id
         JOIN projects pr ON pr.id=g.project_id AND pr.client_id=g.client_id
         WHERE a.id=$1 AND g.client_id=$2 AND g.project_id=$3
           AND g.can_read = true"
    };
    let mut query = sqlx::query_as(sql)
        .bind(&agent.0)
        .bind(client_id)
        .bind(project_id);
    if let Some(task_id) = write_task {
        query = query.bind(task_id);
    }
    query
        .fetch_optional(conn)
        .await?
        .ok_or(ApiError(ErrorCode::Forbidden))
}

pub(crate) async fn verify_project_sources(
    conn: &mut PgConnection,
    wiki: &str,
    project_id: &str,
    source_ids: &[String],
) -> Result<(), ApiError> {
    let mut query = sqlx::QueryBuilder::<sqlx::Postgres>::new(
        "SELECT count(*) FROM original_sources WHERE wiki_id=",
    );
    query
        .push_bind(wiki)
        .push(" AND project_id=")
        .push_bind(project_id)
        .push(" AND id IN (");
    let mut params = query.separated(", ");
    for id in source_ids {
        params.push_bind(id);
    }
    params.push_unseparated(")");
    let found: i64 = query.build_query_scalar().fetch_one(conn).await?;
    if found != source_ids.len() as i64 {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    Ok(())
}

/// Verifies human session + active wiki assignment + active project-scoped read
/// permission granted by a designated SIPECOM permission manager.
/// Denies uniformly with `404 not_found` without revealing resource existence.
async fn require_human_insight_scope_on(
    conn: &mut PgConnection,
    user_id: &str,
    wiki_id: &str,
    client_id: &str,
    project_id: &str,
) -> Result<(), ApiError> {
    access::assignment_on(conn, user_id, wiki_id).await?;
    let permitted: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM insight_human_project_permissions p
            JOIN company_permission_managers m ON m.user_id = p.granted_by
            JOIN users mu ON mu.id = m.user_id
            WHERE p.user_id = $1
              AND p.wiki_id = $2
              AND p.client_id = $3
              AND p.project_id = $4
              AND p.active = true
              AND p.revoked_at IS NULL
              AND m.active = true
              AND mu.active = true
        )",
    )
    .bind(user_id)
    .bind(wiki_id)
    .bind(client_id)
    .bind(project_id)
    .fetch_one(conn)
    .await?;
    if !permitted {
        return Err(ApiError(ErrorCode::NotFound));
    }
    Ok(())
}

pub async fn grant_human_project_permission(
    pool: &PgPool,
    manager: &User,
    user_id: &str,
    wiki_id: &str,
    client_id: &str,
    project_id: &str,
) -> Result<(), ApiError> {
    let manager_id = manager.id.clone();
    let user_id = user_id.to_owned();
    let wiki_id = wiki_id.to_owned();
    let client_id = client_id.to_owned();
    let project_id = project_id.to_owned();
    db::write(pool, move |conn| {
        let manager_id = manager_id.clone();
        let user_id = user_id.clone();
        let wiki_id = wiki_id.clone();
        let client_id = client_id.clone();
        let project_id = project_id.clone();
        Box::pin(async move {
            access::require_company_permission_manager(conn, &manager_id).await?;
            let valid_scope: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND active = true)
                    AND EXISTS(SELECT 1 FROM wikis WHERE id = $2)
                    AND EXISTS(SELECT 1 FROM projects WHERE id = $3 AND client_id = $4)",
            )
            .bind(&user_id)
            .bind(&wiki_id)
            .bind(&project_id)
            .bind(&client_id)
            .fetch_one(&mut *conn)
            .await?;
            if !valid_scope {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            sqlx::query(
                "INSERT INTO insight_human_project_permissions
                 (user_id, wiki_id, client_id, project_id, granted_by, granted_at, revoked_at, active)
                 VALUES($1, $2, $3, $4, $5, $6, NULL, true)
                 ON CONFLICT(user_id, wiki_id, client_id, project_id) DO UPDATE SET
                   granted_by = excluded.granted_by,
                   granted_at = excluded.granted_at,
                   revoked_at = NULL,
                   active = true",
            )
            .bind(&user_id)
            .bind(&wiki_id)
            .bind(&client_id)
            .bind(&project_id)
            .bind(&manager_id)
            .bind(db::now())
            .execute(&mut *conn)
            .await?;
            Ok(())
        })
    })
    .await
}

pub async fn revoke_human_project_permission(
    pool: &PgPool,
    manager: &User,
    user_id: &str,
    wiki_id: &str,
    client_id: &str,
    project_id: &str,
) -> Result<(), ApiError> {
    let manager_id = manager.id.clone();
    let user_id = user_id.to_owned();
    let wiki_id = wiki_id.to_owned();
    let client_id = client_id.to_owned();
    let project_id = project_id.to_owned();
    db::write(pool, move |conn| {
        let manager_id = manager_id.clone();
        let user_id = user_id.clone();
        let wiki_id = wiki_id.clone();
        let client_id = client_id.clone();
        let project_id = project_id.clone();
        Box::pin(async move {
            access::require_company_permission_manager(conn, &manager_id).await?;
            sqlx::query(
                "UPDATE insight_human_project_permissions
                 SET active = false, revoked_at = $1
                 WHERE user_id = $2 AND wiki_id = $3 AND client_id = $4 AND project_id = $5",
            )
            .bind(db::now())
            .bind(&user_id)
            .bind(&wiki_id)
            .bind(&client_id)
            .bind(&project_id)
            .execute(&mut *conn)
            .await?;
            Ok(())
        })
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContextScope {
    client_id: String,
    project_id: String,
}

#[derive(Serialize)]
struct ContextRecord {
    record_id: String,
    revision_id: String,
    title: String,
    body_markdown: String,
    epistemic_kind: String,
    source_ids: Vec<String>,
}

#[derive(Serialize)]
struct ContextPendingQuestion {
    question_id: String,
    task_id: String,
    question_text: String,
    origin_ref: String,
    created_at: String,
}

#[derive(Serialize)]
pub struct ContextDispute {
    pub dispute_id: String,
    pub record_id: String,
    pub disputed_revision_id: String,
    pub original_source_ids: Vec<String>,
    pub contradicting_source_ids: Vec<String>,
    pub note: String,
    pub created_at: String,
}

#[derive(Serialize)]
struct Context {
    antecedentes: Vec<ContextRecord>,
    preguntas_pendientes: Vec<ContextPendingQuestion>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    disputas: Vec<ContextDispute>,
}

async fn context(
    State(pool): State<PgPool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    query: Result<Query<ContextScope>, QueryRejection>,
) -> Result<([(header::HeaderName, &'static str); 1], Json<Context>), ApiError> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Query(scope) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let (wiki, _) = authority(&mut tx, &agent, &scope.client_id, &scope.project_id, None).await?;
    let rows: Vec<(String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT r.id, v.id, r.title, v.body_markdown, v.epistemic_kind,
                COALESCE(json_agg(s.id ORDER BY s.id COLLATE \"C\"), '[]'::json)::text
         FROM records r
         JOIN revisions v ON v.id=r.head_revision_id AND v.record_id=r.id
         JOIN source_references f ON f.revision_id=v.id
         JOIN original_sources s ON s.id=f.source_id
         WHERE r.wiki_id=$1 AND r.client_id=$2 AND r.project_id=$3 AND r.state='active'
           AND v.epistemic_kind IN ('verified_fact','decision')
           AND NOT EXISTS (
               SELECT 1 FROM insight_decision_disputes d
               WHERE d.record_id = r.id
                 AND d.disputed_revision_id = r.head_revision_id
                 AND d.state = 'open'
           )
         GROUP BY r.id, v.id
         HAVING count(*)=sum(CASE WHEN s.wiki_id=r.wiki_id AND s.project_id=r.project_id
                                 THEN 1 ELSE 0 END)
         ORDER BY r.id COLLATE \"C\"",
    )
    .bind(&wiki)
    .bind(&scope.client_id)
    .bind(&scope.project_id)
    .fetch_all(&mut *tx)
    .await?;

    let question_rows: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, task_id, question_text, origin_ref, created_at
         FROM insight_pending_questions
         WHERE wiki_id = $1 AND client_id = $2 AND project_id = $3 AND state = 'pending'
         ORDER BY created_at, id",
    )
    .bind(&wiki)
    .bind(&scope.client_id)
    .bind(&scope.project_id)
    .fetch_all(&mut *tx)
    .await?;

    let dispute_rows: Vec<(String, String, String, String, String, String, String)> =
        sqlx::query_as(
            "SELECT d.id, d.record_id, d.disputed_revision_id, d.original_source_ids,
                    d.contradicting_source_ids, d.note, d.created_at
             FROM insight_decision_disputes d
             JOIN records r
               ON r.id = d.record_id
              AND r.head_revision_id = d.disputed_revision_id
              AND r.state = 'active'
             WHERE d.wiki_id = $1 AND d.client_id = $2 AND d.project_id = $3 AND d.state = 'open'
             ORDER BY d.created_at, d.id COLLATE \"C\"",
        )
        .bind(&wiki)
        .bind(&scope.client_id)
        .bind(&scope.project_id)
        .fetch_all(&mut *tx)
        .await?;

    tx.commit().await?;

    let antecedentes = rows
        .into_iter()
        .map(
            |(record_id, revision_id, title, body_markdown, epistemic_kind, source_ids)| {
                Ok(ContextRecord {
                    record_id,
                    revision_id,
                    title,
                    body_markdown,
                    epistemic_kind,
                    source_ids: serde_json::from_str(&source_ids)
                        .map_err(|_| ApiError(ErrorCode::InternalError))?,
                })
            },
        )
        .collect::<Result<_, ApiError>>()?;

    let preguntas_pendientes = question_rows
        .into_iter()
        .map(
            |(question_id, task_id, question_text, origin_ref, created_at)| ContextPendingQuestion {
                question_id,
                task_id,
                question_text,
                origin_ref,
                created_at,
            },
        )
        .collect();

    let disputas = dispute_rows
        .into_iter()
        .map(
            |(
                dispute_id,
                record_id,
                disputed_revision_id,
                original_source_ids,
                contradicting_source_ids,
                note,
                created_at,
            )| {
                Ok(ContextDispute {
                    dispute_id,
                    record_id,
                    disputed_revision_id,
                    original_source_ids: serde_json::from_str(&original_source_ids)
                        .map_err(|_| ApiError(ErrorCode::InternalError))?,
                    contradicting_source_ids: serde_json::from_str(&contradicting_source_ids)
                        .map_err(|_| ApiError(ErrorCode::InternalError))?,
                    note,
                    created_at,
                })
            },
        )
        .collect::<Result<_, ApiError>>()?;

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(Context {
            antecedentes,
            preguntas_pendientes,
            disputas,
        }),
    ))
}

#[derive(Serialize)]
struct Saved {
    record_id: String,
    revision_id: String,
}

async fn save(
    State(pool): State<PgPool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    body: Result<Json<SaveInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Saved>), ApiError> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Json(input) = body.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    validate_source_list(&input.source_ids)?;
    let kind = match input.epistemic_kind {
        EpistemicKind::VerifiedFact => RecordKind::Note,
        EpistemicKind::Decision => RecordKind::Decision,
        EpistemicKind::Assumption => return Err(ApiError(ErrorCode::InvalidInput)),
    };
    let receipt = db::write(&pool, move |conn| {
        let (agent, input, kind) = (agent.clone(), input.clone(), kind.clone());
        Box::pin(async move {
            let (wiki, author) = authority(
                conn,
                &agent,
                &input.client_id,
                &input.project_id,
                Some(&input.task_id),
            )
            .await?;
            let detail = services::create_record_on(
                conn,
                &author,
                &wiki,
                RecordInput {
                    submission_id: input.submission_id,
                    kind,
                    title: input.title,
                    body_markdown: input.body_markdown,
                    project_id: Some(input.project_id),
                    client_id: Some(input.client_id),
                    epistemic_kind: input.epistemic_kind,
                    source_ids: input.source_ids,
                },
                services::SourceScope::Project,
            )
            .await?;
            let record_id = detail.summary.id;
            sqlx::query(
                "INSERT INTO insight_record_tasks (record_id,task_id,revision_id) VALUES ($1,$2,$3)
                 ON CONFLICT(record_id) DO NOTHING",
            )
            .bind(&record_id)
            .bind(&input.task_id)
            .bind(&detail.revision.id)
            .execute(&mut *conn)
            .await?;
            let (task, revision_id): (String, String) = sqlx::query_as(
                "SELECT task_id, revision_id FROM insight_record_tasks WHERE record_id=$1",
            )
            .bind(&record_id)
            .fetch_one(conn)
            .await?;
            if task != input.task_id {
                return Err(ApiError(ErrorCode::IdempotencyConflict));
            }
            Ok(Saved {
                record_id,
                revision_id,
            })
        })
    })
    .await?;
    Ok((StatusCode::CREATED, Json(receipt)))
}

#[derive(Serialize)]
pub struct CitationSource {
    pub source_id: String,
    pub origin_kind: String,
    pub origin_ref: String,
    pub body: String,
    pub content_hash: String,
}

#[derive(Serialize)]
pub struct CitationRevision {
    pub revision_id: String,
    pub parent_revision_id: Option<String>,
    pub epistemic_kind: String,
    pub body_markdown: String,
    pub created_at: String,
    pub source_ids: Vec<String>,
}

#[derive(Serialize)]
pub struct InsightCitationDetail {
    pub record_id: String,
    pub wiki_id: String,
    pub client_id: String,
    pub project_id: String,
    pub head_revision_id: String,
    pub title: String,
    pub body_markdown: String,
    pub epistemic_kind: String,
    pub sources: Vec<CitationSource>,
    pub revisions: Vec<CitationRevision>,
    pub disputes: Vec<ContextDispute>,
}

async fn load_citation_detail_on(
    conn: &mut PgConnection,
    wiki_id: &str,
    client_id: &str,
    project_id: &str,
    record_id: &str,
    require_agent_eligibility: bool,
) -> Result<Option<InsightCitationDetail>, ApiError> {
    let header_sql = if require_agent_eligibility {
        "SELECT r.head_revision_id, r.title, v.body_markdown, v.epistemic_kind
         FROM records r
         JOIN revisions v ON v.id = r.head_revision_id AND v.record_id = r.id
         WHERE r.id = $1 AND r.wiki_id = $2 AND r.client_id = $3 AND r.project_id = $4
           AND r.state = 'active'
           AND v.epistemic_kind IN ('verified_fact', 'decision')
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
           )"
    } else {
        "SELECT r.head_revision_id, r.title, v.body_markdown, v.epistemic_kind
         FROM records r
         JOIN revisions v ON v.id = r.head_revision_id AND v.record_id = r.id
         WHERE r.id = $1 AND r.wiki_id = $2 AND r.client_id = $3 AND r.project_id = $4"
    };
    let header_row: Option<(String, String, String, String)> = sqlx::query_as(header_sql)
    .bind(record_id)
    .bind(wiki_id)
    .bind(client_id)
    .bind(project_id)
    .fetch_optional(&mut *conn)
    .await?;

    let Some((head_revision_id, title, body_markdown, epistemic_kind)) = header_row else {
        return Ok(None);
    };

    let rev_rows: Vec<(String, Option<String>, String, String, String, String)> = sqlx::query_as(
        "SELECT v.id, v.parent_revision_id, v.epistemic_kind, v.body_markdown, v.created_at,
                COALESCE(
                    (SELECT json_agg(s.id ORDER BY s.id COLLATE \"C\")::text
                     FROM source_references f
                     JOIN original_sources s ON s.id = f.source_id
                     WHERE f.revision_id = v.id AND s.wiki_id = $2 AND s.project_id = $3),
                    '[]'
                )
         FROM revisions v
         WHERE v.record_id = $1
         ORDER BY v.created_at ASC, v.id COLLATE \"C\" ASC",
    )
    .bind(record_id)
    .bind(wiki_id)
    .bind(project_id)
    .fetch_all(&mut *conn)
    .await?;

    let revisions: Vec<CitationRevision> = rev_rows
        .into_iter()
        .map(
            |(revision_id, parent_revision_id, epistemic_kind, body_markdown, created_at, sids)| {
                Ok(CitationRevision {
                    revision_id,
                    parent_revision_id,
                    epistemic_kind,
                    body_markdown,
                    created_at,
                    source_ids: serde_json::from_str(&sids)
                        .map_err(|_| ApiError(ErrorCode::InternalError))?,
                })
            },
        )
        .collect::<Result<_, ApiError>>()?;

    let dispute_rows: Vec<(String, String, String, String, String, String, String)> =
        sqlx::query_as(
            "SELECT id, record_id, disputed_revision_id, original_source_ids,
                    contradicting_source_ids, note, created_at
             FROM insight_decision_disputes
             WHERE record_id = $1 AND wiki_id = $2 AND client_id = $3 AND project_id = $4
             ORDER BY created_at, id",
        )
        .bind(record_id)
        .bind(wiki_id)
        .bind(client_id)
        .bind(project_id)
        .fetch_all(&mut *conn)
        .await?;

    let mut all_source_ids: Vec<String> = Vec::new();
    let mut seen_sources = HashSet::new();
    for rev in &revisions {
        for sid in &rev.source_ids {
            if seen_sources.insert(sid.clone()) {
                all_source_ids.push(sid.clone());
            }
        }
    }

    let disputes: Vec<ContextDispute> = dispute_rows
        .into_iter()
        .map(
            |(
                dispute_id,
                record_id,
                disputed_revision_id,
                original_source_ids,
                contradicting_source_ids,
                note,
                created_at,
            )| {
                let orig: Vec<String> = serde_json::from_str(&original_source_ids)
                    .map_err(|_| ApiError(ErrorCode::InternalError))?;
                let contra: Vec<String> = serde_json::from_str(&contradicting_source_ids)
                    .map_err(|_| ApiError(ErrorCode::InternalError))?;
                for sid in orig.iter().chain(contra.iter()) {
                    if seen_sources.insert(sid.clone()) {
                        all_source_ids.push(sid.clone());
                    }
                }
                Ok(ContextDispute {
                    dispute_id,
                    record_id,
                    disputed_revision_id,
                    original_source_ids: orig,
                    contradicting_source_ids: contra,
                    note,
                    created_at,
                })
            },
        )
        .collect::<Result<_, ApiError>>()?;

    let mut sources = Vec::new();
    if !all_source_ids.is_empty() {
        let mut query = sqlx::QueryBuilder::<sqlx::Postgres>::new(
            "SELECT id, origin_kind, origin_ref, body, content_hash
             FROM original_sources
             WHERE wiki_id = ",
        );
        query
            .push_bind(wiki_id)
            .push(" AND project_id = ")
            .push_bind(project_id)
            .push(" AND id IN (");
        let mut params = query.separated(", ");
        for sid in &all_source_ids {
            params.push_bind(sid);
        }
        params.push_unseparated(") ORDER BY id COLLATE \"C\"");
        let source_rows: Vec<(String, String, String, String, String)> =
            query.build_query_as().fetch_all(&mut *conn).await?;
        sources = source_rows
            .into_iter()
            .map(
                |(source_id, origin_kind, origin_ref, body, content_hash)| CitationSource {
                    source_id,
                    origin_kind,
                    origin_ref,
                    body,
                    content_hash,
                },
            )
            .collect();
    }

    Ok(Some(InsightCitationDetail {
        record_id: record_id.to_owned(),
        wiki_id: wiki_id.to_owned(),
        client_id: client_id.to_owned(),
        project_id: project_id.to_owned(),
        head_revision_id,
        title,
        body_markdown,
        epistemic_kind,
        sources,
        revisions,
        disputes,
    }))
}

async fn get_record_citation(
    State(pool): State<PgPool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    RoutePath(record_id): RoutePath<String>,
    query: Result<Query<ContextScope>, QueryRejection>,
) -> Result<([(header::HeaderName, &'static str); 1], Json<InsightCitationDetail>), ApiError> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Query(scope) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let (wiki, _) = authority(&mut tx, &agent, &scope.client_id, &scope.project_id, None).await?;
    let detail =
        load_citation_detail_on(&mut tx, &wiki, &scope.client_id, &scope.project_id, &record_id, true)
            .await?
            .ok_or(ApiError(ErrorCode::Forbidden))?;
    tx.commit().await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(detail)))
}

pub async fn human_citation_detail(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    record_id: &str,
) -> Result<InsightCitationDetail, ApiError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    access::assignment_on(&mut tx, &user.id, wiki_id).await?;
    let scope: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT client_id, project_id FROM records WHERE id = $1 AND wiki_id = $2")
            .bind(record_id)
            .bind(wiki_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((Some(client_id), Some(project_id))) = scope else {
        return Err(ApiError(ErrorCode::NotFound));
    };
    require_human_insight_scope_on(&mut tx, &user.id, wiki_id, &client_id, &project_id).await?;
    let detail =
        load_citation_detail_on(&mut tx, wiki_id, &client_id, &project_id, record_id, false)
            .await?
            .ok_or(ApiError(ErrorCode::NotFound))?;
    tx.commit().await?;
    Ok(detail)
}

#[derive(Serialize)]
struct RevisionOutcome {
    status: &'static str,
    record_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    revision_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    previous_revision_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dispute_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    disputed_revision_id: Option<String>,
    original_source_ids: Vec<String>,
    source_ids: Vec<String>,
}

async fn update_revision(
    State(pool): State<PgPool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    RoutePath(record_id): RoutePath<String>,
    body: Result<Json<RevisionUpdateInput>, JsonRejection>,
) -> Result<(StatusCode, Json<RevisionOutcome>), ApiError> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Json(mut input) = body.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    input.submission_id = parse_submission_uuid(&input.submission_id)?;
    validate_source_list(&input.source_ids)?;
    if input.epistemic_kind == EpistemicKind::Assumption
        || input.body_markdown.trim().is_empty()
        || input.change_note.trim().is_empty()
        || input.change_note.trim().chars().count() > 2000
        || input.base_revision_id.trim().is_empty()
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let hash = payload_fingerprint((&record_id, &input))?;

    let outcome = db::write(&pool, move |conn| {
        let (agent, record_id, input, hash) = (
            agent.clone(),
            record_id.clone(),
            input.clone(),
            hash.clone(),
        );
        Box::pin(async move {
            let (wiki, author) = authority(
                conn,
                &agent,
                &input.client_id,
                &input.project_id,
                Some(&input.task_id),
            )
            .await?;

            // Replay / idempotency check
            let previous: Option<(String, String, Option<String>, Option<String>, String)> =
                sqlx::query_as(
                    "SELECT payload_hash, outcome, revision_id, dispute_id, record_id
                     FROM insight_revision_submissions
                     WHERE author_id = $1 AND submission_id = $2",
                )
                .bind(&author)
                .bind(&input.submission_id)
                .fetch_optional(&mut *conn)
                .await?;
            if let Some((prev_hash, prev_outcome, prev_rev, prev_dispute, prev_rec)) = previous {
                if prev_hash != hash || prev_rec != record_id {
                    return Err(ApiError(ErrorCode::IdempotencyConflict));
                }
                let orig_sources: Vec<String> = sqlx::query_scalar(
                    "SELECT s.id FROM source_references f
                     JOIN original_sources s ON s.id = f.source_id
                     WHERE f.revision_id = $1 AND s.wiki_id = $2 AND s.project_id = $3
                     ORDER BY s.id COLLATE \"C\"",
                )
                .bind(&input.base_revision_id)
                .bind(&wiki)
                .bind(&input.project_id)
                .fetch_all(&mut *conn)
                .await?;
                return Ok(if prev_outcome == "revision_confirmed" {
                    RevisionOutcome {
                        status: "revision_confirmed",
                        record_id,
                        revision_id: prev_rev,
                        previous_revision_id: Some(input.base_revision_id),
                        dispute_id: None,
                        disputed_revision_id: None,
                        original_source_ids: orig_sources,
                        source_ids: input.source_ids,
                    }
                } else {
                    RevisionOutcome {
                        status: "dispute_recorded",
                        record_id,
                        revision_id: None,
                        previous_revision_id: None,
                        dispute_id: prev_dispute,
                        disputed_revision_id: Some(input.base_revision_id),
                        original_source_ids: orig_sources,
                        source_ids: input.source_ids,
                    }
                });
            }

            // Target record must exist in exact authorized (wiki, client, project) scope, be active,
            // have verified/decision epistemic kind, and reference ONLY sources in (wiki, project).
            let rec_row: Option<(String, i32)> = sqlx::query_as(
                "SELECT r.head_revision_id, r.generation
                 FROM records r
                 JOIN revisions v ON v.id = r.head_revision_id AND v.record_id = r.id
                 WHERE r.id = $1 AND r.wiki_id = $2 AND r.client_id = $3 AND r.project_id = $4
                   AND r.state = 'active'
                   AND v.epistemic_kind IN ('verified_fact', 'decision')",
            )
            .bind(&record_id)
            .bind(&wiki)
            .bind(&input.client_id)
            .bind(&input.project_id)
            .fetch_optional(&mut *conn)
            .await?;
            let Some((current_head, current_gen)) = rec_row else {
                return Err(ApiError(ErrorCode::Forbidden));
            };

            // Sources must belong to exact (wiki, project)
            verify_project_sources(conn, &wiki, &input.project_id, &input.source_ids).await?;

            // Base revision must match current head (stale base rejected without mutation or dispute)
            if current_head != input.base_revision_id {
                return Err(ApiError(ErrorCode::ConflictChanged));
            }

            let foreign_head_sources: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM source_references f
                 JOIN original_sources s ON s.id = f.source_id
                 WHERE f.revision_id = $1
                   AND (s.wiki_id <> $2 OR s.project_id IS DISTINCT FROM $3)",
            )
            .bind(&current_head)
            .bind(&wiki)
            .bind(&input.project_id)
            .fetch_one(&mut *conn)
            .await?;
            if foreign_head_sources > 0 {
                return Err(ApiError(ErrorCode::Forbidden));
            }

            let orig_sources: Vec<String> = sqlx::query_scalar(
                "SELECT s.id FROM source_references f
                 JOIN original_sources s ON s.id = f.source_id
                 WHERE f.revision_id = $1 AND s.wiki_id = $2 AND s.project_id = $3
                 ORDER BY s.id COLLATE \"C\"",
            )
            .bind(&current_head)
            .bind(&wiki)
            .bind(&input.project_id)
            .fetch_all(&mut *conn)
            .await?;
            if orig_sources.is_empty() {
                return Err(ApiError(ErrorCode::InvalidInput));
            }

            let now = db::now();
            if input.explicit_substitution {
                let new_rev_id = uuid::Uuid::new_v4().to_string();
                let epistemic_str = match input.epistemic_kind {
                    EpistemicKind::VerifiedFact => "verified_fact",
                    EpistemicKind::Decision => "decision",
                    EpistemicKind::Assumption => return Err(ApiError(ErrorCode::InvalidInput)),
                };
                sqlx::query(
                    "INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
                     VALUES($1, $2, $3, $4, $5, $6, $7)",
                )
                .bind(&new_rev_id)
                .bind(&record_id)
                .bind(&current_head)
                .bind(input.body_markdown.trim())
                .bind(&author)
                .bind(&now)
                .bind(epistemic_str)
                .execute(&mut *conn)
                .await?;
                for sid in &input.source_ids {
                    sqlx::query(
                        "INSERT INTO source_references(revision_id, source_id) VALUES($1, $2)",
                    )
                    .bind(&new_rev_id)
                    .bind(sid)
                    .execute(&mut *conn)
                    .await?;
                }
                sqlx::query(
                    "UPDATE records SET head_revision_id = $1, generation = $2 WHERE id = $3",
                )
                .bind(&new_rev_id)
                .bind(current_gen + 1)
                .bind(&record_id)
                .execute(&mut *conn)
                .await?;
                crate::semantic_index::enqueue_revision_jobs_on(conn, &record_id, &new_rev_id)
                    .await?;
                sqlx::query(
                    "UPDATE insight_decision_disputes SET state = 'resolved'
                     WHERE record_id = $1 AND disputed_revision_id = $2 AND state = 'open'",
                )
                .bind(&record_id)
                .bind(&current_head)
                .execute(&mut *conn)
                .await?;
                sqlx::query(
                    "INSERT INTO wiki_events(id, wiki_id, actor_id, action, reference_id, created_at)
                     VALUES($1, $2, $3, 'revision_saved', $4, $5)",
                )
                .bind(uuid::Uuid::new_v4().to_string())
                .bind(&wiki)
                .bind(&author)
                .bind(&new_rev_id)
                .bind(&now)
                .execute(&mut *conn)
                .await?;
                sqlx::query(
                    "INSERT INTO insight_revision_submissions
                     (author_id, submission_id, payload_hash, record_id, outcome, revision_id, dispute_id, task_id)
                     VALUES($1, $2, $3, $4, 'revision_confirmed', $5, NULL, $6)",
                )
                .bind(&author)
                .bind(&input.submission_id)
                .bind(&hash)
                .bind(&record_id)
                .bind(&new_rev_id)
                .bind(&input.task_id)
                .execute(&mut *conn)
                .await?;

                Ok(RevisionOutcome {
                    status: "revision_confirmed",
                    record_id,
                    revision_id: Some(new_rev_id),
                    previous_revision_id: Some(current_head),
                    dispute_id: None,
                    disputed_revision_id: None,
                    original_source_ids: orig_sources,
                    source_ids: input.source_ids,
                })
            } else {
                let dispute_id = uuid::Uuid::new_v4().to_string();
                let orig_json = serde_json::to_string(&orig_sources)
                    .map_err(|_| ApiError(ErrorCode::InternalError))?;
                let contra_json = serde_json::to_string(&input.source_ids)
                    .map_err(|_| ApiError(ErrorCode::InternalError))?;
                sqlx::query(
                    "INSERT INTO insight_decision_disputes
                     (id, record_id, disputed_revision_id, task_id, wiki_id, client_id, project_id,
                      author_id, submission_id, payload_hash, original_source_ids, contradicting_source_ids,
                      note, created_at, state)
                     VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, 'open')",
                )
                .bind(&dispute_id)
                .bind(&record_id)
                .bind(&current_head)
                .bind(&input.task_id)
                .bind(&wiki)
                .bind(&input.client_id)
                .bind(&input.project_id)
                .bind(&author)
                .bind(&input.submission_id)
                .bind(&hash)
                .bind(&orig_json)
                .bind(&contra_json)
                .bind(input.change_note.trim())
                .bind(&now)
                .execute(&mut *conn)
                .await?;
                sqlx::query(
                    "INSERT INTO insight_revision_submissions
                     (author_id, submission_id, payload_hash, record_id, outcome, revision_id, dispute_id, task_id)
                     VALUES($1, $2, $3, $4, 'dispute_recorded', NULL, $5, $6)",
                )
                .bind(&author)
                .bind(&input.submission_id)
                .bind(&hash)
                .bind(&record_id)
                .bind(&dispute_id)
                .bind(&input.task_id)
                .execute(&mut *conn)
                .await?;

                Ok(RevisionOutcome {
                    status: "dispute_recorded",
                    record_id,
                    revision_id: None,
                    previous_revision_id: None,
                    dispute_id: Some(dispute_id),
                    disputed_revision_id: Some(current_head),
                    original_source_ids: orig_sources,
                    source_ids: input.source_ids,
                })
            }
        })
    })
    .await?;

    Ok((StatusCode::CREATED, Json(outcome)))
}

#[derive(Serialize)]
struct PendingQuestionSaved {
    question_id: String,
    task_id: String,
    question_text: String,
    origin_ref: String,
}

async fn save_pending_question(
    State(pool): State<PgPool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    body: Result<Json<PendingQuestionInput>, JsonRejection>,
) -> Result<(StatusCode, Json<PendingQuestionSaved>), ApiError> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Json(mut input) = body.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    input.submission_id = parse_submission_uuid(&input.submission_id)?;
    let question_text = input.question_text.trim().to_owned();
    let origin_ref = input.origin_ref.trim().to_owned();
    if !(1..=1000).contains(&question_text.chars().count())
        || !(1..=256).contains(&origin_ref.chars().count())
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    input.question_text = question_text;
    input.origin_ref = origin_ref;
    let hash = payload_fingerprint(&input)?;

    let saved = db::write(&pool, move |conn| {
        let (agent, input, hash) = (agent.clone(), input.clone(), hash.clone());
        Box::pin(async move {
            let (wiki, author) = authority(
                conn,
                &agent,
                &input.client_id,
                &input.project_id,
                Some(&input.task_id),
            )
            .await?;

            let previous: Option<(String, String, String, String, String)> = sqlx::query_as(
                "SELECT id, task_id, payload_hash, question_text, origin_ref
                 FROM insight_pending_questions
                 WHERE author_id = $1 AND submission_id = $2",
            )
            .bind(&author)
            .bind(&input.submission_id)
            .fetch_optional(&mut *conn)
            .await?;
            if let Some((prev_id, prev_task, prev_hash, prev_q, prev_orig)) = previous {
                if prev_hash != hash || prev_task != input.task_id {
                    return Err(ApiError(ErrorCode::IdempotencyConflict));
                }
                return Ok(PendingQuestionSaved {
                    question_id: prev_id,
                    task_id: prev_task,
                    question_text: prev_q,
                    origin_ref: prev_orig,
                });
            }

            let question_id = uuid::Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO insight_pending_questions
                 (id, task_id, wiki_id, client_id, project_id, author_id, submission_id,
                  payload_hash, question_text, origin_ref, created_at, state)
                 VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'pending')",
            )
            .bind(&question_id)
            .bind(&input.task_id)
            .bind(&wiki)
            .bind(&input.client_id)
            .bind(&input.project_id)
            .bind(&author)
            .bind(&input.submission_id)
            .bind(&hash)
            .bind(&input.question_text)
            .bind(&input.origin_ref)
            .bind(db::now())
            .execute(&mut *conn)
            .await?;

            Ok(PendingQuestionSaved {
                question_id,
                task_id: input.task_id,
                question_text: input.question_text,
                origin_ref: input.origin_ref,
            })
        })
    })
    .await?;

    Ok((StatusCode::CREATED, Json(saved)))
}

#[derive(Serialize)]
pub struct InsightTaskUsage {
    pub task_id: String,
    pub wiki_id: String,
    pub client_id: String,
    pub project_id: String,
    pub observed_models: Vec<String>,
    pub total_tokens: Option<i64>,
}

async fn record_task_usage(
    State(pool): State<PgPool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    RoutePath(task_id): RoutePath<String>,
    body: Result<Json<TaskUsageInput>, JsonRejection>,
) -> Result<Json<InsightTaskUsage>, ApiError> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Json(input) = body.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    if input.total_tokens.is_some_and(|n| n < 0) || input.observed_models.len() > 32 {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let mut cleaned_models = Vec::with_capacity(input.observed_models.len());
    let mut seen = HashSet::new();
    for raw in &input.observed_models {
        let trimmed = raw.trim();
        if !(1..=128).contains(&trimmed.chars().count()) || trimmed.chars().any(char::is_control) {
            return Err(ApiError(ErrorCode::InvalidInput));
        }
        if seen.insert(trimmed.to_owned()) {
            cleaned_models.push(trimmed.to_owned());
        }
    }
    let models_json = if cleaned_models.is_empty() {
        None
    } else {
        Some(
            serde_json::to_string(&cleaned_models)
                .map_err(|_| ApiError(ErrorCode::InternalError))?,
        )
    };
    let total_tokens = input.total_tokens;
    let total_tokens_i32 = total_tokens
        .map(i32::try_from)
        .transpose()
        .map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let usage = db::write(&pool, move |conn| {
        let (agent, task_id, client_id, project_id, models_json, cleaned_models) = (
            agent.clone(),
            task_id.clone(),
            input.client_id.clone(),
            input.project_id.clone(),
            models_json.clone(),
            cleaned_models.clone(),
        );
        Box::pin(async move {
            let (wiki_id, _) =
                authority(conn, &agent, &client_id, &project_id, Some(&task_id)).await?;
            let updated = sqlx::query(
                "UPDATE insight_tasks
                 SET observed_models = $1, total_tokens = $2
                 WHERE id = $3 AND wiki_id = $4 AND client_id = $5 AND project_id = $6",
            )
            .bind(&models_json)
            .bind(total_tokens_i32)
            .bind(&task_id)
            .bind(&wiki_id)
            .bind(&client_id)
            .bind(&project_id)
            .execute(&mut *conn)
            .await?;
            if updated.rows_affected() != 1 {
                return Err(ApiError(ErrorCode::Forbidden));
            }
            Ok(InsightTaskUsage {
                task_id,
                wiki_id,
                client_id,
                project_id,
                observed_models: cleaned_models,
                total_tokens,
            })
        })
    })
    .await?;

    Ok(Json(usage))
}

pub async fn human_task_usage(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    task_id: &str,
) -> Result<InsightTaskUsage, ApiError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    access::assignment_on(&mut tx, &user.id, wiki_id).await?;
    let row: Option<(String, String, Option<String>, Option<i32>)> = sqlx::query_as(
        "SELECT client_id, project_id, observed_models, total_tokens
         FROM insight_tasks
         WHERE id = $1 AND wiki_id = $2",
    )
    .bind(task_id)
    .bind(wiki_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((client_id, project_id, observed_models_raw, total_tokens)) = row else {
        return Err(ApiError(ErrorCode::NotFound));
    };
    require_human_insight_scope_on(&mut tx, &user.id, wiki_id, &client_id, &project_id).await?;
    tx.commit().await?;

    let observed_models: Vec<String> = match observed_models_raw {
        Some(raw) if !raw.trim().is_empty() => serde_json::from_str(&raw)
            .map_err(|_| ApiError(ErrorCode::InternalError))?,
        _ => Vec::new(),
    };
    Ok(InsightTaskUsage {
        task_id: task_id.to_owned(),
        wiki_id: wiki_id.to_owned(),
        client_id,
        project_id,
        observed_models,
        total_tokens: total_tokens.map(i64::from),
    })
}
