use axum::{
    Extension, Json, Router,
    extract::{
        Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{StatusCode, header},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

use crate::{
    db,
    models::{ApiError, EpistemicKind, ErrorCode, RecordInput, RecordKind},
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

pub(crate) fn router(pool: SqlitePool) -> Router {
    Router::new()
        .route("/records", post(save))
        .route("/context", get(context))
        .with_state(pool)
}

async fn authority(
    conn: &mut SqliteConnection,
    agent: &VerifiedInsightAgent,
    client_id: &str,
    project_id: &str,
    write_task: Option<&str>,
) -> Result<(String, String), ApiError> {
    sqlx::query_as(
        "SELECT w.id, p.author_id FROM insight_principals p
         JOIN agents a ON a.id=p.agent_id AND a.active=1
         JOIN users u ON u.id=p.author_id AND u.active=0 AND u.insight_technical_author=1
         JOIN wikis w ON w.agent_id=a.id
         JOIN insight_grants g ON g.agent_id=a.id
         JOIN projects pr ON pr.id=g.project_id AND pr.client_id=g.client_id
         WHERE a.id=? AND g.client_id=? AND g.project_id=?
           AND CASE WHEN ? IS NULL THEN g.can_read=1 ELSE g.can_write=1 AND EXISTS (
               SELECT 1 FROM insight_tasks t WHERE t.agent_id=a.id AND t.wiki_id=w.id
                AND t.client_id=g.client_id AND t.project_id=g.project_id AND t.id=?
           ) END",
    )
    .bind(&agent.0)
    .bind(client_id)
    .bind(project_id)
    .bind(write_task)
    .bind(write_task)
    .fetch_optional(conn)
    .await?
    .ok_or(ApiError(ErrorCode::Forbidden))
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
struct Context {
    antecedentes: Vec<ContextRecord>,
    preguntas_pendientes: [(); 0],
}

async fn context(
    State(pool): State<SqlitePool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    query: Result<Query<ContextScope>, QueryRejection>,
) -> Result<([(header::HeaderName, &'static str); 1], Json<Context>), ApiError> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Query(scope) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let mut tx = pool.begin().await?;
    let (wiki, _) = authority(&mut tx, &agent, &scope.client_id, &scope.project_id, None).await?;
    let rows: Vec<(String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT r.id, v.id, r.title, v.body_markdown, v.epistemic_kind,
                json_group_array(s.id ORDER BY s.id)
         FROM records r
         JOIN revisions v ON v.id=r.head_revision_id AND v.record_id=r.id
         JOIN source_references f ON f.revision_id=v.id
         JOIN original_sources s ON s.id=f.source_id
         WHERE r.wiki_id=? AND r.client_id=? AND r.project_id=? AND r.state='active'
           AND v.epistemic_kind IN ('verified_fact','decision')
         GROUP BY r.id, v.id
         HAVING count(*)=sum(CASE WHEN s.wiki_id=r.wiki_id AND s.project_id=r.project_id
                                 THEN 1 ELSE 0 END)
         ORDER BY r.id",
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
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(Context {
            antecedentes,
            preguntas_pendientes: [],
        }),
    ))
}

#[derive(Serialize)]
struct Saved {
    record_id: String,
    revision_id: String,
}

async fn save(
    State(pool): State<SqlitePool>,
    agent: Option<Extension<VerifiedInsightAgent>>,
    body: Result<Json<SaveInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Saved>), ApiError> {
    let Extension(agent) = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let Json(input) = body.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    const MAX_SOURCE_REFERENCES: usize = 32;
    let sources = &input.source_ids;
    if sources.is_empty()
        || sources.len() > MAX_SOURCE_REFERENCES
        || sources
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != sources.len()
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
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
                "INSERT INTO insight_record_tasks (record_id,task_id,revision_id) VALUES (?,?,?)
                 ON CONFLICT(record_id) DO NOTHING",
            )
            .bind(&record_id)
            .bind(&input.task_id)
            .bind(&detail.revision.id)
            .execute(&mut *conn)
            .await?;
            let (task, revision_id): (String, String) = sqlx::query_as(
                "SELECT task_id, revision_id FROM insight_record_tasks WHERE record_id=?",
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
