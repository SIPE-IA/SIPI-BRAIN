use crate::{
    agent_connection::{Catalog, Destination, TestResult},
    auth, db,
    hybrid_context::{self, HybridContextResponse, WebHybridContextInput},
    models::*,
    semantic_search::{self, SemanticRuntime, SemanticSearchResponse, WebSemanticSearchInput},
    services,
    tech_graph::{
        self, CreateEdgeInput, CreateEntityInput, CreateLinkInput, DependencyEdgeView,
        EdgeTransitionOutcome, EntityKnowledgeLinkView, ImpactAnalysisResponse, ImpactQuery,
        ListEntitiesQuery, RetireEntityInput, TechEntityDetail, TechEntitySummary,
        TransitionEdgeInput, UpdateEntityInput,
    },
};
use axum::{
    Json, Router,
    extract::{Path as RoutePath, Query, Request, State, rejection::JsonRejection},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{any, get, post},
};
use serde::de::DeserializeOwned;
use sqlx::PgPool;
use std::{path::Path, sync::Arc};
use tower_http::services::{ServeDir, ServeFile};
use tower_sessions::{Expiry, Session, SessionManagerLayer, cookie::SameSite};

#[derive(Clone)]
pub struct AppState {
    pub login_limiter: Arc<auth::LoginLimiter>,
    pub pool: PgPool,
    pub origins: Arc<Vec<String>>,
    catalog: Catalog,
    vault: Option<Arc<dyn crate::windows_vault::SecretVault>>,
    semantic: SemanticRuntime,
    pub nexus: crate::nexus_connection::NexusGate,
}

pub async fn application(
    pool: PgPool,
    origin: &str,
    static_dir: &Path,
) -> Result<Router, String> {
    application_full(
        pool,
        origin,
        static_dir,
        Catalog::default(),
        None,
        SemanticRuntime::default(),
    )
    .await
}

pub async fn application_with_semantic(
    pool: PgPool,
    origin: &str,
    static_dir: &Path,
    semantic: SemanticRuntime,
) -> Result<Router, String> {
    application_full(pool, origin, static_dir, Catalog::default(), None, semantic).await
}

pub async fn application_with_catalog(
    pool: PgPool,
    origin: &str,
    static_dir: &Path,
    catalog: Catalog,
) -> Result<Router, String> {
    application_full(pool, origin, static_dir, catalog, None, SemanticRuntime::default()).await
}

pub async fn application_with_vault(
    pool: PgPool,
    origin: &str,
    static_dir: &Path,
    vault: Option<Arc<dyn crate::windows_vault::SecretVault>>,
) -> Result<Router, String> {
    application_full(
        pool,
        origin,
        static_dir,
        Catalog::default(),
        vault,
        SemanticRuntime::default(),
    )
    .await
}

pub async fn application_with_catalog_and_vault(
    pool: PgPool,
    origin: &str,
    static_dir: &Path,
    catalog: Catalog,
    vault: Option<Arc<dyn crate::windows_vault::SecretVault>>,
) -> Result<Router, String> {
    application_full(pool, origin, static_dir, catalog, vault, SemanticRuntime::default()).await
}

pub async fn application_full(
    pool: PgPool,
    origin: &str,
    static_dir: &Path,
    catalog: Catalog,
    vault: Option<Arc<dyn crate::windows_vault::SecretVault>>,
    semantic: SemanticRuntime,
) -> Result<Router, String> {
    application_with_nexus_exchange(
        pool,
        origin,
        static_dir,
        catalog,
        vault,
        semantic,
        None,
        crate::nexus_connection::NexusGate::always_connected(),
    )
    .await
}

