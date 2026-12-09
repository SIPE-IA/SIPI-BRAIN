use crate::{
    access, db,
    insight_memory::{
        VerifiedInsightAgent, authority, parse_submission_uuid, payload_fingerprint,
        validate_source_list, verify_project_sources,
    },
    models::{ApiError, CompanyAction, EpistemicKind, ErrorCode, Items, SubjectKind, User},
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const DEFAULT_ENTITY_LIMIT: i64 = 50;
pub const MAX_ENTITY_LIMIT: i64 = 100;
pub const DEFAULT_IMPACT_HOPS: i64 = 2;
pub const MAX_IMPACT_HOPS: i64 = 3;
pub const DEFAULT_IMPACT_LIMIT: i64 = 20;
pub const MAX_IMPACT_LIMIT: i64 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityType {
    Client,
    Service,
    SapIntegration,
    Repository,
    Team,
}

impl EntityType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Client => "client",
            Self::Service => "service",
            Self::SapIntegration => "sap_integration",
            Self::Repository => "repository",
            Self::Team => "team",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ApiError> {
        match raw {
            "client" => Ok(Self::Client),
            "service" => Ok(Self::Service),
            "sap_integration" => Ok(Self::SapIntegration),
            "repository" => Ok(Self::Repository),
            "team" => Ok(Self::Team),
            _ => Err(ApiError(ErrorCode::InvalidInput)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationType {
    DependsOn,
    IntegratesWith,
    OwnedBy,
    HostedIn,
    BelongsTo,
    Exposes,
}

impl RelationType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DependsOn => "depends_on",
            Self::IntegratesWith => "integrates_with",
            Self::OwnedBy => "owned_by",
            Self::HostedIn => "hosted_in",
            Self::BelongsTo => "belongs_to",
            Self::Exposes => "exposes",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ApiError> {
        match raw {
            "depends_on" => Ok(Self::DependsOn),
            "integrates_with" => Ok(Self::IntegratesWith),
            "owned_by" => Ok(Self::OwnedBy),
            "hosted_in" => Ok(Self::HostedIn),
            "belongs_to" => Ok(Self::BelongsTo),
            "exposes" => Ok(Self::Exposes),
            _ => Err(ApiError(ErrorCode::InvalidInput)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    Documents,
    Impacts,
    Governs,
    Incident,
}

impl LinkKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Documents => "documents",
            Self::Impacts => "impacts",
            Self::Governs => "governs",
            Self::Incident => "incident",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ApiError> {
        match raw {
            "documents" => Ok(Self::Documents),
            "impacts" => Ok(Self::Impacts),
            "governs" => Ok(Self::Governs),
            "incident" => Ok(Self::Incident),
            _ => Err(ApiError(ErrorCode::InvalidInput)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImpactDirection {
    Upstream,
    Downstream,
    Both,
}

impl ImpactDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Upstream => "upstream",
            Self::Downstream => "downstream",
            Self::Both => "both",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ApiError> {
        match raw {
            "upstream" => Ok(Self::Upstream),
            "downstream" => Ok(Self::Downstream),
            "both" => Ok(Self::Both),
            _ => Err(ApiError(ErrorCode::InvalidInput)),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListEntitiesQuery {
    pub entity_type: Option<String>,
    pub q: Option<String>,
    pub client_id: Option<String>,
    pub project_id: Option<String>,
    pub include_retired: Option<bool>,
    pub limit: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreateEntityInput {
    pub submission_id: String,
    pub entity_type: EntityType,
    pub canonical_key: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub client_id: Option<String>,
    pub project_id: Option<String>,
    pub company_id: Option<String>,
    pub epistemic_kind: EpistemicKind,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateEntityInput {
    pub submission_id: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub epistemic_kind: Option<EpistemicKind>,
    #[serde(default)]
    pub add_source_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RetireEntityInput {
    pub submission_id: String,
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreateEdgeInput {
    pub submission_id: String,
    pub source_entity_id: String,
    pub target_entity_id: String,
    pub relation_type: RelationType,
    pub rationale: String,
    pub epistemic_kind: EpistemicKind,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TransitionEdgeInput {
    pub submission_id: String,
    pub explicit_substitution: bool,
    pub new_target_entity_id: Option<String>,
    pub rationale: String,
    pub epistemic_kind: EpistemicKind,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreateLinkInput {
    pub submission_id: String,
    pub entity_id: String,
    pub record_id: String,
    pub link_kind: LinkKind,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImpactQuery {
    pub direction: Option<String>,
    pub max_hops: Option<String>,
    pub limit: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentCreateEntityInput {
    pub client_id: String,
    pub project_id: String,
    pub task_id: String,
    pub submission_id: String,
    pub entity_type: EntityType,
    pub canonical_key: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub epistemic_kind: EpistemicKind,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentCreateEdgeInput {
    pub client_id: String,
    pub project_id: String,
    pub task_id: String,
    pub submission_id: String,
    pub source_entity_id: String,
    pub target_entity_id: String,
    pub relation_type: RelationType,
    pub rationale: String,
    pub epistemic_kind: EpistemicKind,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentCreateLinkInput {
    pub client_id: String,
    pub project_id: String,
    pub task_id: String,
    pub submission_id: String,
    pub entity_id: String,
    pub record_id: String,
    pub link_kind: LinkKind,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentImpactQuery {
    pub client_id: String,
    pub project_id: String,
    pub direction: Option<String>,
    pub max_hops: Option<String>,
    pub limit: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct TechEntitySummary {
    pub id: String,
    pub wiki_id: String,
    pub entity_type: EntityType,
    pub canonical_key: String,
    pub name: String,
    pub description: String,
    pub client_id: Option<String>,
    pub project_id: Option<String>,
    pub company_id: Option<String>,
    pub epistemic_kind: EpistemicKind,
    pub state: String,
    pub source_ids: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct DependencyEdgeView {
    pub id: String,
    pub wiki_id: String,
    pub source_entity_id: String,
    pub target_entity_id: String,
    pub relation_type: RelationType,
    pub rationale: String,
    pub epistemic_kind: EpistemicKind,
    pub state: String,
    pub superseded_by_edge_id: Option<String>,
    pub source_ids: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct DependencyDisputeView {
    pub dispute_id: String,
    pub edge_id: String,
    pub proposed_target_entity_id: Option<String>,
    pub note: String,
    pub original_source_ids: Vec<String>,
    pub contradicting_source_ids: Vec<String>,
    pub state: String,
    pub created_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct EntityKnowledgeLinkView {
    pub wiki_id: String,
    pub entity_id: String,
    pub record_id: String,
    pub link_kind: LinkKind,
    pub title: String,
    pub revision_id: String,
    pub source_ids: Vec<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct TechEntityDetail {
    pub entity: TechEntitySummary,
    pub outgoing_edges: Vec<DependencyEdgeView>,
    pub incoming_edges: Vec<DependencyEdgeView>,
    pub disputes: Vec<DependencyDisputeView>,
    pub linked_records: Vec<EntityKnowledgeLinkView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct EdgeTransitionOutcome {
    pub status: String,
    pub previous_edge_id: String,
    pub new_edge: Option<DependencyEdgeView>,
    pub dispute: Option<DependencyDisputeView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ImpactEntity {
    pub entity_id: String,
    pub entity_type: EntityType,
    pub canonical_key: String,
    pub name: String,
    pub hop_distance: i32,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ImpactEdge {
    pub edge_id: String,
    pub source_entity_id: String,
    pub target_entity_id: String,
    pub relation_type: RelationType,
    pub hop_distance: i32,
    pub state: String,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ImpactLinkedRecord {
    pub record_id: String,
    pub revision_id: String,
    pub title: String,
    pub entity_id: String,
    pub link_kind: LinkKind,
    pub hop_distance: i32,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ImpactAnalysisResponse {
    pub root_entity_id: String,
    pub direction: ImpactDirection,
    pub max_hops: i32,
    pub entities: Vec<ImpactEntity>,
    pub edges: Vec<ImpactEdge>,
    pub disputes: Vec<DependencyDisputeView>,
    pub linked_records: Vec<ImpactLinkedRecord>,
}

#[derive(Clone, Debug)]
pub(crate) enum GraphScope<'a> {
    Web {
        wiki_id: &'a str,
        user_id: &'a str,
        now_unix: i64,
    },
    Agent {
        wiki_id: &'a str,
        client_id: &'a str,
        project_id: &'a str,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct GraphExpansion {
    pub entities: Vec<ImpactEntity>,
    pub edges: Vec<ImpactEdge>,
    pub disputes: Vec<DependencyDisputeView>,
    pub linked_records: Vec<ImpactLinkedRecord>,
}

fn epistemic_as_str(kind: &EpistemicKind) -> &'static str {
    match kind {
        EpistemicKind::VerifiedFact => "verified_fact",
        EpistemicKind::Decision => "decision",
        EpistemicKind::Assumption => "assumption",
    }
}

fn parse_epistemic(raw: &str) -> Result<EpistemicKind, ApiError> {
    match raw {
        "verified_fact" => Ok(EpistemicKind::VerifiedFact),
        "decision" => Ok(EpistemicKind::Decision),
        "assumption" => Ok(EpistemicKind::Assumption),
        _ => Err(ApiError(ErrorCode::InternalError)),
    }
}

fn validate_canonical_key(raw: &str) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed != raw
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:/-".contains(&b))
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    Ok(trimmed.to_owned())
}

fn validate_non_empty_text(raw: &str, max_chars: usize) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') || trimmed.chars().count() > max_chars {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    Ok(trimmed.to_owned())
}

fn validate_optional_text(raw: &str, max_chars: usize) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.contains('\0') || trimmed.chars().count() > max_chars {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    Ok(trimmed.to_owned())
}

fn normalize_opt_id(raw: Option<String>) -> Result<Option<String>, ApiError> {
    match raw {
        None => Ok(None),
        Some(v) => {
            let trimmed = v.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            if trimmed.len() > 128 || trimmed.contains('\0') {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            Ok(Some(trimmed.to_owned()))
        }
    }
}

fn parse_query_int(
    raw: Option<&str>,
    default: i64,
    min: i64,
    max: i64,
) -> Result<i64, ApiError> {
    match raw {
        None => Ok(default),
        Some(val) => {
            let trimmed = val.trim();
            if trimmed.is_empty() {
                return Ok(default);
            }
            let parsed = trimmed
                .parse::<i64>()
                .map_err(|_| ApiError(ErrorCode::InvalidInput))?;
            if !(min..=max).contains(&parsed) {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            Ok(parsed)
        }
    }
}

fn map_write_sql_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err {
        match db_err.code().as_deref() {
            Some("23505") => return ApiError(ErrorCode::ConflictChanged),
            Some("23503" | "23514") => return ApiError(ErrorCode::InvalidInput),
            _ => {}
        }
    }
    ApiError::from(err)
}

fn parse_json_string_vec(raw: &str) -> Result<Vec<String>, ApiError> {
    serde_json::from_str::<Vec<String>>(raw).map_err(|_| ApiError(ErrorCode::InternalError))
}

async fn check_submission(
    conn: &mut PgConnection,
    author_id: &str,
    operation: &str,
    submission_id: &str,
    payload_hash: &str,
) -> Result<Option<String>, ApiError> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT payload_hash, target_id
         FROM tech_graph_submissions
         WHERE author_id = $1 AND operation = $2 AND submission_id = $3",
    )
    .bind(author_id)
    .bind(operation)
    .bind(submission_id)
    .fetch_optional(conn)
    .await?;
    if let Some((stored_hash, target_id)) = row {
        if stored_hash != payload_hash {
            return Err(ApiError(ErrorCode::IdempotencyConflict));
        }
        return Ok(Some(target_id));
    }
    Ok(None)
}

async fn record_submission(
    conn: &mut PgConnection,
    author_id: &str,
    operation: &str,
    submission_id: &str,
    payload_hash: &str,
    target_id: &str,
    now: &str,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO tech_graph_submissions
         (author_id, operation, submission_id, payload_hash, target_id, created_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(author_id)
    .bind(operation)
    .bind(submission_id)
    .bind(payload_hash)
    .bind(target_id)
    .bind(now)
    .execute(conn)
    .await
    .map_err(map_write_sql_err)?;
    Ok(())
}

async fn record_graph_event(
    conn: &mut PgConnection,
    wiki_id: &str,
    actor_id: &str,
    action: &str,
    reference_id: &str,
    now: &str,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO wiki_events (id, wiki_id, actor_id, action, reference_id, created_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(wiki_id)
    .bind(actor_id)
    .bind(action)
    .bind(reference_id)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(())
}

/// Enforces FR-002 endpoint scope compatibility within the same wiki:
/// - Shared (`company_id = None`) <-> company (`company_id = Some(X)`) is permitted.
/// - Company A <-> Company B (two different non-null companies) is strictly rejected.
/// - Client A <-> Client B (two different non-null clients) is strictly rejected.
fn ensure_edge_endpoints_compatible(
    src: &TechEntitySummary,
    dst: &TechEntitySummary,
) -> Result<(), ApiError> {
    if let (Some(a), Some(b)) = (src.company_id.as_deref(), dst.company_id.as_deref()) {
        if a != b {
            return Err(ApiError(ErrorCode::InvalidInput));
        }
    }
    if let (Some(a), Some(b)) = (src.client_id.as_deref(), dst.client_id.as_deref()) {
        if a != b {
            return Err(ApiError(ErrorCode::InvalidInput));
        }
    }
    Ok(())
}

async fn verify_wiki_sources(
    conn: &mut PgConnection,
    wiki_id: &str,
    source_ids: &[String],
) -> Result<(), ApiError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM original_sources
         WHERE wiki_id = $1 AND id = ANY($2)",
    )
    .bind(wiki_id)
    .bind(source_ids)
    .fetch_one(conn)
    .await?;
    if count != source_ids.len() as i64 {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    Ok(())
}

async fn require_user_company_access(
    conn: &mut PgConnection,
    user_id: &str,
    wiki_id: &str,
    company_id: Option<&str>,
    project_id: Option<&str>,
    action: CompanyAction,
    not_found_on_deny: bool,
) -> Result<(), ApiError> {
    let Some(cid) = company_id else {
        return Ok(());
    };
    let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();
    match access::require_company_permission(
        conn,
        SubjectKind::User,
        user_id,
        wiki_id,
        cid,
        project_id,
        action,
        None,
        now_unix,
    )
    .await
    {
        Ok(()) => Ok(()),
        Err(ApiError(ErrorCode::Forbidden)) if not_found_on_deny => {
            Err(ApiError(ErrorCode::NotFound))
        }
        Err(err) => Err(err),
    }
}

async fn fetch_entity_summary_on(
    conn: &mut PgConnection,
    wiki_id: &str,
    entity_id: &str,
) -> Result<Option<TechEntitySummary>, ApiError> {
    #[allow(clippy::type_complexity)]
    let row: Option<(
        String,
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        String,
        String,
        String,
        String,
    )> = sqlx::query_as(
        "SELECT e.id, e.wiki_id, e.entity_type, e.canonical_key, e.name, e.description,
                e.client_id, e.project_id, e.company_id, e.epistemic_kind, e.state,
                e.created_at, e.updated_at,
                COALESCE(
                    (SELECT json_agg(es.source_id ORDER BY es.source_id COLLATE \"C\")::text
                     FROM tech_entity_sources es
                     WHERE es.entity_id = e.id),
                    '[]'
                )
         FROM tech_entities e
         WHERE e.wiki_id = $1 AND e.id = $2",
    )
    .bind(wiki_id)
    .bind(entity_id)
    .fetch_optional(conn)
    .await?;

    let Some((
        id,
        wiki_id,
        entity_type,
        canonical_key,
        name,
        description,
        client_id,
        project_id,
        company_id,
        epistemic_kind,
        state,
        created_at,
        updated_at,
        sources_json,
    )) = row
    else {
        return Ok(None);
    };

    Ok(Some(TechEntitySummary {
        id,
        wiki_id,
        entity_type: EntityType::parse(&entity_type)?,
        canonical_key,
        name,
        description,
        client_id,
        project_id,
        company_id,
        epistemic_kind: parse_epistemic(&epistemic_kind)?,
        state,
        source_ids: parse_json_string_vec(&sources_json)?,
        created_at,
        updated_at,
    }))
}

async fn fetch_edge_view_on(
    conn: &mut PgConnection,
    wiki_id: &str,
    edge_id: &str,
) -> Result<Option<DependencyEdgeView>, ApiError> {
    #[allow(clippy::type_complexity)]
    let row: Option<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        String,
        String,
        String,
    )> = sqlx::query_as(
        "SELECT e.id, e.wiki_id, e.source_entity_id, e.target_entity_id, e.relation_type,
                e.rationale, e.epistemic_kind, e.state, e.superseded_by_edge_id,
                e.created_at, e.updated_at,
                COALESCE(
                    (SELECT json_agg(es.source_id ORDER BY es.source_id COLLATE \"C\")::text
                     FROM tech_dependency_edge_sources es
                     WHERE es.edge_id = e.id),
                    '[]'
                )
         FROM tech_dependency_edges e
         WHERE e.wiki_id = $1 AND e.id = $2",
    )
    .bind(wiki_id)
    .bind(edge_id)
    .fetch_optional(conn)
    .await?;

    let Some((
        id,
        wiki_id,
        source_entity_id,
        target_entity_id,
        relation_type,
        rationale,
        epistemic_kind,
        state,
        superseded_by_edge_id,
        created_at,
        updated_at,
        sources_json,
    )) = row
    else {
        return Ok(None);
    };

    Ok(Some(DependencyEdgeView {
        id,
        wiki_id,
        source_entity_id,
        target_entity_id,
        relation_type: RelationType::parse(&relation_type)?,
        rationale,
        epistemic_kind: parse_epistemic(&epistemic_kind)?,
        state,
        superseded_by_edge_id,
        source_ids: parse_json_string_vec(&sources_json)?,
        created_at,
        updated_at,
    }))
}

async fn fetch_dispute_view_on(
    conn: &mut PgConnection,
    wiki_id: &str,
    dispute_id: &str,
) -> Result<Option<DependencyDisputeView>, ApiError> {
    let row: Option<(
        String,
        String,
        Option<String>,
        String,
        String,
        String,
        String,
        String,
    )> = sqlx::query_as(
        "SELECT id, edge_id, proposed_target_entity_id, note,
                original_source_ids, contradicting_source_ids, state, created_at
         FROM tech_dependency_disputes
         WHERE wiki_id = $1 AND id = $2",
    )
    .bind(wiki_id)
    .bind(dispute_id)
    .fetch_optional(conn)
    .await?;

    let Some((
        dispute_id,
        edge_id,
        proposed_target_entity_id,
        note,
        original_json,
        contradicting_json,
        state,
        created_at,
    )) = row
    else {
        return Ok(None);
    };

    Ok(Some(DependencyDisputeView {
        dispute_id,
        edge_id,
        proposed_target_entity_id,
        note,
        original_source_ids: parse_json_string_vec(&original_json)?,
        contradicting_source_ids: parse_json_string_vec(&contradicting_json)?,
        state,
        created_at,
    }))
}

async fn fetch_web_entity_detail_on(
    conn: &mut PgConnection,
    user_id: &str,
    wiki_id: &str,
    entity_id: &str,
    now_unix: i64,
) -> Result<TechEntityDetail, ApiError> {
    let entity = fetch_entity_summary_on(conn, wiki_id, entity_id)
        .await?
        .ok_or(ApiError(ErrorCode::NotFound))?;
    require_user_company_access(
        conn,
        user_id,
        wiki_id,
        entity.company_id.as_deref(),
        entity.project_id.as_deref(),
        CompanyAction::Read,
        true,
    )
    .await?;

    #[allow(clippy::type_complexity)]
    let edge_rows: Vec<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        String,
        String,
        String,
    )> = sqlx::query_as(
        "SELECT e.id, e.wiki_id, e.source_entity_id, e.target_entity_id, e.relation_type,
                e.rationale, e.epistemic_kind, e.state, e.superseded_by_edge_id,
                e.created_at, e.updated_at,
                COALESCE(
                    (SELECT json_agg(es.source_id ORDER BY es.source_id COLLATE \"C\")::text
                     FROM tech_dependency_edge_sources es
                     WHERE es.edge_id = e.id),
                    '[]'
                )
         FROM tech_dependency_edges e
         JOIN tech_entities src ON src.wiki_id = e.wiki_id AND src.id = e.source_entity_id
         JOIN tech_entities dst ON dst.wiki_id = e.wiki_id AND dst.id = e.target_entity_id
         WHERE e.wiki_id = $1
           AND e.state = 'active'
           AND (e.source_entity_id = $2 OR e.target_entity_id = $2)
           AND (
               src.company_id IS NULL OR EXISTS (
                   SELECT 1 FROM company_permissions p
                   WHERE p.subject_kind = 'user' AND p.subject_id = $3
                     AND p.wiki_id = src.wiki_id AND p.company_id = src.company_id
                     AND p.action = 'read' AND p.revoked_at IS NULL
                     AND (p.expires_at IS NULL OR p.expires_at > $4)
                     AND (p.project_id IS NULL OR p.project_id = src.project_id)
               )
           )
           AND (
               dst.company_id IS NULL OR EXISTS (
                   SELECT 1 FROM company_permissions p
                   WHERE p.subject_kind = 'user' AND p.subject_id = $3
                     AND p.wiki_id = dst.wiki_id AND p.company_id = dst.company_id
                     AND p.action = 'read' AND p.revoked_at IS NULL
                     AND (p.expires_at IS NULL OR p.expires_at > $4)
                     AND (p.project_id IS NULL OR p.project_id = dst.project_id)
               )
           )
         ORDER BY e.id COLLATE \"C\" ASC",
    )
    .bind(wiki_id)
    .bind(entity_id)
    .bind(user_id)
    .bind(now_unix)
    .fetch_all(&mut *conn)
    .await?;

    let mut outgoing_edges = Vec::new();
    let mut incoming_edges = Vec::new();
    let mut visible_edge_ids = Vec::new();
    for (
        id,
        ewiki,
        src_id,
        dst_id,
        rel,
        rationale,
        ekind,
        state,
        superseded_by,
        created_at,
        updated_at,
        sources_json,
    ) in edge_rows
    {
        visible_edge_ids.push(id.clone());
        let view = DependencyEdgeView {
            id,
            wiki_id: ewiki,
            source_entity_id: src_id.clone(),
            target_entity_id: dst_id.clone(),
            relation_type: RelationType::parse(&rel)?,
            rationale,
            epistemic_kind: parse_epistemic(&ekind)?,
            state,
            superseded_by_edge_id: superseded_by,
            source_ids: parse_json_string_vec(&sources_json)?,
            created_at,
            updated_at,
        };
        if src_id == entity_id {
            outgoing_edges.push(view);
        } else {
            incoming_edges.push(view);
        }
    }

    let disputes = if visible_edge_ids.is_empty() {
        Vec::new()
    } else {
        fetch_open_disputes_for_edges_on(conn, wiki_id, &visible_edge_ids).await?
    };

    let linked_rows: Vec<(String, String, String, String, String, String, String, String)> =
        sqlx::query_as(
            "SELECT l.wiki_id, l.entity_id, l.record_id, l.link_kind,
                    r.title, r.head_revision_id, l.created_at,
                    COALESCE(
                        (SELECT json_agg(s.id ORDER BY s.id COLLATE \"C\")::text
                         FROM source_references f
                         JOIN original_sources s ON s.id = f.source_id
                         WHERE f.revision_id = r.head_revision_id
                           AND s.wiki_id = r.wiki_id),
                        '[]'
                    )
             FROM tech_entity_knowledge_links l
             JOIN records r ON r.id = l.record_id AND r.wiki_id = l.wiki_id
             WHERE l.wiki_id = $1
               AND l.entity_id = $2
               AND r.state = 'active'
               AND (
                   r.company_id IS NULL OR EXISTS (
                       SELECT 1 FROM company_permissions p
                       WHERE p.subject_kind = 'user' AND p.subject_id = $3
                         AND p.wiki_id = r.wiki_id AND p.company_id = r.company_id
                         AND p.action = 'read' AND p.revoked_at IS NULL
                         AND (p.expires_at IS NULL OR p.expires_at > $4)
                         AND (p.project_id IS NULL OR p.project_id = r.project_id)
                   )
               )
             ORDER BY l.record_id COLLATE \"C\" ASC, l.link_kind COLLATE \"C\" ASC",
        )
        .bind(wiki_id)
        .bind(entity_id)
        .bind(user_id)
        .bind(now_unix)
        .fetch_all(&mut *conn)
        .await?;

    let mut linked_records = Vec::with_capacity(linked_rows.len());
    for (lwiki, lentity, record_id, link_kind, title, revision_id, created_at, sources_json) in
        linked_rows
    {
        linked_records.push(EntityKnowledgeLinkView {
            wiki_id: lwiki,
            entity_id: lentity,
            record_id,
            link_kind: LinkKind::parse(&link_kind)?,
            title,
            revision_id,
            source_ids: parse_json_string_vec(&sources_json)?,
            created_at,
        });
    }

    Ok(TechEntityDetail {
        entity,
        outgoing_edges,
        incoming_edges,
        disputes,
        linked_records,
    })
}

async fn fetch_open_disputes_for_edges_on(
    conn: &mut PgConnection,
    wiki_id: &str,
    edge_ids: &[String],
) -> Result<Vec<DependencyDisputeView>, ApiError> {
    if edge_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<(
        String,
        String,
        Option<String>,
        String,
        String,
        String,
        String,
        String,
    )> = sqlx::query_as(
        "SELECT id, edge_id, proposed_target_entity_id, note,
                original_source_ids, contradicting_source_ids, state, created_at
         FROM tech_dependency_disputes
         WHERE wiki_id = $1
           AND state = 'open'
           AND edge_id = ANY($2)
         ORDER BY edge_id COLLATE \"C\" ASC, id COLLATE \"C\" ASC",
    )
    .bind(wiki_id)
    .bind(edge_ids)
    .fetch_all(conn)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for (
        dispute_id,
        edge_id,
        proposed_target_entity_id,
        note,
        orig_json,
        contra_json,
        state,
        created_at,
    ) in rows
    {
        out.push(DependencyDisputeView {
            dispute_id,
            edge_id,
            proposed_target_entity_id,
            note,
            original_source_ids: parse_json_string_vec(&orig_json)?,
            contradicting_source_ids: parse_json_string_vec(&contra_json)?,
            state,
            created_at,
        });
    }
    Ok(out)
}

pub async fn web_list_entities(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    query: ListEntitiesQuery,
) -> Result<Items<TechEntitySummary>, ApiError> {
    let entity_type_filter = match query.entity_type.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(EntityType::parse(raw.trim())?.as_str()),
        _ => None,
    };
    let q_filter = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(ToOwned::to_owned);
    let client_filter = normalize_opt_id(query.client_id)?;
    let project_filter = normalize_opt_id(query.project_id)?;
    let include_retired = query.include_retired.unwrap_or(false);
    let limit = parse_query_int(
        query.limit.as_deref(),
        DEFAULT_ENTITY_LIMIT,
        1,
        MAX_ENTITY_LIMIT,
    )?;

    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    access::wiki_access_on(&mut tx, &user.id, wiki_id, false).await?;
    let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();

    #[allow(clippy::type_complexity)]
    let rows: Vec<(
        String,
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        String,
        String,
        String,
        String,
    )> = sqlx::query_as(
        "SELECT e.id, e.wiki_id, e.entity_type, e.canonical_key, e.name, e.description,
                e.client_id, e.project_id, e.company_id, e.epistemic_kind, e.state,
                e.created_at, e.updated_at,
                COALESCE(
                    (SELECT json_agg(es.source_id ORDER BY es.source_id COLLATE \"C\")::text
                     FROM tech_entity_sources es
                     WHERE es.entity_id = e.id),
                    '[]'
                )
         FROM tech_entities e
         WHERE e.wiki_id = $1
           AND ($2::boolean OR e.state = 'active')
           AND ($3::text IS NULL OR e.entity_type = $3)
           AND ($4::text IS NULL OR e.client_id = $4)
           AND ($5::text IS NULL OR e.project_id = $5)
           AND (
               $6::text IS NULL
               OR strpos(lower(e.name), lower($6)) > 0
               OR strpos(lower(e.canonical_key), lower($6)) > 0
               OR strpos(lower(e.description), lower($6)) > 0
           )
           AND (
               e.company_id IS NULL OR EXISTS (
                   SELECT 1 FROM company_permissions p
                   WHERE p.subject_kind = 'user' AND p.subject_id = $7
                     AND p.wiki_id = e.wiki_id AND p.company_id = e.company_id
                     AND p.action = 'read' AND p.revoked_at IS NULL
                     AND (p.expires_at IS NULL OR p.expires_at > $8)
                     AND (p.project_id IS NULL OR p.project_id = e.project_id)
               )
           )
         ORDER BY e.entity_type COLLATE \"C\" ASC, e.name COLLATE \"C\" ASC, e.id COLLATE \"C\" ASC
         LIMIT $9",
    )
    .bind(wiki_id)
    .bind(include_retired)
    .bind(entity_type_filter)
    .bind(client_filter.as_deref())
    .bind(project_filter.as_deref())
    .bind(q_filter.as_deref())
    .bind(&user.id)
    .bind(now_unix)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut items = Vec::with_capacity(rows.len());
    for (
        id,
        ewiki,
        entity_type,
        canonical_key,
        name,
        description,
        client_id,
        project_id,
        company_id,
        epistemic_kind,
        state,
        created_at,
        updated_at,
        sources_json,
    ) in rows
    {
        items.push(TechEntitySummary {
            id,
            wiki_id: ewiki,
            entity_type: EntityType::parse(&entity_type)?,
            canonical_key,
            name,
            description,
            client_id,
            project_id,
            company_id,
            epistemic_kind: parse_epistemic(&epistemic_kind)?,
            state,
            source_ids: parse_json_string_vec(&sources_json)?,
            created_at,
            updated_at,
        });
    }
    Ok(Items { items })
}

pub async fn web_get_entity(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    entity_id: &str,
) -> Result<TechEntityDetail, ApiError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    access::wiki_access_on(&mut tx, &user.id, wiki_id, false).await?;
    let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();
    let detail = fetch_web_entity_detail_on(&mut tx, &user.id, wiki_id, entity_id, now_unix).await?;
    tx.commit().await?;
    Ok(detail)
}

pub async fn web_create_entity(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    input: CreateEntityInput,
) -> Result<TechEntityDetail, ApiError> {
    let submission_id = parse_submission_uuid(&input.submission_id)?;
    let canonical_key = validate_canonical_key(&input.canonical_key)?;
    let name = validate_non_empty_text(&input.name, 200)?;
    let description = validate_optional_text(&input.description, 2000)?;
    let client_id = normalize_opt_id(input.client_id)?;
    let project_id = normalize_opt_id(input.project_id)?;
    let company_id = normalize_opt_id(input.company_id)?;
    validate_source_list(&input.source_ids)?;

    let payload_hash = payload_fingerprint((
        "web_create_entity",
        wiki_id,
        input.entity_type,
        &canonical_key,
        &name,
        &description,
        &client_id,
        &project_id,
        &company_id,
        &input.epistemic_kind,
        &input.source_ids,
    ))?;

    let user_id = user.id.clone();
    let wiki_id_owned = wiki_id.to_owned();
    let entity_type = input.entity_type;
    let epistemic_kind = input.epistemic_kind;
    let source_ids = input.source_ids;

    db::write(pool, move |conn| {
        let user_id = user_id.clone();
        let wiki_id = wiki_id_owned.clone();
        let submission_id = submission_id.clone();
        let payload_hash = payload_hash.clone();
        let canonical_key = canonical_key.clone();
        let name = name.clone();
        let description = description.clone();
        let client_id = client_id.clone();
        let project_id = project_id.clone();
        let company_id = company_id.clone();
        let epistemic_kind = epistemic_kind.clone();
        let source_ids = source_ids.clone();
        Box::pin(async move {
            access::wiki_access_on(conn, &user_id, &wiki_id, true).await?;
            if let Some(cid) = company_id.as_deref() {
                require_user_company_access(
                    conn,
                    &user_id,
                    &wiki_id,
                    Some(cid),
                    project_id.as_deref(),
                    CompanyAction::Write,
                    false,
                )
                .await?;
            }
            if let Some(existing_id) =
                check_submission(conn, &user_id, "create_entity", &submission_id, &payload_hash)
                    .await?
            {
                let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();
                return fetch_web_entity_detail_on(conn, &user_id, &wiki_id, &existing_id, now_unix)
                    .await;
            }
            verify_wiki_sources(conn, &wiki_id, &source_ids).await?;

            let entity_id = format!("ent-{}", uuid::Uuid::new_v4());
            let now = db::now();
            sqlx::query(
                "INSERT INTO tech_entities
                 (id, wiki_id, entity_type, canonical_key, name, description,
                  client_id, project_id, company_id, epistemic_kind, state,
                  author_id, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'active', $11, $12, $12)",
            )
            .bind(&entity_id)
            .bind(&wiki_id)
            .bind(entity_type.as_str())
            .bind(&canonical_key)
            .bind(&name)
            .bind(&description)
            .bind(client_id.as_deref())
            .bind(project_id.as_deref())
            .bind(company_id.as_deref())
            .bind(epistemic_as_str(&epistemic_kind))
            .bind(&user_id)
            .bind(&now)
            .execute(&mut *conn)
            .await
            .map_err(map_write_sql_err)?;

            for src_id in &source_ids {
                sqlx::query(
                    "INSERT INTO tech_entity_sources (entity_id, source_id) VALUES ($1, $2)",
                )
                .bind(&entity_id)
                .bind(src_id)
                .execute(&mut *conn)
                .await
                .map_err(map_write_sql_err)?;
            }

            record_submission(
                conn,
                &user_id,
                "create_entity",
                &submission_id,
                &payload_hash,
                &entity_id,
                &now,
            )
            .await?;

            record_graph_event(
                conn,
                &wiki_id,
                &user_id,
                "graph_entity_created",
                &entity_id,
                &now,
            )
            .await?;

            let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();
            fetch_web_entity_detail_on(conn, &user_id, &wiki_id, &entity_id, now_unix).await
        })
    })
    .await
}

pub async fn web_update_entity(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    entity_id: &str,
    input: UpdateEntityInput,
) -> Result<TechEntityDetail, ApiError> {
    let submission_id = parse_submission_uuid(&input.submission_id)?;
    let next_name = match input.name {
        Some(raw) => Some(validate_non_empty_text(&raw, 200)?),
        None => None,
    };
    let next_description = match input.description {
        Some(raw) => Some(validate_optional_text(&raw, 2000)?),
        None => None,
    };
    if !input.add_source_ids.is_empty() {
        validate_source_list(&input.add_source_ids)?;
    }
    if next_name.is_none()
        && next_description.is_none()
        && input.epistemic_kind.is_none()
        && input.add_source_ids.is_empty()
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }

    let payload_hash = payload_fingerprint((
        "web_update_entity",
        wiki_id,
        entity_id,
        &next_name,
        &next_description,
        &input.epistemic_kind,
        &input.add_source_ids,
    ))?;

    let user_id = user.id.clone();
    let wiki_id_owned = wiki_id.to_owned();
    let entity_id_owned = entity_id.to_owned();
    let next_epistemic = input.epistemic_kind;
    let add_source_ids = input.add_source_ids;

    db::write(pool, move |conn| {
        let user_id = user_id.clone();
        let wiki_id = wiki_id_owned.clone();
        let entity_id = entity_id_owned.clone();
        let submission_id = submission_id.clone();
        let payload_hash = payload_hash.clone();
        let next_name = next_name.clone();
        let next_description = next_description.clone();
        let next_epistemic = next_epistemic.clone();
        let add_source_ids = add_source_ids.clone();
        Box::pin(async move {
            access::wiki_access_on(conn, &user_id, &wiki_id, true).await?;
            let existing = fetch_entity_summary_on(conn, &wiki_id, &entity_id)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;
            require_user_company_access(
                conn,
                &user_id,
                &wiki_id,
                existing.company_id.as_deref(),
                existing.project_id.as_deref(),
                CompanyAction::Write,
                true,
            )
            .await?;

            if let Some(target_id) =
                check_submission(conn, &user_id, "update_entity", &submission_id, &payload_hash)
                    .await?
            {
                let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();
                return fetch_web_entity_detail_on(conn, &user_id, &wiki_id, &target_id, now_unix)
                    .await;
            }

            if existing.state != "active" {
                return Err(ApiError(ErrorCode::ConflictChanged));
            }
            if !add_source_ids.is_empty() {
                verify_wiki_sources(conn, &wiki_id, &add_source_ids).await?;
            }

            let final_name = next_name.unwrap_or(existing.name);
            let final_description = next_description.unwrap_or(existing.description);
            let final_epistemic = next_epistemic.unwrap_or(existing.epistemic_kind);
            let now = db::now();

            sqlx::query(
                "UPDATE tech_entities
                 SET name = $1, description = $2, epistemic_kind = $3,
                     author_id = $4, updated_at = $5
                 WHERE wiki_id = $6 AND id = $7",
            )
            .bind(&final_name)
            .bind(&final_description)
            .bind(epistemic_as_str(&final_epistemic))
            .bind(&user_id)
            .bind(&now)
            .bind(&wiki_id)
            .bind(&entity_id)
            .execute(&mut *conn)
            .await
            .map_err(map_write_sql_err)?;

            for src_id in &add_source_ids {
                sqlx::query(
                    "INSERT INTO tech_entity_sources (entity_id, source_id)
                     VALUES ($1, $2)
                     ON CONFLICT (entity_id, source_id) DO NOTHING",
                )
                .bind(&entity_id)
                .bind(src_id)
                .execute(&mut *conn)
                .await
                .map_err(map_write_sql_err)?;
            }

            record_submission(
                conn,
                &user_id,
                "update_entity",
                &submission_id,
                &payload_hash,
                &entity_id,
                &now,
            )
            .await?;

            record_graph_event(
                conn,
                &wiki_id,
                &user_id,
                "graph_entity_updated",
                &entity_id,
                &now,
            )
            .await?;

            let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();
            fetch_web_entity_detail_on(conn, &user_id, &wiki_id, &entity_id, now_unix).await
        })
    })
    .await
}

pub async fn web_retire_entity(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    entity_id: &str,
    input: RetireEntityInput,
) -> Result<TechEntityDetail, ApiError> {
    let submission_id = parse_submission_uuid(&input.submission_id)?;
    let reason = validate_non_empty_text(&input.reason, 2000)?;
    let payload_hash = payload_fingerprint(("web_retire_entity", wiki_id, entity_id, &reason))?;

    let user_id = user.id.clone();
    let wiki_id_owned = wiki_id.to_owned();
    let entity_id_owned = entity_id.to_owned();

    db::write(pool, move |conn| {
        let user_id = user_id.clone();
        let wiki_id = wiki_id_owned.clone();
        let entity_id = entity_id_owned.clone();
        let submission_id = submission_id.clone();
        let payload_hash = payload_hash.clone();
        Box::pin(async move {
            access::wiki_access_on(conn, &user_id, &wiki_id, true).await?;
            let existing = fetch_entity_summary_on(conn, &wiki_id, &entity_id)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;
            require_user_company_access(
                conn,
                &user_id,
                &wiki_id,
                existing.company_id.as_deref(),
                existing.project_id.as_deref(),
                CompanyAction::Write,
                true,
            )
            .await?;

            if let Some(target_id) =
                check_submission(conn, &user_id, "retire_entity", &submission_id, &payload_hash)
                    .await?
            {
                let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();
                return fetch_web_entity_detail_on(conn, &user_id, &wiki_id, &target_id, now_unix)
                    .await;
            }

            if existing.state != "active" {
                return Err(ApiError(ErrorCode::ConflictChanged));
            }
            let now = db::now();
            sqlx::query(
                "UPDATE tech_entities
                 SET state = 'retired', updated_at = $1
                 WHERE wiki_id = $2 AND id = $3",
            )
            .bind(&now)
            .bind(&wiki_id)
            .bind(&entity_id)
            .execute(&mut *conn)
            .await
            .map_err(map_write_sql_err)?;

            record_submission(
                conn,
                &user_id,
                "retire_entity",
                &submission_id,
                &payload_hash,
                &entity_id,
                &now,
            )
            .await?;

            record_graph_event(
                conn,
                &wiki_id,
                &user_id,
                "graph_entity_retired",
                &entity_id,
                &now,
            )
            .await?;

            let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();
            fetch_web_entity_detail_on(conn, &user_id, &wiki_id, &entity_id, now_unix).await
        })
    })
    .await
}

pub async fn web_create_edge(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    input: CreateEdgeInput,
) -> Result<DependencyEdgeView, ApiError> {
    let submission_id = parse_submission_uuid(&input.submission_id)?;
    let source_entity_id = validate_non_empty_text(&input.source_entity_id, 128)?;
    let target_entity_id = validate_non_empty_text(&input.target_entity_id, 128)?;
    if source_entity_id == target_entity_id {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let rationale = validate_non_empty_text(&input.rationale, 2000)?;
    validate_source_list(&input.source_ids)?;

    let payload_hash = payload_fingerprint((
        "web_create_edge",
        wiki_id,
        &source_entity_id,
        &target_entity_id,
        input.relation_type,
        &rationale,
        &input.epistemic_kind,
        &input.source_ids,
    ))?;

    let user_id = user.id.clone();
    let wiki_id_owned = wiki_id.to_owned();
    let relation_type = input.relation_type;
    let epistemic_kind = input.epistemic_kind;
    let source_ids = input.source_ids;

    db::write(pool, move |conn| {
        let user_id = user_id.clone();
        let wiki_id = wiki_id_owned.clone();
        let submission_id = submission_id.clone();
        let payload_hash = payload_hash.clone();
        let source_entity_id = source_entity_id.clone();
        let target_entity_id = target_entity_id.clone();
        let rationale = rationale.clone();
        let epistemic_kind = epistemic_kind.clone();
        let source_ids = source_ids.clone();
        Box::pin(async move {
            access::wiki_access_on(conn, &user_id, &wiki_id, true).await?;
            if let Some(existing_id) =
                check_submission(conn, &user_id, "create_edge", &submission_id, &payload_hash)
                    .await?
            {
                return fetch_edge_view_on(conn, &wiki_id, &existing_id)
                    .await?
                    .ok_or(ApiError(ErrorCode::NotFound));
            }

            let src_entity = fetch_entity_summary_on(conn, &wiki_id, &source_entity_id)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;
            let dst_entity = fetch_entity_summary_on(conn, &wiki_id, &target_entity_id)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;

            require_user_company_access(
                conn,
                &user_id,
                &wiki_id,
                src_entity.company_id.as_deref(),
                src_entity.project_id.as_deref(),
                CompanyAction::Write,
                true,
            )
            .await?;
            require_user_company_access(
                conn,
                &user_id,
                &wiki_id,
                dst_entity.company_id.as_deref(),
                dst_entity.project_id.as_deref(),
                CompanyAction::Write,
                true,
            )
            .await?;

            if src_entity.state != "active" || dst_entity.state != "active" {
                return Err(ApiError(ErrorCode::ConflictChanged));
            }
            ensure_edge_endpoints_compatible(&src_entity, &dst_entity)?;
            verify_wiki_sources(conn, &wiki_id, &source_ids).await?;

            let edge_id = format!("edge-{}", uuid::Uuid::new_v4());
            let now = db::now();
            sqlx::query(
                "INSERT INTO tech_dependency_edges
                 (id, wiki_id, source_entity_id, target_entity_id, relation_type,
                  rationale, epistemic_kind, state, superseded_by_edge_id,
                  author_id, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, 'active', NULL, $8, $9, $9)",
            )
            .bind(&edge_id)
            .bind(&wiki_id)
            .bind(&source_entity_id)
            .bind(&target_entity_id)
            .bind(relation_type.as_str())
            .bind(&rationale)
            .bind(epistemic_as_str(&epistemic_kind))
            .bind(&user_id)
            .bind(&now)
            .execute(&mut *conn)
            .await
            .map_err(map_write_sql_err)?;

            for src_id in &source_ids {
                sqlx::query(
                    "INSERT INTO tech_dependency_edge_sources (edge_id, source_id) VALUES ($1, $2)",
                )
                .bind(&edge_id)
                .bind(src_id)
                .execute(&mut *conn)
                .await
                .map_err(map_write_sql_err)?;
            }

            record_submission(
                conn,
                &user_id,
                "create_edge",
                &submission_id,
                &payload_hash,
                &edge_id,
                &now,
            )
            .await?;

            record_graph_event(
                conn,
                &wiki_id,
                &user_id,
                "graph_edge_created",
                &edge_id,
                &now,
            )
            .await?;

            fetch_edge_view_on(conn, &wiki_id, &edge_id)
                .await?
                .ok_or(ApiError(ErrorCode::InternalError))
        })
    })
    .await
}

pub async fn web_transition_edge(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    edge_id: &str,
    input: TransitionEdgeInput,
) -> Result<EdgeTransitionOutcome, ApiError> {
    let submission_id = parse_submission_uuid(&input.submission_id)?;
    let rationale = validate_non_empty_text(&input.rationale, 2000)?;
    let new_target_entity_id = normalize_opt_id(input.new_target_entity_id)?;
    if matches!(input.epistemic_kind, EpistemicKind::Assumption) {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    validate_source_list(&input.source_ids)?;

    let payload_hash = payload_fingerprint((
        "web_transition_edge",
        wiki_id,
        edge_id,
        input.explicit_substitution,
        &new_target_entity_id,
        &rationale,
        &input.epistemic_kind,
        &input.source_ids,
    ))?;

    let user_id = user.id.clone();
    let wiki_id_owned = wiki_id.to_owned();
    let edge_id_owned = edge_id.to_owned();
    let explicit_substitution = input.explicit_substitution;
    let epistemic_kind = input.epistemic_kind;
    let source_ids = input.source_ids;

    db::write(pool, move |conn| {
        let user_id = user_id.clone();
        let wiki_id = wiki_id_owned.clone();
        let edge_id = edge_id_owned.clone();
        let submission_id = submission_id.clone();
        let payload_hash = payload_hash.clone();
        let new_target_entity_id = new_target_entity_id.clone();
        let rationale = rationale.clone();
        let epistemic_kind = epistemic_kind.clone();
        let source_ids = source_ids.clone();
        Box::pin(async move {
            access::wiki_access_on(conn, &user_id, &wiki_id, true).await?;

            let op = if explicit_substitution {
                "replace_edge"
            } else {
                "dispute_edge"
            };
            let other_op = if explicit_substitution {
                "dispute_edge"
            } else {
                "replace_edge"
            };
            if check_submission(conn, &user_id, other_op, &submission_id, &payload_hash)
                .await?
                .is_some()
            {
                return Err(ApiError(ErrorCode::IdempotencyConflict));
            }
            if let Some(target_id) =
                check_submission(conn, &user_id, op, &submission_id, &payload_hash).await?
            {
                if explicit_substitution {
                    let new_edge = fetch_edge_view_on(conn, &wiki_id, &target_id).await?;
                    return Ok(EdgeTransitionOutcome {
                        status: "edge_superseded".to_owned(),
                        previous_edge_id: edge_id,
                        new_edge,
                        dispute: None,
                    });
                } else {
                    let dispute = fetch_dispute_view_on(conn, &wiki_id, &target_id).await?;
                    return Ok(EdgeTransitionOutcome {
                        status: "dispute_recorded".to_owned(),
                        previous_edge_id: edge_id,
                        new_edge: None,
                        dispute,
                    });
                }
            }

            let old_edge = fetch_edge_view_on(conn, &wiki_id, &edge_id)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;
            let src_entity = fetch_entity_summary_on(conn, &wiki_id, &old_edge.source_entity_id)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;
            let old_dst_entity =
                fetch_entity_summary_on(conn, &wiki_id, &old_edge.target_entity_id)
                    .await?
                    .ok_or(ApiError(ErrorCode::NotFound))?;

            require_user_company_access(
                conn,
                &user_id,
                &wiki_id,
                src_entity.company_id.as_deref(),
                src_entity.project_id.as_deref(),
                CompanyAction::Write,
                true,
            )
            .await?;
            require_user_company_access(
                conn,
                &user_id,
                &wiki_id,
                old_dst_entity.company_id.as_deref(),
                old_dst_entity.project_id.as_deref(),
                CompanyAction::Write,
                true,
            )
            .await?;

            if old_edge.state != "active" {
                return Err(ApiError(ErrorCode::ConflictChanged));
            }
            verify_wiki_sources(conn, &wiki_id, &source_ids).await?;

            let now = db::now();
            if explicit_substitution {
                let target_id = new_target_entity_id
                    .as_deref()
                    .unwrap_or(&old_edge.target_entity_id)
                    .to_owned();
                if target_id == old_edge.source_entity_id {
                    return Err(ApiError(ErrorCode::InvalidInput));
                }
                let new_dst_entity = fetch_entity_summary_on(conn, &wiki_id, &target_id)
                    .await?
                    .ok_or(ApiError(ErrorCode::NotFound))?;
                require_user_company_access(
                    conn,
                    &user_id,
                    &wiki_id,
                    new_dst_entity.company_id.as_deref(),
                    new_dst_entity.project_id.as_deref(),
                    CompanyAction::Write,
                    true,
                )
                .await?;
                if src_entity.state != "active" || new_dst_entity.state != "active" {
                    return Err(ApiError(ErrorCode::ConflictChanged));
                }
                ensure_edge_endpoints_compatible(&src_entity, &new_dst_entity)?;

                // Mark old edge superseded first so partial unique index on active edges allows replacement.
                sqlx::query(
                    "UPDATE tech_dependency_edges
                     SET state = 'superseded', updated_at = $1
                     WHERE wiki_id = $2 AND id = $3",
                )
                .bind(&now)
                .bind(&wiki_id)
                .bind(&edge_id)
                .execute(&mut *conn)
                .await
                .map_err(map_write_sql_err)?;

                let new_edge_id = format!("edge-{}", uuid::Uuid::new_v4());
                sqlx::query(
                    "INSERT INTO tech_dependency_edges
                     (id, wiki_id, source_entity_id, target_entity_id, relation_type,
                      rationale, epistemic_kind, state, superseded_by_edge_id,
                      author_id, created_at, updated_at)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, 'active', NULL, $8, $9, $9)",
                )
                .bind(&new_edge_id)
                .bind(&wiki_id)
                .bind(&old_edge.source_entity_id)
                .bind(&target_id)
                .bind(old_edge.relation_type.as_str())
                .bind(&rationale)
                .bind(epistemic_as_str(&epistemic_kind))
                .bind(&user_id)
                .bind(&now)
                .execute(&mut *conn)
                .await
                .map_err(map_write_sql_err)?;

                for src_id in &source_ids {
                    sqlx::query(
                        "INSERT INTO tech_dependency_edge_sources (edge_id, source_id) VALUES ($1, $2)",
                    )
                    .bind(&new_edge_id)
                    .bind(src_id)
                    .execute(&mut *conn)
                    .await
                    .map_err(map_write_sql_err)?;
                }

                sqlx::query(
                    "UPDATE tech_dependency_edges
                     SET superseded_by_edge_id = $1, updated_at = $2
                     WHERE wiki_id = $3 AND id = $4",
                )
                .bind(&new_edge_id)
                .bind(&now)
                .bind(&wiki_id)
                .bind(&edge_id)
                .execute(&mut *conn)
                .await
                .map_err(map_write_sql_err)?;

                sqlx::query(
                    "UPDATE tech_dependency_disputes
                     SET state = 'resolved'
                     WHERE wiki_id = $1 AND edge_id = $2 AND state = 'open'",
                )
                .bind(&wiki_id)
                .bind(&edge_id)
                .execute(&mut *conn)
                .await
                .map_err(map_write_sql_err)?;

                record_submission(
                    conn,
                    &user_id,
                    op,
                    &submission_id,
                    &payload_hash,
                    &new_edge_id,
                    &now,
                )
                .await?;

                record_graph_event(
                    conn,
                    &wiki_id,
                    &user_id,
                    "graph_edge_superseded",
                    &new_edge_id,
                    &now,
                )
                .await?;

                let new_edge = fetch_edge_view_on(conn, &wiki_id, &new_edge_id).await?;
                Ok(EdgeTransitionOutcome {
                    status: "edge_superseded".to_owned(),
                    previous_edge_id: edge_id,
                    new_edge,
                    dispute: None,
                })
            } else {
                if let Some(ref proposed_id) = new_target_entity_id {
                    if proposed_id == &old_edge.source_entity_id {
                        return Err(ApiError(ErrorCode::InvalidInput));
                    }
                    let proposed = fetch_entity_summary_on(conn, &wiki_id, proposed_id)
                        .await?
                        .ok_or(ApiError(ErrorCode::NotFound))?;
                    require_user_company_access(
                        conn,
                        &user_id,
                        &wiki_id,
                        proposed.company_id.as_deref(),
                        proposed.project_id.as_deref(),
                        CompanyAction::Read,
                        true,
                    )
                    .await?;
                    ensure_edge_endpoints_compatible(&src_entity, &proposed)?;
                }
                let dispute_id = format!("disp-{}", uuid::Uuid::new_v4());
                let original_json = serde_json::to_string(&old_edge.source_ids)
                    .map_err(|_| ApiError(ErrorCode::InternalError))?;
                let mut sorted_contra = source_ids.clone();
                sorted_contra.sort();
                let contra_json = serde_json::to_string(&sorted_contra)
                    .map_err(|_| ApiError(ErrorCode::InternalError))?;

                sqlx::query(
                    "INSERT INTO tech_dependency_disputes
                     (id, wiki_id, edge_id, proposed_target_entity_id, note,
                      original_source_ids, contradicting_source_ids, author_id, created_at, state)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'open')",
                )
                .bind(&dispute_id)
                .bind(&wiki_id)
                .bind(&edge_id)
                .bind(new_target_entity_id.as_deref())
                .bind(&rationale)
                .bind(&original_json)
                .bind(&contra_json)
                .bind(&user_id)
                .bind(&now)
                .execute(&mut *conn)
                .await
                .map_err(map_write_sql_err)?;

                record_submission(
                    conn,
                    &user_id,
                    op,
                    &submission_id,
                    &payload_hash,
                    &dispute_id,
                    &now,
                )
                .await?;

                record_graph_event(
                    conn,
                    &wiki_id,
                    &user_id,
                    "graph_edge_disputed",
                    &dispute_id,
                    &now,
                )
                .await?;

                let dispute = fetch_dispute_view_on(conn, &wiki_id, &dispute_id).await?;
                Ok(EdgeTransitionOutcome {
                    status: "dispute_recorded".to_owned(),
                    previous_edge_id: edge_id,
                    new_edge: None,
                    dispute,
                })
            }
        })
    })
    .await
}

pub async fn web_link_record(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    input: CreateLinkInput,
) -> Result<EntityKnowledgeLinkView, ApiError> {
    let submission_id = parse_submission_uuid(&input.submission_id)?;
    let entity_id = validate_non_empty_text(&input.entity_id, 128)?;
    let record_id = validate_non_empty_text(&input.record_id, 128)?;
    let link_kind = input.link_kind;

    let payload_hash = payload_fingerprint((
        "web_link_record",
        wiki_id,
        &entity_id,
        &record_id,
        link_kind,
    ))?;

    let user_id = user.id.clone();
    let wiki_id_owned = wiki_id.to_owned();

    db::write(pool, move |conn| {
        let user_id = user_id.clone();
        let wiki_id = wiki_id_owned.clone();
        let submission_id = submission_id.clone();
        let payload_hash = payload_hash.clone();
        let entity_id = entity_id.clone();
        let record_id = record_id.clone();
        Box::pin(async move {
            access::wiki_access_on(conn, &user_id, &wiki_id, true).await?;

            if check_submission(conn, &user_id, "link_record", &submission_id, &payload_hash)
                .await?
                .is_some()
            {
                return fetch_link_view_on(conn, &wiki_id, &entity_id, &record_id, link_kind)
                    .await?
                    .ok_or(ApiError(ErrorCode::NotFound));
            }

            let entity = fetch_entity_summary_on(conn, &wiki_id, &entity_id)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;
            require_user_company_access(
                conn,
                &user_id,
                &wiki_id,
                entity.company_id.as_deref(),
                entity.project_id.as_deref(),
                CompanyAction::Write,
                true,
            )
            .await?;

            let rec_row: Option<(Option<String>, Option<String>, String)> = sqlx::query_as(
                "SELECT company_id, project_id, state
                 FROM records
                 WHERE wiki_id = $1 AND id = $2",
            )
            .bind(&wiki_id)
            .bind(&record_id)
            .fetch_optional(&mut *conn)
            .await?;
            let Some((rec_company, rec_project, rec_state)) = rec_row else {
                return Err(ApiError(ErrorCode::NotFound));
            };
            require_user_company_access(
                conn,
                &user_id,
                &wiki_id,
                rec_company.as_deref(),
                rec_project.as_deref(),
                CompanyAction::Read,
                true,
            )
            .await?;
            if entity.state != "active" || rec_state != "active" {
                return Err(ApiError(ErrorCode::ConflictChanged));
            }

            let now = db::now();
            sqlx::query(
                "INSERT INTO tech_entity_knowledge_links
                 (wiki_id, entity_id, record_id, link_kind, author_id, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(&wiki_id)
            .bind(&entity_id)
            .bind(&record_id)
            .bind(link_kind.as_str())
            .bind(&user_id)
            .bind(&now)
            .execute(&mut *conn)
            .await
            .map_err(map_write_sql_err)?;

            let target_key = format!("{entity_id}:{record_id}:{}", link_kind.as_str());
            record_submission(
                conn,
                &user_id,
                "link_record",
                &submission_id,
                &payload_hash,
                &target_key,
                &now,
            )
            .await?;

            record_graph_event(
                conn,
                &wiki_id,
                &user_id,
                "graph_link_created",
                &target_key,
                &now,
            )
            .await?;

            fetch_link_view_on(conn, &wiki_id, &entity_id, &record_id, link_kind)
                .await?
                .ok_or(ApiError(ErrorCode::InternalError))
        })
    })
    .await
}

async fn fetch_link_view_on(
    conn: &mut PgConnection,
    wiki_id: &str,
    entity_id: &str,
    record_id: &str,
    link_kind: LinkKind,
) -> Result<Option<EntityKnowledgeLinkView>, ApiError> {
    let row: Option<(String, String, String, String, String, String, String, String)> =
        sqlx::query_as(
            "SELECT l.wiki_id, l.entity_id, l.record_id, l.link_kind,
                    r.title, r.head_revision_id, l.created_at,
                    COALESCE(
                        (SELECT json_agg(s.id ORDER BY s.id COLLATE \"C\")::text
                         FROM source_references f
                         JOIN original_sources s ON s.id = f.source_id
                         WHERE f.revision_id = r.head_revision_id
                           AND s.wiki_id = r.wiki_id),
                        '[]'
                    )
             FROM tech_entity_knowledge_links l
             JOIN records r ON r.id = l.record_id AND r.wiki_id = l.wiki_id
             WHERE l.wiki_id = $1 AND l.entity_id = $2 AND l.record_id = $3 AND l.link_kind = $4",
        )
        .bind(wiki_id)
        .bind(entity_id)
        .bind(record_id)
        .bind(link_kind.as_str())
        .fetch_optional(conn)
        .await?;

    let Some((lwiki, lentity, lrecord, lkind, title, revision_id, created_at, sources_json)) = row
    else {
        return Ok(None);
    };
    Ok(Some(EntityKnowledgeLinkView {
        wiki_id: lwiki,
        entity_id: lentity,
        record_id: lrecord,
        link_kind: LinkKind::parse(&lkind)?,
        title,
        revision_id,
        source_ids: parse_json_string_vec(&sources_json)?,
        created_at,
    }))
}

pub async fn web_impact_analysis(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    entity_id: &str,
    query: ImpactQuery,
) -> Result<ImpactAnalysisResponse, ApiError> {
    let direction = match query.direction.as_deref() {
        Some(raw) if !raw.trim().is_empty() => ImpactDirection::parse(raw.trim())?,
        _ => ImpactDirection::Both,
    };
    let max_hops = parse_query_int(
        query.max_hops.as_deref(),
        DEFAULT_IMPACT_HOPS,
        1,
        MAX_IMPACT_HOPS,
    )?;
    let limit = parse_query_int(
        query.limit.as_deref(),
        DEFAULT_IMPACT_LIMIT,
        1,
        MAX_IMPACT_LIMIT,
    )?;

    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    access::wiki_access_on(&mut tx, &user.id, wiki_id, false).await?;
    let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();

    let root = fetch_entity_summary_on(&mut tx, wiki_id, entity_id)
        .await?
        .ok_or(ApiError(ErrorCode::NotFound))?;
    require_user_company_access(
        &mut tx,
        &user.id,
        wiki_id,
        root.company_id.as_deref(),
        root.project_id.as_deref(),
        CompanyAction::Read,
        true,
    )
    .await?;
    if root.state != "active" {
        return Err(ApiError(ErrorCode::NotFound));
    }

    let seed_ids = vec![entity_id.to_owned()];
    let expansion = expand_graph_neighborhood_on(
        &mut tx,
        GraphScope::Web {
            wiki_id,
            user_id: &user.id,
            now_unix,
        },
        &seed_ids,
        direction,
        max_hops as i32,
        limit,
        false,
    )
    .await?;
    tx.commit().await?;

    Ok(ImpactAnalysisResponse {
        root_entity_id: entity_id.to_owned(),
        direction,
        max_hops: max_hops as i32,
        entities: expansion.entities,
        edges: expansion.edges,
        disputes: expansion.disputes,
        linked_records: expansion.linked_records,
    })
}

/// Shared bounded recursive graph traversal (`WITH RECURSIVE ... CYCLE`) used by both
/// structural impact analysis (`US1`) and hybrid retrieval (`US2`) across Web and Agent scopes.
/// Caller MUST already hold a `REPEATABLE READ READ ONLY` transaction and verified caller authz.
pub(crate) async fn expand_graph_neighborhood_on(
    conn: &mut PgConnection,
    scope: GraphScope<'_>,
    seed_entity_ids: &[String],
    direction: ImpactDirection,
    max_hops: i32,
    entity_limit: i64,
    include_seeds_in_entities: bool,
) -> Result<GraphExpansion, ApiError> {
    if seed_entity_ids.is_empty() {
        return Ok(GraphExpansion {
            entities: Vec::new(),
            edges: Vec::new(),
            disputes: Vec::new(),
            linked_records: Vec::new(),
        });
    }

    let dir_str = direction.as_str();
    let walked: Vec<(String, i32)> = match scope {
        GraphScope::Web {
            wiki_id,
            user_id,
            now_unix,
        } => {
            sqlx::query_as(
                "WITH RECURSIVE
                 authorized_entities AS (
                     SELECT e.id
                     FROM tech_entities e
                     WHERE e.wiki_id = $1
                       AND e.state = 'active'
                       AND (
                           e.company_id IS NULL OR EXISTS (
                               SELECT 1 FROM company_permissions p
                               WHERE p.subject_kind = 'user' AND p.subject_id = $2
                                 AND p.wiki_id = e.wiki_id AND p.company_id = e.company_id
                                 AND p.action = 'read' AND p.revoked_at IS NULL
                                 AND (p.expires_at IS NULL OR p.expires_at > $3)
                                 AND (p.project_id IS NULL OR p.project_id = e.project_id)
                           )
                       )
                 ),
                 authorized_edges AS (
                     SELECT ed.id, ed.source_entity_id, ed.target_entity_id
                     FROM tech_dependency_edges ed
                     JOIN authorized_entities s ON s.id = ed.source_entity_id
                     JOIN authorized_entities t ON t.id = ed.target_entity_id
                     WHERE ed.wiki_id = $1 AND ed.state = 'active'
                 ),
                 walk(entity_id, hop_distance) AS (
                     SELECT ae.id, 0
                     FROM authorized_entities ae
                     WHERE ae.id = ANY($4)
                     UNION ALL
                     SELECT
                         CASE
                             WHEN $5 = 'downstream' THEN e.target_entity_id
                             WHEN $5 = 'upstream' THEN e.source_entity_id
                             WHEN e.source_entity_id = w.entity_id THEN e.target_entity_id
                             ELSE e.source_entity_id
                         END,
                         w.hop_distance + 1
                     FROM walk w
                     JOIN authorized_edges e
                       ON (
                           ($5 = 'downstream' AND e.source_entity_id = w.entity_id)
                           OR ($5 = 'upstream' AND e.target_entity_id = w.entity_id)
                           OR ($5 = 'both' AND (e.source_entity_id = w.entity_id OR e.target_entity_id = w.entity_id))
                       )
                     WHERE w.hop_distance < $6
                 ) CYCLE entity_id SET is_cycle USING path
                 SELECT entity_id, MIN(hop_distance)::int AS hop_distance
                 FROM walk
                 WHERE NOT is_cycle
                 GROUP BY entity_id
                 ORDER BY MIN(hop_distance) ASC, entity_id COLLATE \"C\" ASC",
            )
            .bind(wiki_id)
            .bind(user_id)
            .bind(now_unix)
            .bind(seed_entity_ids)
            .bind(dir_str)
            .bind(max_hops)
            .fetch_all(&mut *conn)
            .await?
        }
        GraphScope::Agent {
            wiki_id,
            client_id,
            project_id,
        } => {
            sqlx::query_as(
                "WITH RECURSIVE
                 authorized_entities AS (
                     SELECT e.id
                     FROM tech_entities e
                     WHERE e.wiki_id = $1
                       AND e.client_id = $2
                       AND e.project_id = $3
                       AND e.company_id IS NULL
                       AND e.state = 'active'
                       AND e.epistemic_kind IN ('verified_fact', 'decision')
                       AND EXISTS (
                           SELECT 1 FROM tech_entity_sources es
                           JOIN original_sources s ON s.id = es.source_id
                           WHERE es.entity_id = e.id
                             AND s.wiki_id = e.wiki_id
                             AND s.project_id = e.project_id
                       )
                       AND NOT EXISTS (
                           SELECT 1 FROM tech_entity_sources es
                           JOIN original_sources s ON s.id = es.source_id
                           WHERE es.entity_id = e.id
                             AND (s.wiki_id <> e.wiki_id OR s.project_id IS DISTINCT FROM e.project_id)
                       )
                 ),
                 authorized_edges AS (
                     SELECT ed.id, ed.source_entity_id, ed.target_entity_id
                     FROM tech_dependency_edges ed
                     JOIN authorized_entities s ON s.id = ed.source_entity_id
                     JOIN authorized_entities t ON t.id = ed.target_entity_id
                     WHERE ed.wiki_id = $1
                       AND ed.state = 'active'
                       AND ed.epistemic_kind IN ('verified_fact', 'decision')
                       AND NOT EXISTS (
                           SELECT 1 FROM tech_dependency_disputes d
                           WHERE d.wiki_id = ed.wiki_id
                             AND d.edge_id = ed.id
                             AND d.state = 'open'
                       )
                       AND EXISTS (
                           SELECT 1 FROM tech_dependency_edge_sources es
                           JOIN original_sources os ON os.id = es.source_id
                           WHERE es.edge_id = ed.id
                             AND os.wiki_id = $1
                             AND os.project_id = $3
                       )
                       AND NOT EXISTS (
                           SELECT 1 FROM tech_dependency_edge_sources es
                           JOIN original_sources os ON os.id = es.source_id
                           WHERE es.edge_id = ed.id
                             AND (os.wiki_id <> $1 OR os.project_id IS DISTINCT FROM $3)
                       )
                 ),
                 walk(entity_id, hop_distance) AS (
                     SELECT ae.id, 0
                     FROM authorized_entities ae
                     WHERE ae.id = ANY($4)
                     UNION ALL
                     SELECT
                         CASE
                             WHEN $5 = 'downstream' THEN e.target_entity_id
                             WHEN $5 = 'upstream' THEN e.source_entity_id
                             WHEN e.source_entity_id = w.entity_id THEN e.target_entity_id
                             ELSE e.source_entity_id
                         END,
                         w.hop_distance + 1
                     FROM walk w
                     JOIN authorized_edges e
                       ON (
                           ($5 = 'downstream' AND e.source_entity_id = w.entity_id)
                           OR ($5 = 'upstream' AND e.target_entity_id = w.entity_id)
                           OR ($5 = 'both' AND (e.source_entity_id = w.entity_id OR e.target_entity_id = w.entity_id))
                       )
                     WHERE w.hop_distance < $6
                 ) CYCLE entity_id SET is_cycle USING path
                 SELECT entity_id, MIN(hop_distance)::int AS hop_distance
                 FROM walk
                 WHERE NOT is_cycle
                 GROUP BY entity_id
                 ORDER BY MIN(hop_distance) ASC, entity_id COLLATE \"C\" ASC",
            )
            .bind(wiki_id)
            .bind(client_id)
            .bind(project_id)
            .bind(seed_entity_ids)
            .bind(dir_str)
            .bind(max_hops)
            .fetch_all(&mut *conn)
            .await?
        }
    };

    if walked.is_empty() {
        return Ok(GraphExpansion {
            entities: Vec::new(),
            edges: Vec::new(),
            disputes: Vec::new(),
            linked_records: Vec::new(),
        });
    }

    // Keep all reached seeds (hop 0) + up to `entity_limit` neighbor entities (hop >= 1), or
    // `entity_limit` total when `include_seeds_in_entities` is true (hybrid mode).
    let mut hop_map: HashMap<String, i32> = HashMap::new();
    let mut selected_ids: Vec<String> = Vec::new();
    let mut returned_entity_ids: Vec<String> = Vec::new();
    let mut kept_count: i64 = 0;

    for (eid, hop) in walked {
        if hop == 0 {
            hop_map.insert(eid.clone(), 0);
            selected_ids.push(eid.clone());
            if include_seeds_in_entities && kept_count < entity_limit {
                returned_entity_ids.push(eid);
                kept_count += 1;
            }
        } else if kept_count < entity_limit {
            hop_map.insert(eid.clone(), hop);
            selected_ids.push(eid.clone());
            returned_entity_ids.push(eid);
            kept_count += 1;
        }
    }

    let wiki_id = match scope {
        GraphScope::Web { wiki_id, .. } | GraphScope::Agent { wiki_id, .. } => wiki_id,
    };

    // Fetch entity metadata for returned_entity_ids
    let entities = if returned_entity_ids.is_empty() {
        Vec::new()
    } else {
        let rows: Vec<(String, String, String, String, String)> = sqlx::query_as(
            "SELECT e.id, e.entity_type, e.canonical_key, e.name,
                    COALESCE(
                        (SELECT json_agg(es.source_id ORDER BY es.source_id COLLATE \"C\")::text
                         FROM tech_entity_sources es
                         WHERE es.entity_id = e.id),
                        '[]'
                    )
             FROM tech_entities e
             WHERE e.wiki_id = $1 AND e.id = ANY($2)",
        )
        .bind(wiki_id)
        .bind(&returned_entity_ids)
        .fetch_all(&mut *conn)
        .await?;

        let mut list = Vec::with_capacity(rows.len());
        for (entity_id, etype, canonical_key, name, sources_json) in rows {
            let hop_distance = *hop_map.get(&entity_id).unwrap_or(&0);
            list.push(ImpactEntity {
                entity_id,
                entity_type: EntityType::parse(&etype)?,
                canonical_key,
                name,
                hop_distance,
                source_ids: parse_json_string_vec(&sources_json)?,
            });
        }
        list.sort_by(|a, b| {
            a.hop_distance
                .cmp(&b.hop_distance)
                .then_with(|| a.entity_id.cmp(&b.entity_id))
        });
        list
    };

    // Fetch edges among selected_ids
    let edge_rows: Vec<(String, String, String, String, String, String)> = match scope {
        GraphScope::Web { wiki_id, .. } => {
            sqlx::query_as(
                "SELECT ed.id, ed.source_entity_id, ed.target_entity_id, ed.relation_type, ed.state,
                        COALESCE(
                            (SELECT json_agg(es.source_id ORDER BY es.source_id COLLATE \"C\")::text
                             FROM tech_dependency_edge_sources es
                             WHERE es.edge_id = ed.id),
                            '[]'
                        )
                 FROM tech_dependency_edges ed
                 WHERE ed.wiki_id = $1
                   AND ed.state = 'active'
                   AND ed.source_entity_id = ANY($2)
                   AND ed.target_entity_id = ANY($2)
                 ORDER BY ed.id COLLATE \"C\" ASC",
            )
            .bind(wiki_id)
            .bind(&selected_ids)
            .fetch_all(&mut *conn)
            .await?
        }
        GraphScope::Agent {
            wiki_id,
            project_id,
            ..
        } => {
            sqlx::query_as(
                "SELECT ed.id, ed.source_entity_id, ed.target_entity_id, ed.relation_type, ed.state,
                        COALESCE(
                            (SELECT json_agg(es.source_id ORDER BY es.source_id COLLATE \"C\")::text
                             FROM tech_dependency_edge_sources es
                             WHERE es.edge_id = ed.id),
                            '[]'
                        )
                 FROM tech_dependency_edges ed
                 WHERE ed.wiki_id = $1
                   AND ed.state = 'active'
                   AND ed.epistemic_kind IN ('verified_fact', 'decision')
                   AND ed.source_entity_id = ANY($2)
                   AND ed.target_entity_id = ANY($2)
                   AND NOT EXISTS (
                       SELECT 1 FROM tech_dependency_disputes d
                       WHERE d.wiki_id = ed.wiki_id
                         AND d.edge_id = ed.id
                         AND d.state = 'open'
                   )
                   AND EXISTS (
                       SELECT 1 FROM tech_dependency_edge_sources es
                       JOIN original_sources os ON os.id = es.source_id
                       WHERE es.edge_id = ed.id
                         AND os.wiki_id = $1
                         AND os.project_id = $3
                   )
                   AND NOT EXISTS (
                       SELECT 1 FROM tech_dependency_edge_sources es
                       JOIN original_sources os ON os.id = es.source_id
                       WHERE es.edge_id = ed.id
                         AND (os.wiki_id <> $1 OR os.project_id IS DISTINCT FROM $3)
                   )
                 ORDER BY ed.id COLLATE \"C\" ASC",
            )
            .bind(wiki_id)
            .bind(&selected_ids)
            .bind(project_id)
            .fetch_all(&mut *conn)
            .await?
        }
    };

    let mut edges = Vec::new();
    let mut touched_edge_ids = Vec::new();
    for (edge_id, src_id, dst_id, rel, state, sources_json) in edge_rows {
        let Some(&src_hop) = hop_map.get(&src_id) else {
            continue;
        };
        let Some(&dst_hop) = hop_map.get(&dst_id) else {
            continue;
        };
        let valid_hop = match direction {
            ImpactDirection::Downstream => src_hop < max_hops,
            ImpactDirection::Upstream => dst_hop < max_hops,
            ImpactDirection::Both => src_hop < max_hops || dst_hop < max_hops,
        };
        if !valid_hop {
            continue;
        }
        let edge_hop = match direction {
            ImpactDirection::Downstream => src_hop + 1,
            ImpactDirection::Upstream => dst_hop + 1,
            ImpactDirection::Both => src_hop.min(dst_hop) + 1,
        };
        touched_edge_ids.push(edge_id.clone());
        edges.push(ImpactEdge {
            edge_id,
            source_entity_id: src_id,
            target_entity_id: dst_id,
            relation_type: RelationType::parse(&rel)?,
            hop_distance: edge_hop,
            state,
            source_ids: parse_json_string_vec(&sources_json)?,
        });
    }
    edges.sort_by(|a, b| {
        a.hop_distance
            .cmp(&b.hop_distance)
            .then_with(|| a.edge_id.cmp(&b.edge_id))
    });

    // Fetch open disputes separately:
    // - Web: open disputes on active traversed edges.
    // - Agent: open disputes on active edges touching reached authorized entities (even though those
    //   disputed edges were excluded from active fact traversal above).
    let disputes = match scope {
        GraphScope::Web { wiki_id, .. } => {
            fetch_open_disputes_for_edges_on(conn, wiki_id, &touched_edge_ids).await?
        }
        GraphScope::Agent {
            wiki_id,
            client_id,
            project_id,
        } => {
            let dispute_edge_ids: Vec<String> = sqlx::query_scalar(
                "SELECT ed.id
                 FROM tech_dependency_edges ed
                 JOIN tech_entities s ON s.wiki_id = ed.wiki_id AND s.id = ed.source_entity_id
                 JOIN tech_entities t ON t.wiki_id = ed.wiki_id AND t.id = ed.target_entity_id
                 WHERE ed.wiki_id = $1
                   AND ed.state = 'active'
                   AND (ed.source_entity_id = ANY($2) OR ed.target_entity_id = ANY($2))
                   AND s.client_id = $3 AND s.project_id = $4 AND s.company_id IS NULL AND s.state = 'active'
                   AND t.client_id = $3 AND t.project_id = $4 AND t.company_id IS NULL AND t.state = 'active'
                   AND EXISTS (
                       SELECT 1 FROM tech_dependency_disputes d
                       WHERE d.wiki_id = ed.wiki_id AND d.edge_id = ed.id AND d.state = 'open'
                   )",
            )
            .bind(wiki_id)
            .bind(&selected_ids)
            .bind(client_id)
            .bind(project_id)
            .fetch_all(&mut *conn)
            .await?;
            fetch_open_disputes_for_edges_on(conn, wiki_id, &dispute_edge_ids).await?
        }
    };

    // Fetch authorized linked records across selected_ids
    let linked_rows: Vec<(String, String, String, String, String, String)> = match scope {
        GraphScope::Web {
            wiki_id,
            user_id,
            now_unix,
        } => {
            sqlx::query_as(
                "SELECT r.id, r.head_revision_id, r.title, l.entity_id, l.link_kind,
                        COALESCE(
                            (SELECT json_agg(s.id ORDER BY s.id COLLATE \"C\")::text
                             FROM source_references f
                             JOIN original_sources s ON s.id = f.source_id
                             WHERE f.revision_id = r.head_revision_id
                               AND s.wiki_id = r.wiki_id),
                            '[]'
                        )
                 FROM tech_entity_knowledge_links l
                 JOIN records r ON r.id = l.record_id AND r.wiki_id = l.wiki_id
                 WHERE l.wiki_id = $1
                   AND l.entity_id = ANY($2)
                   AND r.state = 'active'
                   AND (
                       r.company_id IS NULL OR EXISTS (
                           SELECT 1 FROM company_permissions p
                           WHERE p.subject_kind = 'user' AND p.subject_id = $3
                             AND p.wiki_id = r.wiki_id AND p.company_id = r.company_id
                             AND p.action = 'read' AND p.revoked_at IS NULL
                             AND (p.expires_at IS NULL OR p.expires_at > $4)
                             AND (p.project_id IS NULL OR p.project_id = r.project_id)
                       )
                   )
                 ORDER BY r.id COLLATE \"C\" ASC, l.entity_id COLLATE \"C\" ASC",
            )
            .bind(wiki_id)
            .bind(&selected_ids)
            .bind(user_id)
            .bind(now_unix)
            .fetch_all(&mut *conn)
            .await?
        }
        GraphScope::Agent {
            wiki_id,
            client_id,
            project_id,
        } => {
            sqlx::query_as(
                "SELECT r.id, r.head_revision_id, r.title, l.entity_id, l.link_kind,
                        COALESCE(
                            (SELECT json_agg(s.id ORDER BY s.id COLLATE \"C\")::text
                             FROM source_references f
                             JOIN original_sources s ON s.id = f.source_id
                             WHERE f.revision_id = r.head_revision_id
                               AND s.wiki_id = r.wiki_id
                               AND s.project_id = r.project_id),
                            '[]'
                        )
                 FROM tech_entity_knowledge_links l
                 JOIN records r ON r.id = l.record_id AND r.wiki_id = l.wiki_id
                 JOIN revisions v ON v.id = r.head_revision_id AND v.record_id = r.id
                 WHERE l.wiki_id = $1
                   AND l.entity_id = ANY($2)
                   AND r.client_id = $3
                   AND r.project_id = $4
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
                       WHERE c.record_id = r.id AND c.state = 'pending'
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
                 ORDER BY r.id COLLATE \"C\" ASC, l.entity_id COLLATE \"C\" ASC",
            )
            .bind(wiki_id)
            .bind(&selected_ids)
            .bind(client_id)
            .bind(project_id)
            .fetch_all(&mut *conn)
            .await?
        }
    };

    // Deduplicate linked records per (record_id, entity_id), keeping minimal hop_distance deterministically.
    let mut best_links: BTreeMap<(String, String), ImpactLinkedRecord> = BTreeMap::new();
    for (record_id, revision_id, title, entity_id, link_kind, sources_json) in linked_rows {
        let hop_distance = *hop_map.get(&entity_id).unwrap_or(&0);
        let candidate = ImpactLinkedRecord {
            record_id: record_id.clone(),
            revision_id,
            title,
            entity_id: entity_id.clone(),
            link_kind: LinkKind::parse(&link_kind)?,
            hop_distance,
            source_ids: parse_json_string_vec(&sources_json)?,
        };
        let key = (record_id, entity_id);
        match best_links.get(&key) {
            Some(existing) if existing.hop_distance <= candidate.hop_distance => {}
            _ => {
                best_links.insert(key, candidate);
            }
        }
    }
    let mut linked_records: Vec<ImpactLinkedRecord> = best_links.into_values().collect();
    linked_records.sort_by(|a, b| {
        a.hop_distance
            .cmp(&b.hop_distance)
            .then_with(|| a.record_id.cmp(&b.record_id))
            .then_with(|| a.entity_id.cmp(&b.entity_id))
    });

    Ok(GraphExpansion {
        entities,
        edges,
        disputes,
        linked_records,
    })
}

// ---------------------------------------------------------------------------
// Private Agent Channel (`mTLS -> stdio` ONLY)
// ---------------------------------------------------------------------------

async fn fetch_agent_entity_detail_on(
    conn: &mut PgConnection,
    wiki_id: &str,
    client_id: &str,
    project_id: &str,
    entity_id: &str,
) -> Result<TechEntityDetail, ApiError> {
    let entity = fetch_entity_summary_on(conn, wiki_id, entity_id)
        .await?
        .ok_or(ApiError(ErrorCode::NotFound))?;
    if entity.client_id.as_deref() != Some(client_id)
        || entity.project_id.as_deref() != Some(project_id)
        || entity.company_id.is_some()
        || entity.state != "active"
        || matches!(entity.epistemic_kind, EpistemicKind::Assumption)
    {
        return Err(ApiError(ErrorCode::NotFound));
    }

    Ok(TechEntityDetail {
        entity,
        outgoing_edges: Vec::new(),
        incoming_edges: Vec::new(),
        disputes: Vec::new(),
        linked_records: Vec::new(),
    })
}

pub async fn agent_create_entity(
    pool: &PgPool,
    agent: &VerifiedInsightAgent,
    input: AgentCreateEntityInput,
) -> Result<TechEntityDetail, ApiError> {
    if input.client_id.trim().is_empty()
        || input.project_id.trim().is_empty()
        || input.task_id.trim().is_empty()
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    if matches!(input.epistemic_kind, EpistemicKind::Assumption) {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let submission_id = parse_submission_uuid(&input.submission_id)?;
    let canonical_key = validate_canonical_key(&input.canonical_key)?;
    let name = validate_non_empty_text(&input.name, 200)?;
    let description = validate_optional_text(&input.description, 2000)?;
    validate_source_list(&input.source_ids)?;

    let payload_hash = payload_fingerprint((
        "agent_create_entity",
        &input.client_id,
        &input.project_id,
        &input.task_id,
        input.entity_type,
        &canonical_key,
        &name,
        &description,
        &input.epistemic_kind,
        &input.source_ids,
    ))?;

    let agent = agent.clone();
    let client_id = input.client_id;
    let project_id = input.project_id;
    let task_id = input.task_id;
    let entity_type = input.entity_type;
    let epistemic_kind = input.epistemic_kind;
    let source_ids = input.source_ids;

    db::write(pool, move |conn| {
        let agent = agent.clone();
        let client_id = client_id.clone();
        let project_id = project_id.clone();
        let task_id = task_id.clone();
        let submission_id = submission_id.clone();
        let payload_hash = payload_hash.clone();
        let canonical_key = canonical_key.clone();
        let name = name.clone();
        let description = description.clone();
        let epistemic_kind = epistemic_kind.clone();
        let source_ids = source_ids.clone();
        Box::pin(async move {
            let (wiki_id, author_id) =
                authority(conn, &agent, &client_id, &project_id, Some(&task_id)).await?;

            if let Some(existing_id) =
                check_submission(conn, &author_id, "create_entity", &submission_id, &payload_hash)
                    .await?
            {
                return fetch_agent_entity_detail_on(
                    conn,
                    &wiki_id,
                    &client_id,
                    &project_id,
                    &existing_id,
                )
                .await;
            }

            verify_project_sources(conn, &wiki_id, &project_id, &source_ids).await?;

            let entity_id = format!("ent-{}", uuid::Uuid::new_v4());
            let now = db::now();
            sqlx::query(
                "INSERT INTO tech_entities
                 (id, wiki_id, entity_type, canonical_key, name, description,
                  client_id, project_id, company_id, epistemic_kind, state,
                  author_id, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NULL, $9, 'active', $10, $11, $11)",
            )
            .bind(&entity_id)
            .bind(&wiki_id)
            .bind(entity_type.as_str())
            .bind(&canonical_key)
            .bind(&name)
            .bind(&description)
            .bind(&client_id)
            .bind(&project_id)
            .bind(epistemic_as_str(&epistemic_kind))
            .bind(&author_id)
            .bind(&now)
            .execute(&mut *conn)
            .await
            .map_err(map_write_sql_err)?;

            for src_id in &source_ids {
                sqlx::query(
                    "INSERT INTO tech_entity_sources (entity_id, source_id) VALUES ($1, $2)",
                )
                .bind(&entity_id)
                .bind(src_id)
                .execute(&mut *conn)
                .await
                .map_err(map_write_sql_err)?;
            }

            record_submission(
                conn,
                &author_id,
                "create_entity",
                &submission_id,
                &payload_hash,
                &entity_id,
                &now,
            )
            .await?;

            record_graph_event(
                conn,
                &wiki_id,
                &author_id,
                "graph_entity_created",
                &entity_id,
                &now,
            )
            .await?;

            fetch_agent_entity_detail_on(conn, &wiki_id, &client_id, &project_id, &entity_id).await
        })
    })
    .await
}

pub async fn agent_create_edge(
    pool: &PgPool,
    agent: &VerifiedInsightAgent,
    input: AgentCreateEdgeInput,
) -> Result<DependencyEdgeView, ApiError> {
    if input.client_id.trim().is_empty()
        || input.project_id.trim().is_empty()
        || input.task_id.trim().is_empty()
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    if matches!(input.epistemic_kind, EpistemicKind::Assumption) {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let submission_id = parse_submission_uuid(&input.submission_id)?;
    let source_entity_id = validate_non_empty_text(&input.source_entity_id, 128)?;
    let target_entity_id = validate_non_empty_text(&input.target_entity_id, 128)?;
    if source_entity_id == target_entity_id {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let rationale = validate_non_empty_text(&input.rationale, 2000)?;
    validate_source_list(&input.source_ids)?;

    let payload_hash = payload_fingerprint((
        "agent_create_edge",
        &input.client_id,
        &input.project_id,
        &input.task_id,
        &source_entity_id,
        &target_entity_id,
        input.relation_type,
        &rationale,
        &input.epistemic_kind,
        &input.source_ids,
    ))?;

    let agent = agent.clone();
    let client_id = input.client_id;
    let project_id = input.project_id;
    let task_id = input.task_id;
    let relation_type = input.relation_type;
    let epistemic_kind = input.epistemic_kind;
    let source_ids = input.source_ids;

    db::write(pool, move |conn| {
        let agent = agent.clone();
        let client_id = client_id.clone();
        let project_id = project_id.clone();
        let task_id = task_id.clone();
        let submission_id = submission_id.clone();
        let payload_hash = payload_hash.clone();
        let source_entity_id = source_entity_id.clone();
        let target_entity_id = target_entity_id.clone();
        let rationale = rationale.clone();
        let epistemic_kind = epistemic_kind.clone();
        let source_ids = source_ids.clone();
        Box::pin(async move {
            let (wiki_id, author_id) =
                authority(conn, &agent, &client_id, &project_id, Some(&task_id)).await?;

            if let Some(existing_id) =
                check_submission(conn, &author_id, "create_edge", &submission_id, &payload_hash)
                    .await?
            {
                return fetch_edge_view_on(conn, &wiki_id, &existing_id)
                    .await?
                    .ok_or(ApiError(ErrorCode::NotFound));
            }

            let src_entity = fetch_entity_summary_on(conn, &wiki_id, &source_entity_id)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;
            let dst_entity = fetch_entity_summary_on(conn, &wiki_id, &target_entity_id)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;

            let in_scope = |e: &TechEntitySummary| {
                e.client_id.as_deref() == Some(client_id.as_str())
                    && e.project_id.as_deref() == Some(project_id.as_str())
                    && e.company_id.is_none()
                    && e.state == "active"
            };
            if !in_scope(&src_entity) || !in_scope(&dst_entity) {
                return Err(ApiError(ErrorCode::Forbidden));
            }

            verify_project_sources(conn, &wiki_id, &project_id, &source_ids).await?;

            let edge_id = format!("edge-{}", uuid::Uuid::new_v4());
            let now = db::now();
            sqlx::query(
                "INSERT INTO tech_dependency_edges
                 (id, wiki_id, source_entity_id, target_entity_id, relation_type,
                  rationale, epistemic_kind, state, superseded_by_edge_id,
                  author_id, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, 'active', NULL, $8, $9, $9)",
            )
            .bind(&edge_id)
            .bind(&wiki_id)
            .bind(&source_entity_id)
            .bind(&target_entity_id)
            .bind(relation_type.as_str())
            .bind(&rationale)
            .bind(epistemic_as_str(&epistemic_kind))
            .bind(&author_id)
            .bind(&now)
            .execute(&mut *conn)
            .await
            .map_err(map_write_sql_err)?;

            for src_id in &source_ids {
                sqlx::query(
                    "INSERT INTO tech_dependency_edge_sources (edge_id, source_id) VALUES ($1, $2)",
                )
                .bind(&edge_id)
                .bind(src_id)
                .execute(&mut *conn)
                .await
                .map_err(map_write_sql_err)?;
            }

            record_submission(
                conn,
                &author_id,
                "create_edge",
                &submission_id,
                &payload_hash,
                &edge_id,
                &now,
            )
            .await?;

            record_graph_event(
                conn,
                &wiki_id,
                &author_id,
                "graph_edge_created",
                &edge_id,
                &now,
            )
            .await?;

            fetch_edge_view_on(conn, &wiki_id, &edge_id)
                .await?
                .ok_or(ApiError(ErrorCode::InternalError))
        })
    })
    .await
}

pub async fn agent_link_record(
    pool: &PgPool,
    agent: &VerifiedInsightAgent,
    input: AgentCreateLinkInput,
) -> Result<EntityKnowledgeLinkView, ApiError> {
    if input.client_id.trim().is_empty()
        || input.project_id.trim().is_empty()
        || input.task_id.trim().is_empty()
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let submission_id = parse_submission_uuid(&input.submission_id)?;
    let entity_id = validate_non_empty_text(&input.entity_id, 128)?;
    let record_id = validate_non_empty_text(&input.record_id, 128)?;
    let link_kind = input.link_kind;

    let payload_hash = payload_fingerprint((
        "agent_link_record",
        &input.client_id,
        &input.project_id,
        &input.task_id,
        &entity_id,
        &record_id,
        link_kind,
    ))?;

    let agent = agent.clone();
    let client_id = input.client_id;
    let project_id = input.project_id;
    let task_id = input.task_id;

    db::write(pool, move |conn| {
        let agent = agent.clone();
        let client_id = client_id.clone();
        let project_id = project_id.clone();
        let task_id = task_id.clone();
        let submission_id = submission_id.clone();
        let payload_hash = payload_hash.clone();
        let entity_id = entity_id.clone();
        let record_id = record_id.clone();
        Box::pin(async move {
            let (wiki_id, author_id) =
                authority(conn, &agent, &client_id, &project_id, Some(&task_id)).await?;

            if check_submission(conn, &author_id, "link_record", &submission_id, &payload_hash)
                .await?
                .is_some()
            {
                return fetch_link_view_on(conn, &wiki_id, &entity_id, &record_id, link_kind)
                    .await?
                    .ok_or(ApiError(ErrorCode::NotFound));
            }

            let entity = fetch_entity_summary_on(conn, &wiki_id, &entity_id)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;
            if entity.client_id.as_deref() != Some(client_id.as_str())
                || entity.project_id.as_deref() != Some(project_id.as_str())
                || entity.company_id.is_some()
                || entity.state != "active"
            {
                return Err(ApiError(ErrorCode::Forbidden));
            }

            let record_in_scope: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                    SELECT 1 FROM records r
                    WHERE r.wiki_id = $1 AND r.id = $2
                      AND r.client_id = $3 AND r.project_id = $4
                      AND r.company_id IS NULL AND r.state = 'active'
                )",
            )
            .bind(&wiki_id)
            .bind(&record_id)
            .bind(&client_id)
            .bind(&project_id)
            .fetch_one(&mut *conn)
            .await?;
            if !record_in_scope {
                return Err(ApiError(ErrorCode::Forbidden));
            }

            let now = db::now();
            sqlx::query(
                "INSERT INTO tech_entity_knowledge_links
                 (wiki_id, entity_id, record_id, link_kind, author_id, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(&wiki_id)
            .bind(&entity_id)
            .bind(&record_id)
            .bind(link_kind.as_str())
            .bind(&author_id)
            .bind(&now)
            .execute(&mut *conn)
            .await
            .map_err(map_write_sql_err)?;

            let target_key = format!("{entity_id}:{record_id}:{}", link_kind.as_str());
            record_submission(
                conn,
                &author_id,
                "link_record",
                &submission_id,
                &payload_hash,
                &target_key,
                &now,
            )
            .await?;

            record_graph_event(
                conn,
                &wiki_id,
                &author_id,
                "graph_link_created",
                &target_key,
                &now,
            )
            .await?;

            fetch_link_view_on(conn, &wiki_id, &entity_id, &record_id, link_kind)
                .await?
                .ok_or(ApiError(ErrorCode::InternalError))
        })
    })
    .await
}

pub async fn agent_impact_analysis(
    pool: &PgPool,
    agent: &VerifiedInsightAgent,
    entity_id: &str,
    query: AgentImpactQuery,
) -> Result<ImpactAnalysisResponse, ApiError> {
    if query.client_id.trim().is_empty() || query.project_id.trim().is_empty() {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let direction = match query.direction.as_deref() {
        Some(raw) if !raw.trim().is_empty() => ImpactDirection::parse(raw.trim())?,
        _ => ImpactDirection::Both,
    };
    let max_hops = parse_query_int(
        query.max_hops.as_deref(),
        DEFAULT_IMPACT_HOPS,
        1,
        MAX_IMPACT_HOPS,
    )?;
    let limit = parse_query_int(
        query.limit.as_deref(),
        DEFAULT_IMPACT_LIMIT,
        1,
        MAX_IMPACT_LIMIT,
    )?;

    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let (wiki_id, _author_id) =
        authority(&mut tx, agent, &query.client_id, &query.project_id, None).await?;

    let root_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM tech_entities e
            WHERE e.wiki_id = $1 AND e.id = $2
              AND e.client_id = $3 AND e.project_id = $4
              AND e.company_id IS NULL AND e.state = 'active'
              AND e.epistemic_kind IN ('verified_fact', 'decision')
              AND EXISTS (
                  SELECT 1 FROM tech_entity_sources es
                  JOIN original_sources s ON s.id = es.source_id
                  WHERE es.entity_id = e.id
                    AND s.wiki_id = e.wiki_id AND s.project_id = e.project_id
              )
              AND NOT EXISTS (
                  SELECT 1 FROM tech_entity_sources es
                  JOIN original_sources s ON s.id = es.source_id
                  WHERE es.entity_id = e.id
                    AND (s.wiki_id <> e.wiki_id OR s.project_id IS DISTINCT FROM e.project_id)
              )
        )",
    )
    .bind(&wiki_id)
    .bind(entity_id)
    .bind(&query.client_id)
    .bind(&query.project_id)
    .fetch_one(&mut *tx)
    .await?;
    if !root_ok {
        return Err(ApiError(ErrorCode::NotFound));
    }

    let seed_ids = vec![entity_id.to_owned()];
    let expansion = expand_graph_neighborhood_on(
        &mut tx,
        GraphScope::Agent {
            wiki_id: &wiki_id,
            client_id: &query.client_id,
            project_id: &query.project_id,
        },
        &seed_ids,
        direction,
        max_hops as i32,
        limit,
        false,
    )
    .await?;
    tx.commit().await?;

    Ok(ImpactAnalysisResponse {
        root_entity_id: entity_id.to_owned(),
        direction,
        max_hops: max_hops as i32,
        entities: expansion.entities,
        edges: expansion.edges,
        disputes: expansion.disputes,
        linked_records: expansion.linked_records,
    })
}

/// Validates and deduplicates anchor entity IDs (up to `max_anchors`).
pub(crate) fn validate_anchor_entity_ids(
    raw: &[String],
    max_anchors: usize,
) -> Result<Vec<String>, ApiError> {
    if raw.len() > max_anchors {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(raw.len());
    for id in raw {
        let trimmed = id.trim();
        if trimmed.is_empty() || trimmed.len() > 128 || trimmed.contains('\0') {
            return Err(ApiError(ErrorCode::InvalidInput));
        }
        if seen.insert(trimmed.to_owned()) {
            out.push(trimmed.to_owned());
        }
    }
    Ok(out)
}
