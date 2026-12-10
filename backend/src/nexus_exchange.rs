use crate::{
    integrations::{
        ManifestSigner, NexusExchangeDecisionInput, NexusProjectionBundle, ReceiptVerifier,
        RecipientReceipt, confirm_nexus_delivery, get_nexus_delivery, mark_nexus_awaiting_receipt,
        mark_nexus_indeterminate, prepare_nexus_projection,
    },
    models::{ApiError, ErrorCode, NexusDelivery},
};
use axum::{
    Json, Router,
    extract::{Path as RoutePath, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(1)
}

fn validate_local_abs_path(path: &Path) -> Result<(), String> {
    let raw = path.to_string_lossy();
    if !path.is_absolute() || raw.starts_with(r"\\") || raw.starts_with("//") {
        return Err("Nexus exchange key paths must be local absolute files.".into());
    }
    Ok(())
}

fn decode_hex_exact<const N: usize>(hex_str: &str) -> Result<[u8; N], String> {
    let clean = hex_str.trim();
    if clean.len() != N * 2 {
        return Err(format!("Expected {} hex characters.", N * 2));
    }
    let bytes = clean.as_bytes();
    let mut out = [0u8; N];
    for i in 0..N {
        let hi = hex_nibble(bytes[2 * i]).ok_or_else(|| "Invalid hex character.".to_owned())?;
        let lo = hex_nibble(bytes[2 * i + 1]).ok_or_else(|| "Invalid hex character.".to_owned())?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[derive(Clone)]
pub struct Ed25519ManifestSigner {
    issuer: String,
    signing_key: SigningKey,
}

impl Ed25519ManifestSigner {
    pub fn from_seed_hex(issuer: impl Into<String>, seed_hex: &str) -> Result<Self, String> {
        let seed = decode_hex_exact::<32>(seed_hex)?;
        Ok(Self {
            issuer: issuer.into(),
            signing_key: SigningKey::from_bytes(&seed),
        })
    }

    pub fn from_seed_file(issuer: impl Into<String>, path: &Path) -> Result<Self, String> {
        validate_local_abs_path(path)?;
        let raw = std::fs::read_to_string(path)
            .map_err(|_| "Cannot read manifest signing key file.".to_owned())?;
        Self::from_seed_hex(issuer, &raw)
    }

    pub fn verifying_key_hex(&self) -> String {
        encode_hex(self.signing_key.verifying_key().as_bytes())
    }
}

impl ManifestSigner for Ed25519ManifestSigner {
    fn issuer(&self) -> &str {
        &self.issuer
    }

    fn sign_manifest(&self, canonical_payload: &str) -> String {
        let sig = self.signing_key.sign(canonical_payload.as_bytes());
        encode_hex(&sig.to_bytes())
    }

    fn verify_manifest(&self, issuer: &str, canonical_payload: &str, signature: &str) -> bool {
        if issuer != self.issuer {
            return false;
        }
        let Ok(sig_bytes) = decode_hex_exact::<64>(signature) else {
            return false;
        };
        let sig = Signature::from_bytes(&sig_bytes);
        self.signing_key
            .verifying_key()
            .verify(canonical_payload.as_bytes(), &sig)
            .is_ok()
    }
}

#[derive(Clone, Default)]
pub struct Ed25519ReceiptVerifier {
    keys_by_issuer: HashMap<String, VerifyingKey>,
}

impl Ed25519ReceiptVerifier {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_public_key_hex(
        &mut self,
        issuer: impl Into<String>,
        pub_hex: &str,
    ) -> Result<(), String> {
        let raw = decode_hex_exact::<32>(pub_hex)?;
        let key = VerifyingKey::from_bytes(&raw)
            .map_err(|_| "Invalid Ed25519 recipient public key.".to_owned())?;
        self.keys_by_issuer.insert(issuer.into(), key);
        Ok(())
    }

    pub fn register_public_key_file(
        &mut self,
        issuer: impl Into<String>,
        path: &Path,
    ) -> Result<(), String> {
        validate_local_abs_path(path)?;
        let raw = std::fs::read_to_string(path)
            .map_err(|_| "Cannot read recipient public key file.".to_owned())?;
        self.register_public_key_hex(issuer, &raw)
    }
}

impl ReceiptVerifier for Ed25519ReceiptVerifier {
    fn verify_receipt(&self, receipt: &RecipientReceipt, canonical_payload: &str) -> bool {
        let Some(key) = self.keys_by_issuer.get(&receipt.issuer) else {
            return false;
        };
        let Ok(sig_bytes) = decode_hex_exact::<64>(&receipt.signature) else {
            return false;
        };
        let sig = Signature::from_bytes(&sig_bytes);
        key.verify(canonical_payload.as_bytes(), &sig).is_ok()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NexusExchangeConfigFile {
    issuer: String,
    audience: String,
    connector_token: String,
    manifest_signing_key_file: PathBuf,
    recipient_public_keys: HashMap<String, PathBuf>,
}

#[derive(Clone)]
pub struct NexusExchangeRuntime {
    pub signer: Arc<Ed25519ManifestSigner>,
    pub verifier: Arc<Ed25519ReceiptVerifier>,
    pub audience: String,
    connector_token: Arc<String>,
}

impl NexusExchangeRuntime {
    pub fn from_config_file(path: &Path) -> Result<Self, String> {
        validate_local_abs_path(path)?;
        let raw = std::fs::read_to_string(path)
            .map_err(|_| "Cannot read SIPI Nexus exchange configuration file.".to_owned())?;
        let cfg: NexusExchangeConfigFile = serde_json::from_str(&raw)
            .map_err(|_| "Invalid SIPI Nexus exchange configuration format.".to_owned())?;
        if cfg.issuer.trim().is_empty()
            || cfg.audience.trim().is_empty()
            || cfg.connector_token.trim().is_empty()
            || cfg.recipient_public_keys.is_empty()
        {
            return Err("SIPI Nexus exchange configuration has empty required fields.".into());
        }
        let signer = Ed25519ManifestSigner::from_seed_file(
            cfg.issuer.trim(),
            &cfg.manifest_signing_key_file,
        )?;
        let mut verifier = Ed25519ReceiptVerifier::new();
        for (issuer, key_path) in cfg.recipient_public_keys {
            if issuer.trim().is_empty() {
                return Err("Recipient issuer key name cannot be empty.".into());
            }
            verifier.register_public_key_file(issuer.trim(), &key_path)?;
        }
        Ok(Self {
            signer: Arc::new(signer),
            verifier: Arc::new(verifier),
            audience: cfg.audience.trim().to_owned(),
            connector_token: Arc::new(cfg.connector_token),
        })
    }

    pub fn verify_connector_bearer(&self, headers: &HeaderMap) -> Result<(), ApiError> {
        let raw = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or(ApiError(ErrorCode::Unauthenticated))?;
        let token = raw
            .strip_prefix("Bearer ")
            .ok_or(ApiError(ErrorCode::Unauthenticated))?;
        if !constant_time_eq(token.as_bytes(), self.connector_token.as_bytes()) {
            return Err(ApiError(ErrorCode::Unauthenticated));
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectionHttpInput {
    authenticated_requester: String,
    decision: NexusExchangeDecisionInput,
    #[serde(default = "default_true")]
    mark_awaiting_receipt: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize)]
struct ProjectionHttpResponse {
    bundle: NexusProjectionBundle,
    delivery: NexusDelivery,
}

/// Kinds and size of a contribution; the rules agents read and the validation share them.
pub const CONTRIBUTION_KINDS: [&str; 2] = ["decision", "note"];
pub const MAX_CONTRIBUTION_CHARS: usize = 4000;

pub(crate) fn router(pool: PgPool, runtime: NexusExchangeRuntime) -> Router {
    Router::new()
        .route("/memory-rules", get(memory_rules))
        .route("/contributions", post(create_contribution))
        .route("/projections", post(create_projection))
        .route("/receipts", post(submit_receipt))
        .route("/deliveries/{request_id}", get(query_delivery))
        .route(
            "/deliveries/{request_id}/indeterminate",
            post(mark_indeterminate),
        )
        .with_state((pool, runtime))
}

async fn memory_rules(
    State((_, runtime)): State<(PgPool, NexusExchangeRuntime)>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    runtime.verify_connector_bearer(&headers)?;
    Ok(Json(serde_json::json!({
        "saved": CONTRIBUTION_KINDS,
        "never_saved": ["conversation", "source_code", "secrets"],
        "max_text_chars": MAX_CONTRIBUTION_CHARS,
        "requires_rfd": true,
        "review_status_on_save": "unreviewed",
    })))
}

async fn create_contribution(
    State((pool, runtime)): State<(PgPool, NexusExchangeRuntime)>,
    headers: HeaderMap,
    payload: Result<Json<crate::models::ContributionInput>, JsonRejection>,
) -> Response {
    let result = async {
        runtime.verify_connector_bearer(&headers)?;
        let Json(input) = payload.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
        crate::services::save_contribution(&pool, input).await
    }
    .await;
    match result {
        Ok(stored) => (StatusCode::CREATED, Json(stored)).into_response(),
        // The connector contract uses 422 for a body that must not be retried as is.
        Err(error @ ApiError(ErrorCode::InvalidInput)) => {
            let mut response = error.into_response();
            *response.status_mut() = StatusCode::UNPROCESSABLE_ENTITY;
            response
        }
        Err(error) => error.into_response(),
    }
}

async fn create_projection(
    State((pool, runtime)): State<(PgPool, NexusExchangeRuntime)>,
    headers: HeaderMap,
    payload: Result<Json<ProjectionHttpInput>, JsonRejection>,
) -> Result<([(header::HeaderName, &'static str); 1], Json<ProjectionHttpResponse>), ApiError> {
    runtime.verify_connector_bearer(&headers)?;
    let Json(input) = payload.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let now = now_unix();
    let (bundle, mut delivery) = prepare_nexus_projection(
        &pool,
        &input.authenticated_requester,
        &input.decision,
        runtime.signer.as_ref(),
        now,
    )
    .await?;
    if input.mark_awaiting_receipt {
        delivery = mark_nexus_awaiting_receipt(&pool, &delivery.request_id, now).await?;
    }
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(ProjectionHttpResponse { bundle, delivery }),
    ))
}

async fn submit_receipt(
    State((pool, runtime)): State<(PgPool, NexusExchangeRuntime)>,
    payload: Result<Json<RecipientReceipt>, JsonRejection>,
) -> Result<([(header::HeaderName, &'static str); 1], Json<NexusDelivery>), ApiError> {
    let Json(receipt) = payload.map_err(|_| ApiError(ErrorCode::InvalidInput))?;
    let delivery = confirm_nexus_delivery(
        &pool,
        &receipt,
        runtime.verifier.as_ref(),
        &runtime.audience,
        now_unix(),
    )
    .await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(delivery)))
}

async fn query_delivery(
    State((pool, runtime)): State<(PgPool, NexusExchangeRuntime)>,
    headers: HeaderMap,
    RoutePath(request_id): RoutePath<String>,
) -> Result<([(header::HeaderName, &'static str); 1], Json<NexusDelivery>), ApiError> {
    runtime.verify_connector_bearer(&headers)?;
    let delivery = get_nexus_delivery(&pool, &request_id).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(delivery)))
}

async fn mark_indeterminate(
    State((pool, runtime)): State<(PgPool, NexusExchangeRuntime)>,
    headers: HeaderMap,
    RoutePath(request_id): RoutePath<String>,
) -> Result<([(header::HeaderName, &'static str); 1], Json<NexusDelivery>), ApiError> {
    runtime.verify_connector_bearer(&headers)?;
    let delivery = mark_nexus_indeterminate(&pool, &request_id, now_unix()).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(delivery)))
}