pub async fn application_with_nexus_exchange(
    pool: PgPool,
    origin: &str,
    static_dir: &Path,
    catalog: Catalog,
    vault: Option<Arc<dyn crate::windows_vault::SecretVault>>,
    semantic: SemanticRuntime,
    nexus_exchange: Option<crate::nexus_exchange::NexusExchangeRuntime>,
    nexus: crate::nexus_connection::NexusGate,
) -> Result<Router, String> {
    if !static_dir.is_dir() || !static_dir.join("index.html").is_file() {
        return Err("Static directory must contain index.html.".into());
    }
    db::verify_runtime_schema(&pool).await?;
    let store = db::session_store(&pool);
    let mut origins = vec![origin.to_owned()];
    if let Ok(dev_origin) = std::env::var("SIPIBRAIN_DEV_ORIGIN") {
        if dev_origin != "http://127.0.0.1:5173" && dev_origin != "http://localhost:5173" {
            return Err("Development origin must be exact loopback Vite origin.".into());
        }
        origins.push(dev_origin);
    }
    let insight_memory = crate::insight_memory::router(pool.clone());
    let nexus_exchange_router = nexus_exchange
        .map(|runtime| crate::nexus_exchange::router(pool.clone(), runtime));
    let state = AppState {
        login_limiter: Default::default(),
        pool,
        origins: Arc::new(origins),
        catalog,
        vault,
        semantic,
        nexus: nexus.clone(),
    };
    let sessions = SessionManagerLayer::new(store)
        .with_name("sipibrain.sid")
        .with_http_only(true)
        .with_same_site(SameSite::Strict)
        .with_secure(origin.starts_with("https://"))
        .with_expiry(Expiry::OnInactivity(time::Duration::hours(8)));
    let api = Router::new()
        .route("/session", get(session_state))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/secrets", post(create_secret))
        .route("/wikis", get(wikis))
        .route("/memory-map", get(memory_map))
        .route("/sectors", get(sector_overview))
        .route("/cli-people", get(cli_people))
        .route("/cli-emails", axum::routing::put(assign_cli_email))
        .route("/wikis/{wiki_id}/records/{record_id}/sector", axum::routing::put(set_record_sector))
        .route("/admin/sectors", post(create_sector))
        .route(
            "/admin/wikis/{wiki_id}/companies/{company_id}/sector",
            axum::routing::put(set_company_sector),
        )
        .route("/admin/sectors/{sector_id}", axum::routing::put(rename_sector))
        .route("/admin/sectors/{sector_id}/merge", post(merge_sector))
        .route("/nexus-connection", get(nexus_connection_view))
        .route("/nexus-detection", get(nexus_detection))
        .route(
            "/admin/nexus-detection/config",
            post(configure_nexus_detection),
        )
        .route("/admin/nexus-detection/detect", post(detect_nexus_agents))
        .route("/layer-rules", get(layer_rules))
        .route("/admin/layer-rules/{layer_key}", post(update_layer_rule))
        .route(
            "/wikis/{wiki_id}/companies/{company_id}/records",
            get(company_records).post(create_company_record),
        )
        .route(
            "/wikis/{wiki_id}/private-experiences",
            get(private_experiences).post(create_private_experience),
        )
        .route("/wikis/{wiki_id}/records", get(records).post(create_record))
        .route("/wikis/{wiki_id}/semantic-search", post(web_semantic_search))
        .route("/wikis/{wiki_id}/hybrid-context", post(web_hybrid_context))
        .route(
            "/wikis/{wiki_id}/graph/entities",
            get(graph_list_entities).post(graph_create_entity),
        )
        .route(
            "/wikis/{wiki_id}/graph/entities/{entity_id}",
            get(graph_get_entity).patch(graph_update_entity),
        )
        .route(
            "/wikis/{wiki_id}/graph/entities/{entity_id}/retire",
            post(graph_retire_entity),
        )
        .route(
            "/wikis/{wiki_id}/graph/entities/{entity_id}/impact",
            get(graph_impact_analysis),
        )
        .route("/wikis/{wiki_id}/graph/edges", post(graph_create_edge))
        .route(
            "/wikis/{wiki_id}/graph/edges/{edge_id}/transitions",
            post(graph_transition_edge),
        )
        .route("/wikis/{wiki_id}/graph/links", post(graph_link_record))
        .route("/wikis/{wiki_id}/records/{record_id}", get(record))
        .route(
            "/wikis/{wiki_id}/insight-citations/{record_id}",
            get(insight_citation),
        )
        .route(
            "/wikis/{wiki_id}/insight-tasks/{task_id}/usage",
            get(insight_task_usage),
        )
        .route("/wikis/{wiki_id}/sources", post(create_source))
        .route("/wikis/{wiki_id}/sources/{source_id}", get(source))
        .route(
            "/wikis/{wiki_id}/records/{record_id}/proposals",
            post(propose),
        )
        .route("/wikis/{wiki_id}/conflicts", get(conflicts))
        .route(
            "/wikis/{wiki_id}/conflicts/{conflict_id}/resolve",
            post(resolve),
        )
        .route("/wikis/{wiki_id}/records/{record_id}/links", post(link))
        .route("/wikis/{wiki_id}/records/{record_id}/reviews", post(review))
        .route(
            "/wikis/{wiki_id}/maintenance",
            get(maintenance).post(set_maintenance),
        )
        .route("/wikis/{wiki_id}/events", get(events))
        .route("/admin/assignments", get(assignments).post(set_assignment))
        .route("/admin/wikis", get(admin_wikis).post(create_wiki))
        .route("/admin/agents", get(admin_agents).post(register_agent))
        .route("/admin/connection-destinations", get(connection_destinations))
        .route("/admin/agents/{agent_id}/connection", axum::routing::put(save_connection))
        .route("/admin/agents/{agent_id}/connection/test", post(test_connection))
        .route("/admin/wiki-activity", get(wiki_activity))
        .route("/global-patterns", get(global_patterns))
        .route(
            "/global-patterns/candidates",
            get(global_pattern_candidates).post(submit_global_pattern_candidate),
        )
        .route(
            "/global-patterns/candidates/{candidate_id}/decision",
            post(decide_global_pattern_candidate),
        )
        .fallback(not_found)
        .layer(middleware::from_fn_with_state(state.clone(), protect))
        .layer(sessions)
        .with_state(state)
        .nest("/agent-memory/v1", insight_memory);
    let api = if let Some(nexus_router) = nexus_exchange_router {
        api.nest("/nexus-exchange/v1", nexus_router)
    } else {
        api
    };
    // Outermost, so it also covers the nested agent and exchange routers.
    let api = api.layer(middleware::from_fn_with_state(nexus, require_nexus));
    Ok(Router::new()
        .route("/api", any(not_found))
        .nest("/api", api)
        .fallback_service(
            ServeDir::new(static_dir).fallback(ServeFile::new(static_dir.join("index.html"))),
        ))
}

