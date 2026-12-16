use crate::insight_memory::{VerifiedInsightAgent, private_router_with_semantic};
use crate::semantic_search::SemanticRuntime;
use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, Uri, header},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::io::{BufRead, Read, Write};
use tower::ServiceExt;

const REQUEST_LIMIT: usize = 512 * 1024;
const RESPONSE_LIMIT: usize = 2 * 1024 * 1024;
const CONTEXT: &str = "/api/agent-memory/v1/context";
const RECORDS: &str = "/api/agent-memory/v1/records";
const PENDING_QUESTIONS: &str = "/api/agent-memory/v1/pending-questions";
const SEMANTIC_SEARCH: &str = "/api/agent-memory/v1/semantic-search";
const HYBRID_CONTEXT: &str = "/api/agent-memory/v1/hybrid-context";
const GRAPH_ENTITIES: &str = "/api/agent-memory/v1/graph/entities";
const GRAPH_EDGES: &str = "/api/agent-memory/v1/graph/edges";
const GRAPH_LINKS: &str = "/api/agent-memory/v1/graph/links";
const GRAPH_ENTITIES_PREFIX: &str = "/api/agent-memory/v1/graph/entities/";
const RECORDS_PREFIX: &str = "/api/agent-memory/v1/records/";
const TASKS_PREFIX: &str = "/api/agent-memory/v1/tasks/";

fn valid_segment(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && !matches!(value, "." | "..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    method: String,
    path: String,
    body: Value,
}

/// Accept one request from the private gateway's inherited stdio pipes only.
pub async fn serve_once(pool: PgPool, principal: String) -> Result<(), String> {
    let valid = principal.len() <= 128
        && principal
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && principal
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    if !valid {
        return Err("Invalid local memory service identity.".to_owned());
    }
    let mut bytes = Vec::new();
    std::io::stdin()
        .lock()
        .take((REQUEST_LIMIT + 1) as u64)
        .read_until(b'\n', &mut bytes)
        .map_err(|_| "Cannot read local memory request.".to_owned())?;
    let result = if bytes.len() > REQUEST_LIMIT || bytes.last() != Some(&b'\n') {
        error(400, "invalid_input")
    } else if !crate::nexus_connection::persisted_connected(&pool).await {
        error(503, "nexus_required")
    } else if let Ok(envelope) = serde_json::from_slice(&bytes) {
        dispatch(pool, principal, envelope).await
    } else {
        error(400, "invalid_input")
    };
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, &result)
        .map_err(|_| "Cannot write local memory response.".to_owned())?;
    writeln!(out).map_err(|_| "Cannot write local memory response.".to_owned())?;
    Ok(())
}