/// Routes that must keep working while Nexus is not connected: signing in and fixing the connection.
fn open_while_blocked(path: &str) -> bool {
    matches!(
        path,
        "/session" | "/login" | "/logout" | "/nexus-connection" | "/admin/nexus-connection"
    ) || path.starts_with("/admin/nexus-detection")
}

async fn require_nexus(
    State(gate): State<crate::nexus_connection::NexusGate>,
    request: Request,
    next: Next,
) -> Response {
    if gate.is_connected() || open_while_blocked(request.uri().path()) {
        return next.run(request).await;
    }
    let status = gate.view(false).status;
    let mut response = (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(serde_json::json!({
            "code": "nexus_required",
            "message": "SIPI Nexus must be connected.",
            "status": status,
        })),
    )
        .into_response();
    response
        .headers_mut()
        .insert("cache-control", HeaderValue::from_static("no-store"));
    response
}

async fn nexus_connection_view(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<crate::nexus_connection::ConnectionView>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(state.nexus.view(user.role == Role::Admin)))
}

async fn protect(
    State(state): State<AppState>,
    session: Session,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if !matches!(request.method().as_str(), "GET" | "HEAD" | "OPTIONS") {
        let origin = request
            .headers()
            .get("origin")
            .and_then(|v| v.to_str().ok());
        let token = request
            .headers()
            .get("X-CSRF-Token")
            .and_then(|v| v.to_str().ok());
        let expected = session
            .get::<String>("csrf")
            .await
            .map_err(auth::session_error)?;
        if !origin.is_some_and(|o| state.origins.iter().any(|allowed| allowed == o))
            || token.is_none()
            || expected.as_deref() != token
        {
            return Err(ApiError(ErrorCode::InvalidRequestOrigin));
        }
    }
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert("cache-control", HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}
#[derive(serde::Deserialize)]
struct RecordSectorInput {
    sector_id: Option<String>,
}
#[derive(serde::Deserialize)]
struct SectorNameInput {
    name: String,
}
#[derive(serde::Deserialize)]
struct SectorMergeInput {
    into: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CliEmailInput {
    email: String,
    user_id: Option<String>,
}

async fn cli_people(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<crate::cli_people::CliPeople>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let is_admin = auth::require_admin(&user).is_ok();
    Ok(Json(crate::cli_people::overview(&state.pool, &user.id, is_admin).await?))
}

async fn assign_cli_email(
    State(state): State<AppState>,
    session: Session,
    payload: Result<Json<CliEmailInput>, JsonRejection>,
) -> Result<axum::http::StatusCode, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    let CliEmailInput { email, user_id } = input(payload)?;
    crate::cli_people::assign_email(&state.pool, &user.id, &email, user_id).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

async fn sector_overview(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<crate::sectors::Overview>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(crate::sectors::overview(&state.pool, &user.id, &state.semantic).await?))
}

async fn set_record_sector(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki, record)): RoutePath<(String, String)>,
    payload: Result<Json<RecordSectorInput>, JsonRejection>,
) -> Result<axum::http::StatusCode, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let RecordSectorInput { sector_id } = input(payload)?;
    crate::sectors::set_record_sector(&state.pool, &user.id, &wiki, &record, sector_id).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
struct CompanySectorInput {
    sector_id: String,
}

async fn set_company_sector(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki, company)): RoutePath<(String, String)>,
    payload: Result<Json<CompanySectorInput>, JsonRejection>,
) -> Result<axum::http::StatusCode, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let CompanySectorInput { sector_id } = input(payload)?;
    crate::sectors::set_company_sector(&state.pool, &user.id, &wiki, &company, &sector_id).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

async fn create_sector(
    State(state): State<AppState>,
    session: Session,
    payload: Result<Json<SectorNameInput>, JsonRejection>,
) -> Result<(axum::http::StatusCode, Json<serde_json::Value>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    let SectorNameInput { name } = input(payload)?;
    let id = crate::sectors::create_sector(&state.pool, &user.id, &name).await?;
    Ok((axum::http::StatusCode::CREATED, Json(serde_json::json!({ "id": id }))))
}

async fn rename_sector(
    State(state): State<AppState>,
    session: Session,
    RoutePath(sector): RoutePath<String>,
    payload: Result<Json<SectorNameInput>, JsonRejection>,
) -> Result<axum::http::StatusCode, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    let SectorNameInput { name } = input(payload)?;
    crate::sectors::rename_sector(&state.pool, &user.id, &sector, &name).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

async fn merge_sector(
    State(state): State<AppState>,
    session: Session,
    RoutePath(sector): RoutePath<String>,
    payload: Result<Json<SectorMergeInput>, JsonRejection>,
) -> Result<axum::http::StatusCode, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    let SectorMergeInput { into } = input(payload)?;
    crate::sectors::merge_sector(&state.pool, &user.id, &sector, &into).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