async fn dispatch(pool: PgPool, principal: String, input: Envelope) -> Value {
    let Ok(uri) = input.path.parse::<Uri>() else {
        return error(400, "invalid_input");
    };
    if uri.scheme().is_some() || uri.authority().is_some() || input.path.len() > 2048 {
        return error(400, "invalid_input");
    }
    let (method, target, body) = match (input.method.as_str(), uri.path()) {
        ("GET", CONTEXT) if input.body.is_null() => {
            let Some(query) = uri.query() else {
                return error(400, "invalid_input");
            };
            (Method::GET, format!("/context?{query}"), Body::empty())
        }
        ("GET", path)
            if input.body.is_null()
                && path
                    .strip_prefix(RECORDS_PREFIX)
                    .is_some_and(valid_segment) =>
        {
            let Some(query) = uri.query() else {
                return error(400, "invalid_input");
            };
            let id = path.strip_prefix(RECORDS_PREFIX).unwrap();
            (Method::GET, format!("/records/{id}?{query}"), Body::empty())
        }
        ("POST", RECORDS) if uri.query().is_none() && input.body.is_object() => (
            Method::POST,
            "/records".to_owned(),
            Body::from(input.body.to_string()),
        ),
        ("POST", PENDING_QUESTIONS) if uri.query().is_none() && input.body.is_object() => (
            Method::POST,
            "/pending-questions".to_owned(),
            Body::from(input.body.to_string()),
        ),
        ("POST", SEMANTIC_SEARCH) if uri.query().is_none() && input.body.is_object() => (
            Method::POST,
            "/semantic-search".to_owned(),
            Body::from(input.body.to_string()),
        ),
        ("POST", HYBRID_CONTEXT) if uri.query().is_none() && input.body.is_object() => (
            Method::POST,
            "/hybrid-context".to_owned(),
            Body::from(input.body.to_string()),
        ),
        ("POST", GRAPH_ENTITIES) if uri.query().is_none() && input.body.is_object() => (
            Method::POST,
            "/graph/entities".to_owned(),
            Body::from(input.body.to_string()),
        ),
        ("POST", GRAPH_EDGES) if uri.query().is_none() && input.body.is_object() => (
            Method::POST,
            "/graph/edges".to_owned(),
            Body::from(input.body.to_string()),
        ),
        ("POST", GRAPH_LINKS) if uri.query().is_none() && input.body.is_object() => (
            Method::POST,
            "/graph/links".to_owned(),
            Body::from(input.body.to_string()),
        ),
        ("GET", path)
            if input.body.is_null()
                && path
                    .strip_prefix(GRAPH_ENTITIES_PREFIX)
                    .and_then(|rest| rest.strip_suffix("/impact"))
                    .is_some_and(valid_segment) =>
        {
            let Some(query) = uri.query() else {
                return error(400, "invalid_input");
            };
            let id = path
                .strip_prefix(GRAPH_ENTITIES_PREFIX)
                .and_then(|rest| rest.strip_suffix("/impact"))
                .unwrap();
            (
                Method::GET,
                format!("/graph/entities/{id}/impact?{query}"),
                Body::empty(),
            )
        }
        ("POST", path)
            if uri.query().is_none()
                && input.body.is_object()
                && path
                    .strip_prefix(RECORDS_PREFIX)
                    .and_then(|rest| rest.strip_suffix("/revisions"))
                    .is_some_and(valid_segment) =>
        {
            let id = path
                .strip_prefix(RECORDS_PREFIX)
                .and_then(|rest| rest.strip_suffix("/revisions"))
                .unwrap();
            (
                Method::POST,
                format!("/records/{id}/revisions"),
                Body::from(input.body.to_string()),
            )
        }
        ("PUT", path)
            if uri.query().is_none()
                && input.body.is_object()
                && path
                    .strip_prefix(TASKS_PREFIX)
                    .and_then(|rest| rest.strip_suffix("/usage"))
                    .is_some_and(valid_segment) =>
        {
            let id = path
                .strip_prefix(TASKS_PREFIX)
                .and_then(|rest| rest.strip_suffix("/usage"))
                .unwrap();
            (
                Method::PUT,
                format!("/tasks/{id}/usage"),
                Body::from(input.body.to_string()),
            )
        }
        _ => return error(404, "not_found"),
    };
    let Ok(mut request) = Request::builder()
        .method(method)
        .uri(target)
        .header(header::CONTENT_TYPE, "application/json")
        .body(body)
    else {
        return error(400, "invalid_input");
    };
    request
        .extensions_mut()
        .insert(VerifiedInsightAgent(principal));
    let Ok(response) = private_router_with_semantic(pool, SemanticRuntime::default())
        .oneshot(request)
        .await;
    let (parts, body) = response.into_parts();
    let Ok(bytes) = to_bytes(body, RESPONSE_LIMIT).await else {
        return error(500, "internal_error");
    };
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(body) => json!({"status":parts.status.as_u16(),"body":body}),
        Err(_) => error(500, "internal_error"),
    }
}

fn error(status: u16, code: &str) -> Value {
    json!({"status":status,"body":{"code":code}})
}