fn input<T: DeserializeOwned>(payload: Result<Json<T>, JsonRejection>) -> Result<T, ApiError> {
    payload
        .map(|Json(value)| value)
        .map_err(|_| ApiError(ErrorCode::InvalidInput))
}
async fn session_state(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<SessionState>, ApiError> {
    Ok(Json(SessionState {
        user: auth::current_user(&state.pool, &session).await?,
        csrf_token: auth::csrf(&session).await?,
    }))
}
async fn login(
    State(state): State<AppState>,
    session: Session,
    payload: Result<Json<LoginInput>, JsonRejection>,
) -> Result<Json<SessionState>, ApiError> {
    let input: LoginInput = input(payload)?;
    if !state
        .login_limiter
        .try_attempt(&input.username, std::time::Instant::now())
    {
        return Err(ApiError(ErrorCode::TooManyAttempts));
    }
    let user = auth::authenticate(&state.pool, &input.username, input.password).await?;
    state.login_limiter.succeeded(&input.username);
    session.cycle_id().await.map_err(auth::session_error)?;
    session
        .insert("user_id", &user.id)
        .await
        .map_err(auth::session_error)?;
    let csrf_token = auth::token();
    session
        .insert("csrf", &csrf_token)
        .await
        .map_err(auth::session_error)?;
    Ok(Json(SessionState {
        user: Some(user),
        csrf_token,
    }))
}
async fn logout(
    session: Session,
    payload: Result<Json<serde_json::Value>, JsonRejection>,
) -> Result<Json<SessionState>, ApiError> {
    let value = input(payload)?;
    if value != serde_json::json!({}) {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    session.flush().await.map_err(auth::session_error)?;
    Ok(Json(SessionState {
        user: None,
        csrf_token: auth::csrf(&session).await?,
    }))
}
async fn wikis(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Items<Wiki>>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(services::wikis(&state.pool, &user).await?))
}
async fn records(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki_id): RoutePath<String>,
    query: Result<Query<RecordQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<Items<RecordSummary>>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let Query(query) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    Ok(Json(
        services::records(&state.pool, &user, &wiki_id, query).await?,
    ))
}
async fn assignments(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Assignments>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(services::assignments(&state.pool, &user).await?))
}
async fn admin_wikis(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<WikiAdminIndex>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(services::admin_wikis(&state.pool, &user).await?))
}
async fn connection_destinations(
    State(state): State<AppState>, session: Session,
) -> Result<Json<Items<Destination>>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    Ok(Json(state.catalog.destinations().await))
}

async fn save_connection(
    State(state): State<AppState>, session: Session, RoutePath(agent): RoutePath<String>,
    payload: Result<Json<ConnectionInput>, JsonRejection>,
) -> Result<Json<ConnectionSummary>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    let config = input(payload)?;
    let mut catalog = state.catalog.lock().await;
    if !catalog.allows(&config.destination_id).await {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    Ok(Json(services::save_connection(&state.pool, &user, &agent, config).await?))
}

async fn test_connection(
    State(state): State<AppState>, session: Session, RoutePath(agent): RoutePath<String>,
    payload: Result<Json<ConnectionTestInput>, JsonRejection>,
) -> Result<Json<TestResult>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    let ConnectionTestInput { revision } = input(payload)?;
    if revision.trim().is_empty() {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    Ok(Json(state.catalog.test(&state.pool, &user, &agent, revision).await?))
}

async fn admin_agents(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Items<AgentOnboardingItem>>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(services::admin_agents(&state.pool, &user).await?))
}

async fn register_agent(
    State(state): State<AppState>,
    session: Session,
    payload: Result<Json<AgentRegistration>, JsonRejection>,
) -> Result<(StatusCode, Json<AgentOnboardingItem>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    Ok((StatusCode::CREATED, Json(services::register_agent(&state.pool, &user, input(payload)?).await?)))
}

async fn wiki_activity(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Items<WikiActivitySummary>>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(services::wiki_activity(&state.pool, &user).await?))
}
async fn create_wiki(
    State(state): State<AppState>,
    session: Session,
    payload: Result<Json<WikiCreateInput>, JsonRejection>,
) -> Result<(StatusCode, Json<WikiAdminItem>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    Ok((
        StatusCode::CREATED,
        Json(services::create_wiki(&state.pool, &user, input(payload)?).await?),
    ))
}
async fn set_assignment(
    State(state): State<AppState>,
    session: Session,
    payload: Result<Json<AssignmentInput>, JsonRejection>,
) -> Result<Json<AssignmentResult>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    Ok(Json(
        services::set_assignment(&state.pool, &user, input(payload)?).await?,
    ))
}
async fn not_found() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorBody {
            code: ErrorCode::NotFound,
            message: "Resource not found.".into(),
        }),
    )
}

async fn create_source(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki): RoutePath<String>,
    payload: Result<Json<SourceInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Source>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok((
        StatusCode::CREATED,
        Json(services::create_source(&state.pool, &user, &wiki, input(payload)?).await?),
    ))
}
async fn source(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki, source)): RoutePath<(String, String)>,
) -> Result<Json<Source>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        services::get_source(&state.pool, &user, &wiki, &source).await?,
    ))
}
async fn create_record(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki): RoutePath<String>,
    payload: Result<Json<RecordInput>, JsonRejection>,
) -> Result<(StatusCode, Json<RecordDetail>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok((
        StatusCode::CREATED,
        Json(services::create_record(&state.pool, &user, &wiki, input(payload)?).await?),
    ))
}
async fn record(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki, record)): RoutePath<(String, String)>,
) -> Result<Json<RecordDetail>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        services::get_record(&state.pool, &user, &wiki, &record).await?,
    ))
}
async fn propose(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki, record)): RoutePath<(String, String)>,
    payload: Result<Json<ProposalInput>, JsonRejection>,
) -> Result<(StatusCode, Json<ProposalResult>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let (status, result) =
        services::propose(&state.pool, &user, &wiki, &record, input(payload)?).await?;
    Ok((
        StatusCode::from_u16(status).expect("fixed proposal status"),
        Json(result),
    ))
}
async fn conflicts(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki): RoutePath<String>,
) -> Result<Json<Items<Conflict>>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(services::conflicts(&state.pool, &user, &wiki).await?))
}
async fn resolve(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki, conflict)): RoutePath<(String, String)>,
    payload: Result<Json<ResolutionInput>, JsonRejection>,
) -> Result<(StatusCode, Json<RecordDetail>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    Ok((
        StatusCode::CREATED,
        Json(services::resolve(&state.pool, &user, &wiki, &conflict, input(payload)?).await?),
    ))
}
async fn link(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki, record)): RoutePath<(String, String)>,
    payload: Result<Json<LinkInput>, JsonRejection>,
) -> Result<(StatusCode, Json<RecordLink>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok((
        StatusCode::CREATED,
        Json(services::link(&state.pool, &user, &wiki, &record, input(payload)?).await?),
    ))
}
async fn review(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki, record)): RoutePath<(String, String)>,
    payload: Result<Json<ReviewInput>, JsonRejection>,
) -> Result<(StatusCode, Json<KnowledgeReview>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok((
        StatusCode::CREATED,
        Json(services::review(&state.pool, &user, &wiki, &record, input(payload)?).await?),
    ))
}
async fn maintenance(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki): RoutePath<String>,
) -> Result<Json<Maintenance>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        services::maintenance(&state.pool, &user, &wiki).await?,
    ))
}
async fn set_maintenance(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki): RoutePath<String>,
    payload: Result<Json<MaintenanceInput>, JsonRejection>,
) -> Result<Json<Maintenance>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        services::set_maintenance(&state.pool, &user, &wiki, input(payload)?).await?,
    ))
}
async fn events(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki): RoutePath<String>,
) -> Result<Json<Items<WikiEvent>>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(services::events(&state.pool, &user, &wiki).await?))
}

async fn create_secret(
    State(state): State<AppState>,
    session: Session,
    payload: Result<Json<SecretInput>, JsonRejection>,
) -> Result<(StatusCode, Json<SecretCreated>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let result = services::create_secret(&state.pool, &user, state.vault, input(payload)?).await?;
    Ok((StatusCode::CREATED, Json(result)))
}

async fn global_patterns(
    State(state): State<AppState>,
    session: Session,
    query: Result<Query<GlobalPatternQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<Items<GlobalPattern>>, ApiError> {
    let _user = auth::require_user(&state.pool, &session).await?;
    let Query(query) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    Ok(Json(
        services::query_global_patterns(&state.pool, query).await?,
    ))
}

async fn submit_global_pattern_candidate(
    State(state): State<AppState>,
    session: Session,
    payload: Result<Json<GlobalPatternCandidateInput>, JsonRejection>,
) -> Result<(StatusCode, Json<GlobalPatternCandidate>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok((
        StatusCode::CREATED,
        Json(services::submit_global_pattern_candidate(&state.pool, &user, input(payload)?).await?),
    ))
}

async fn global_pattern_candidates(
    State(state): State<AppState>,
    session: Session,
    query: Result<Query<GlobalCandidateQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<Items<GlobalPatternCandidate>>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let Query(query) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    Ok(Json(
        services::list_global_pattern_candidates(&state.pool, &user, query).await?,
    ))
}

async fn decide_global_pattern_candidate(
    State(state): State<AppState>,
    session: Session,
    RoutePath(candidate_id): RoutePath<String>,
    payload: Result<Json<GlobalPublicationDecisionInput>, JsonRejection>,
) -> Result<Json<GlobalPublicationDecisionResult>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        services::decide_global_pattern_candidate(
            &state.pool,
            &user,
            &candidate_id,
            input(payload)?,
        )
        .await?,
    ))
}

async fn memory_map(
    State(state): State<AppState>,
    session: Session,
    query: Result<Query<MemoryMapQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<MemoryMapSnapshot>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let Query(query) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    Ok(Json(
        services::memory_map(&state.pool, &user, query.include_inactive).await?,
    ))
}

async fn nexus_detection(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<NexusDetectionState>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        services::nexus_detection_state(&state.pool, &user).await?,
    ))
}

async fn configure_nexus_detection(
    State(state): State<AppState>,
    session: Session,
    payload: Result<Json<NexusDetectionConfigInput>, JsonRejection>,
) -> Result<Json<NexusDetectionState>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    Ok(Json(
        services::configure_and_detect_nexus(&state.pool, &user, input(payload)?).await?,
    ))
}

async fn detect_nexus_agents(
    State(state): State<AppState>,
    session: Session,
    payload: Result<Json<serde_json::Value>, JsonRejection>,
) -> Result<Json<NexusDetectionState>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    auth::require_admin(&user)?;
    let value = input(payload)?;
    if value != serde_json::json!({}) {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    Ok(Json(
        services::detect_nexus_agents(&state.pool, &user).await?,
    ))
}

async fn company_records(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki_id, company_id)): RoutePath<(String, String)>,
    query: Result<Query<CompanyRecordQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<Items<RecordSummary>>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let Query(query) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    Ok(Json(
        services::list_company_records(&state.pool, &user, &wiki_id, &company_id, query).await?,
    ))
}

async fn create_company_record(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki_id, company_id)): RoutePath<(String, String)>,
    payload: Result<Json<RecordInput>, JsonRejection>,
) -> Result<(StatusCode, Json<RecordDetail>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok((
        StatusCode::CREATED,
        Json(
            services::create_company_record(
                &state.pool,
                &user,
                &wiki_id,
                &company_id,
                input(payload)?,
            )
            .await?,
        ),
    ))
}

async fn private_experiences(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki_id): RoutePath<String>,
    query: Result<Query<UiPrivateExperienceQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<Items<PrivateExperience>>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let Query(query) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    Ok(Json(
        services::list_ui_private_experiences(&state.pool, &user, &wiki_id, query).await?,
    ))
}

async fn create_private_experience(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki_id): RoutePath<String>,
    payload: Result<Json<UiPrivateExperienceInput>, JsonRejection>,
) -> Result<(StatusCode, Json<PrivateExperience>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok((
        StatusCode::CREATED,
        Json(
            services::create_ui_private_experience(&state.pool, &user, &wiki_id, input(payload)?)
                .await?,
        ),
    ))
}

async fn layer_rules(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Items<LayerGovernanceRule>>, ApiError> {
    let _user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(services::list_layer_rules(&state.pool).await?))
}

async fn update_layer_rule(
    State(state): State<AppState>,
    session: Session,
    RoutePath(layer_key): RoutePath<String>,
    payload: Result<Json<LayerRuleInput>, JsonRejection>,
) -> Result<Json<LayerGovernanceRule>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        services::update_layer_rule(&state.pool, &user, &layer_key, input(payload)?).await?,
    ))
}

async fn insight_citation(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki_id, record_id)): RoutePath<(String, String)>,
) -> Result<Json<crate::insight_memory::InsightCitationDetail>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        crate::insight_memory::human_citation_detail(&state.pool, &user, &wiki_id, &record_id)
            .await?,
    ))
}

async fn insight_task_usage(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki_id, task_id)): RoutePath<(String, String)>,
) -> Result<Json<crate::insight_memory::InsightTaskUsage>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        crate::insight_memory::human_task_usage(&state.pool, &user, &wiki_id, &task_id).await?,
    ))
}

async fn web_semantic_search(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki_id): RoutePath<String>,
    payload: Result<Json<WebSemanticSearchInput>, JsonRejection>,
) -> Result<Json<SemanticSearchResponse>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let query = input(payload)?;
    Ok(Json(
        semantic_search::web_semantic_search(&state.pool, &state.semantic, &user, &wiki_id, query)
            .await?,
    ))
}

async fn web_hybrid_context(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki_id): RoutePath<String>,
    payload: Result<Json<WebHybridContextInput>, JsonRejection>,
) -> Result<Json<HybridContextResponse>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let query = input(payload)?;
    Ok(Json(
        hybrid_context::web_hybrid_context(&state.pool, &state.semantic, &user, &wiki_id, query)
            .await?,
    ))
}

async fn graph_list_entities(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki_id): RoutePath<String>,
    query: Result<Query<ListEntitiesQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<Items<TechEntitySummary>>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let Query(query) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    Ok(Json(
        tech_graph::web_list_entities(&state.pool, &user, &wiki_id, query).await?,
    ))
}

async fn graph_create_entity(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki_id): RoutePath<String>,
    payload: Result<Json<CreateEntityInput>, JsonRejection>,
) -> Result<(StatusCode, Json<TechEntityDetail>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok((
        StatusCode::CREATED,
        Json(tech_graph::web_create_entity(&state.pool, &user, &wiki_id, input(payload)?).await?),
    ))
}

async fn graph_get_entity(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki_id, entity_id)): RoutePath<(String, String)>,
) -> Result<Json<TechEntityDetail>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        tech_graph::web_get_entity(&state.pool, &user, &wiki_id, &entity_id).await?,
    ))
}

async fn graph_update_entity(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki_id, entity_id)): RoutePath<(String, String)>,
    payload: Result<Json<UpdateEntityInput>, JsonRejection>,
) -> Result<Json<TechEntityDetail>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        tech_graph::web_update_entity(&state.pool, &user, &wiki_id, &entity_id, input(payload)?)
            .await?,
    ))
}

async fn graph_retire_entity(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki_id, entity_id)): RoutePath<(String, String)>,
    payload: Result<Json<RetireEntityInput>, JsonRejection>,
) -> Result<Json<TechEntityDetail>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok(Json(
        tech_graph::web_retire_entity(&state.pool, &user, &wiki_id, &entity_id, input(payload)?)
            .await?,
    ))
}

async fn graph_create_edge(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki_id): RoutePath<String>,
    payload: Result<Json<CreateEdgeInput>, JsonRejection>,
) -> Result<(StatusCode, Json<DependencyEdgeView>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok((
        StatusCode::CREATED,
        Json(tech_graph::web_create_edge(&state.pool, &user, &wiki_id, input(payload)?).await?),
    ))
}

async fn graph_transition_edge(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki_id, edge_id)): RoutePath<(String, String)>,
    payload: Result<Json<TransitionEdgeInput>, JsonRejection>,
) -> Result<(StatusCode, Json<EdgeTransitionOutcome>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok((
        StatusCode::CREATED,
        Json(
            tech_graph::web_transition_edge(
                &state.pool,
                &user,
                &wiki_id,
                &edge_id,
                input(payload)?,
            )
            .await?,
        ),
    ))
}

async fn graph_link_record(
    State(state): State<AppState>,
    session: Session,
    RoutePath(wiki_id): RoutePath<String>,
    payload: Result<Json<CreateLinkInput>, JsonRejection>,
) -> Result<(StatusCode, Json<EntityKnowledgeLinkView>), ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    Ok((
        StatusCode::CREATED,
        Json(tech_graph::web_link_record(&state.pool, &user, &wiki_id, input(payload)?).await?),
    ))
}

async fn graph_impact_analysis(
    State(state): State<AppState>,
    session: Session,
    RoutePath((wiki_id, entity_id)): RoutePath<(String, String)>,
    query: Result<Query<ImpactQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<ImpactAnalysisResponse>, ApiError> {
    let user = auth::require_user(&state.pool, &session).await?;
    let Query(query) = query.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    Ok(Json(
        tech_graph::web_impact_analysis(&state.pool, &user, &wiki_id, &entity_id, query).await?,
    ))
}
