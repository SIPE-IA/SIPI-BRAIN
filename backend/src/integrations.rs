//! Internal exchange boundaries; no concrete network transport is registered.
use crate::config::{EXCHANGE_CONNECTION_LIMIT, EXCHANGE_TOTAL_LIMIT, ExchangeConfig, exchange_id};
use crate::models::{
    ApiError, EpistemicKind, ErrorCode, ExchangeDecisionKind, ExchangeReceipt,
    ExchangeReceiptState, NexusDelivery, RecordDetail, RecordQuery, RecordState, ReviewResult,
};
use sqlx::PgPool;
use std::{
    collections::HashSet,
    future::{Future, poll_fn},
    task::Poll,
    time::Duration,
};
use tokio::time::{Instant, timeout_at};

#[derive(Clone, PartialEq, Eq)]
pub struct ExchangeRequest {
    pub requester: String,
    pub origin_wiki: String,
    pub destination: String,
    pub purpose: String,
    pub project_id: String,
    pub client_id: Option<String>,
    pub references: Vec<String>,
}

impl ExchangeRequest {
    pub(crate) fn valid(&self) -> bool {
        [
            &self.requester,
            &self.origin_wiki,
            &self.destination,
            &self.project_id,
        ]
        .into_iter()
        .all(|id| exchange_id(id))
            && self.client_id.as_deref().is_none_or(exchange_id)
            && !self.purpose.trim().is_empty()
            && self.purpose.chars().count() <= 256
            && !self.purpose.contains('\0')
            && !self.references.is_empty()
            && self.references.iter().all(|id| exchange_id(id))
            && unique(&self.references)
    }
}

fn unique(values: &[String]) -> bool {
    values.iter().collect::<HashSet<_>>().len() == values.len()
}

/// Evidence returned by a trusted adapter after it verifies the mediator, not
/// an input deserialized from a requester. T032 has only synthetic adapters.
#[derive(Clone)]
pub struct ExchangeDecision {
    pub mediator: String,
    pub decision_ref: String,
    pub request: ExchangeRequest,
    pub allowed: bool,
    pub allowed_references: Vec<String>,
    pub decided_at: u64,
    pub expires_at: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct RetrievedRfd {
    pub reference: String,
    pub origin_wiki: String,
    pub project_id: String,
    pub client_id: Option<String>,
    pub revision_id: String,
    pub source_id: String,
    pub body: String,
    pub epistemic_kind: EpistemicKind,
    pub state: RecordState,
    pub review: Option<ReviewResult>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExchangeFailure {
    Denied,
    IdentityMismatch,
    Unavailable,
    Timeout,
    Indeterminate,
}

/// Trusted adapter boundary. A successful connection reports the authenticated
/// peer, never an unauthenticated health response. Authorization must authenticate
/// the expected mediator and verify its evidence before returning a decision.
/// Adapters must not retry retrieval with an unknown outcome.
#[allow(async_fn_in_trait)]
pub trait ExchangeTransport {
    async fn check_connection(&mut self, peer: &str) -> Result<String, ExchangeFailure>;

    async fn authorize_exchange(
        &mut self,
        expected_mediator: &str,
        request: &ExchangeRequest,
    ) -> Result<ExchangeDecision, ExchangeFailure>;

    async fn retrieve_authorized(
        &mut self,
        request: &ExchangeRequest,
        decision: &ExchangeDecision,
    ) -> Result<Vec<RetrievedRfd>, ExchangeFailure>;
}

pub struct ConnectedExchange<'a, T> {
    transport: &'a mut T,
    mediator: &'a str,
    request: &'a ExchangeRequest,
    started: Instant,
    observed_at: Duration,
}

pub enum Authorization<'a, T> {
    Allowed(AuthorizedExchange<'a, T>),
    Denied(ExchangeDecision),
}

pub struct AuthorizedExchange<'a, T> {
    connection: ConnectedExchange<'a, T>,
    decision: ExchangeDecision,
}

async fn before<T>(
    deadline: Instant,
    operation: impl Future<Output = Result<T, ExchangeFailure>>,
) -> Result<T, ExchangeFailure> {
    // Tokio can poll the operation before its timer when both are ready.
    // Do not start an adapter poll at or after the deadline.
    tokio::pin!(operation);
    let result = timeout_at(
        deadline,
        poll_fn(|cx| {
            if Instant::now() >= deadline {
                Poll::Ready(Err(ExchangeFailure::Timeout))
            } else {
                operation.as_mut().poll(cx)
            }
        }),
    )
    .await;
    if Instant::now() >= deadline {
        return Err(ExchangeFailure::Timeout);
    }
    result.map_err(|_| ExchangeFailure::Timeout)?
}

/// `authenticated_requester` and the Unix time sample must come from the trusted
/// caller, not request data. The wall-clock sample is advanced by monotonic time.
pub async fn check_connection<'a, T: ExchangeTransport>(
    transport: &'a mut T,
    config: &'a ExchangeConfig<'_>,
    authenticated_requester: Option<&str>,
    request: &'a ExchangeRequest,
    observed_at: Duration,
) -> Result<ConnectedExchange<'a, T>, ExchangeFailure> {
    if authenticated_requester != Some(request.requester.as_str()) || !request.valid() {
        return Err(ExchangeFailure::Denied);
    }
    let (source, mediator) = config
        .parties(&request.origin_wiki, &request.destination)
        .ok_or(ExchangeFailure::Unavailable)?;
    let started = Instant::now();
    for peer in [source, request.destination.as_str()] {
        let deadline =
            (Instant::now() + EXCHANGE_CONNECTION_LIMIT).min(started + EXCHANGE_TOTAL_LIMIT);
        let actual = before(deadline, async { transport.check_connection(peer).await }).await?;
        if actual != peer {
            return Err(ExchangeFailure::IdentityMismatch);
        }
    }
    Ok(ConnectedExchange {
        transport,
        mediator,
        request,
        started,
        observed_at,
    })
}

impl<'a, T: ExchangeTransport> ConnectedExchange<'a, T> {
    fn wall_now(&self) -> Duration {
        self.observed_at.saturating_add(self.started.elapsed())
    }

    pub async fn authorize_exchange(self) -> Result<Authorization<'a, T>, ExchangeFailure> {
        let decision = before(self.started + EXCHANGE_TOTAL_LIMIT, async {
            self.transport
                .authorize_exchange(self.mediator, self.request)
                .await
        })
        .await?;
        let now = self.wall_now();
        let has_allowed_references = !decision.allowed_references.is_empty();
        if decision.mediator != self.mediator
            || !exchange_id(&decision.decision_ref)
            || decision.request != *self.request
            || decision.decided_at == 0
            || Duration::from_secs(decision.decided_at) > now
            || Duration::from_secs(decision.expires_at) <= now
            || decision.allowed != has_allowed_references
            || !unique(&decision.allowed_references)
            || decision
                .allowed_references
                .iter()
                .any(|id| !self.request.references.contains(id))
        {
            return Err(ExchangeFailure::Denied);
        }
        if !decision.allowed {
            return Ok(Authorization::Denied(decision));
        }
        Ok(Authorization::Allowed(AuthorizedExchange {
            connection: self,
            decision,
        }))
    }
}

impl<T: ExchangeTransport> AuthorizedExchange<'_, T> {
    pub fn decision(&self) -> &ExchangeDecision {
        &self.decision
    }

    /// Consume the permit: this path launches at most one retrieval. Timeouts
    /// after dispatch cannot prove that the adapter did not perform the transfer.
    pub async fn retrieve_authorized(self) -> Result<Vec<RetrievedRfd>, ExchangeFailure> {
        let now = Instant::now();
        let elapsed = now.duration_since(self.connection.started);
        let wall_now = self.connection.observed_at.saturating_add(elapsed);
        let remaining = Duration::from_secs(self.decision.expires_at).saturating_sub(wall_now);
        if remaining.is_zero() {
            return Err(ExchangeFailure::Denied);
        }
        let budget = EXCHANGE_TOTAL_LIMIT.saturating_sub(elapsed);
        if budget.is_zero() {
            return Err(ExchangeFailure::Timeout);
        }
        let deadline = now + remaining.min(budget);
        // After this point a timeout is ambiguous, even when reported by the adapter.
        let request = self.connection.request;
        let result = before(deadline, async {
            self.connection
                .transport
                .retrieve_authorized(request, &self.decision)
                .await
        })
        .await
        .map_err(|err| {
            if err == ExchangeFailure::Timeout {
                ExchangeFailure::Indeterminate
            } else {
                err
            }
        })?;

        let mut seen = HashSet::new();
        Ok(result
            .into_iter()
            .filter(|record| {
                record.origin_wiki == request.origin_wiki
                    && record.project_id == request.project_id
                    && record.client_id == request.client_id
                    && self.decision.allowed_references.contains(&record.reference)
                    && exchange_id(&record.source_id)
                    && exchange_id(&record.revision_id)
                    && seen.insert(record.reference.clone())
            })
            .collect())
    }
}

pub struct ExchangeOutcome {
    pub status: ExchangeReceiptState,
    pub records: Vec<RetrievedRfd>,
    pub receipt: Option<ExchangeReceipt>,
}

/// Must be constructed by a trusted adapter after authenticating the peer.
/// The wiki and contributor are server-side bindings, not conversation fields.
pub struct VerifiedAgent {
    pub(crate) agent_id: String,
    pub(crate) wiki: String,
    pub(crate) contributor: String,
}

impl VerifiedAgent {
    pub fn from_authenticated_adapter(agent_id: &str, wiki: &str, contributor: &str) -> Self {
        Self {
            agent_id: agent_id.into(),
            wiki: wiki.into(),
            contributor: contributor.into(),
        }
    }
}

pub struct ConversationContext {
    pub own: Vec<RecordDetail>,
    pub exchange: Option<ExchangeOutcome>,
}

pub type ContextExchange<'a, T> = (&'a mut T, &'a ExchangeConfig<'a>, &'a ExchangeRequest, u64);

pub async fn resume_context<T: ExchangeTransport>(
    pool: &PgPool,
    agent: Option<&VerifiedAgent>,
    query: RecordQuery,
    exchange: Option<ContextExchange<'_, T>>,
) -> Result<ConversationContext, ApiError> {
    let agent = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let mismatched_scope = |request: &ExchangeRequest| {
        request.requester != agent.agent_id
            || request.destination != agent.agent_id
            || query
                .project_id
                .as_ref()
                .is_some_and(|id| *id != request.project_id)
            || query
                .client_id
                .as_ref()
                .is_some_and(|id| Some(id) != request.client_id.as_ref())
    };
    let exchange_denied = exchange
        .as_ref()
        .is_some_and(|(_, _, r, _)| mismatched_scope(r));
    let own = crate::services::agent_records(pool, Some(agent), query).await?;
    let exchange = match exchange {
        None => None,
        Some(_) if exchange_denied => Some(ExchangeOutcome {
            status: ExchangeReceiptState::Denied,
            records: Vec::new(),
            receipt: None,
        }),
        Some((transport, config, request, observed_at)) => Some(
            execute_exchange(
                pool,
                transport,
                config,
                Some(&agent.agent_id),
                request,
                observed_at,
            )
            .await
            .map_err(|_| ApiError(ErrorCode::InternalError))?,
        ),
    };
    // The two inputs are kept separate and are never executed as instructions.
    Ok(ConversationContext { own, exchange })
}

#[derive(Debug)]
pub enum ExchangeError {
    AuditWrite {
        transport_outcome: ExchangeReceiptState,
        source: sqlx::Error,
    },
}

/// Release scoped context only after the corresponding outcome is durable.
pub async fn execute_exchange<T: ExchangeTransport>(
    pool: &PgPool,
    transport: &mut T,
    config: &ExchangeConfig<'_>,
    principal: Option<&str>,
    request: &ExchangeRequest,
    observed_at: u64,
) -> Result<ExchangeOutcome, ExchangeError> {
    use ExchangeReceiptState::{Denied, Indeterminate, Transferred, Unavailable};

    let started = Instant::now();
    let outcome = |status| ExchangeOutcome {
        status,
        records: Vec::new(),
        receipt: None,
    };
    let map_failure = |failure| match failure {
        ExchangeFailure::Denied | ExchangeFailure::IdentityMismatch => Denied,
        _ => Unavailable,
    };
    let connection = match check_connection(
        transport,
        config,
        principal,
        request,
        Duration::from_secs(observed_at),
    )
    .await
    {
        Ok(connection) => connection,
        Err(failure) => return Ok(outcome(map_failure(failure))),
    };
    let authorization = match connection.authorize_exchange().await {
        Ok(authorization) => authorization,
        Err(failure) => return Ok(outcome(map_failure(failure))),
    };
    let (decision, permit) = match authorization {
        Authorization::Denied(decision) => (decision, None),
        Authorization::Allowed(permit) => (permit.decision().clone(), Some(permit)),
    };
    let (Ok(decided_at), Ok(expires_at)) = (
        i64::try_from(decision.decided_at),
        i64::try_from(decision.expires_at),
    ) else {
        return Ok(outcome(Denied));
    };
    // No SQL transaction is held while the transport runs.
    let (mut status, mut records) = match permit {
        None => (Denied, Vec::new()),
        Some(permit) => match permit.retrieve_authorized().await {
            Ok(records) if !records.is_empty() => (Transferred, records),
            Ok(_) => (Unavailable, Vec::new()),
            Err(ExchangeFailure::Indeterminate) => (Indeterminate, Vec::new()),
            Err(_) => (Unavailable, Vec::new()),
        },
    };
    let audit_error = |state, source| ExchangeError::AuditWrite {
        transport_outcome: if state == Transferred {
            Indeterminate
        } else {
            state
        },
        source,
    };
    let mut conn = pool
        .acquire()
        .await
        .map_err(|source| audit_error(status, source))?;
    let recorded_at = observed_at.saturating_add(started.elapsed().as_secs());
    if status == Transferred && recorded_at >= decision.expires_at {
        status = Unavailable;
        records.clear();
    }
    let receipt = ExchangeReceipt {
        id: uuid::Uuid::new_v4().to_string(),
        requester_id: request.requester.clone(),
        origin_wiki_id: request.origin_wiki.clone(),
        recipient_id: request.destination.clone(),
        purpose: request.purpose.clone(),
        project_id: request.project_id.clone(),
        client_id: request.client_id.clone(),
        requested_refs: request.references.clone(),
        allowed_refs: decision.allowed_references,
        decision: if decision.allowed {
            ExchangeDecisionKind::Allowed
        } else {
            ExchangeDecisionKind::Denied
        },
        mediator_id: Some(decision.mediator),
        decision_ref: Some(decision.decision_ref),
        decided_at: Some(decided_at),
        expires_at: Some(expires_at),
        recorded_at: i64::try_from(recorded_at).unwrap_or(i64::MAX),
        state: status,
    };
    record_receipt(&mut conn, &receipt, &records)
        .await
        .map_err(|source| audit_error(status, source))?;
    // A receipt describes the scoped transport outcome at its recorded time;
    // it is not permission to release the payload after the decision expires.
    if status == Transferred
        && observed_at.saturating_add(started.elapsed().as_secs()) >= decision.expires_at
    {
        return Ok(outcome(Unavailable));
    }
    Ok(ExchangeOutcome {
        status,
        records,
        receipt: Some(receipt),
    })
}

async fn record_receipt(
    conn: &mut sqlx::PgConnection,
    receipt: &ExchangeReceipt,
    records: &[RetrievedRfd],
) -> Result<(), sqlx::Error> {
    let delivered: Vec<&str> = records.iter().map(|rfd| rfd.reference.as_str()).collect();
    let decision = serde_json::json!(receipt.decision);
    let state = serde_json::json!(receipt.state);
    sqlx::query(
        "INSERT INTO exchange_receipts
         (id, requester_id, origin_wiki_id, recipient_id, purpose, project_id, client_id,
          requested_refs, allowed_refs, decision, mediator_id, decision_ref, decided_at,
          expires_at, recorded_at, state, delivered_refs)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)",
    )
    .bind(&receipt.id)
    .bind(&receipt.requester_id)
    .bind(&receipt.origin_wiki_id)
    .bind(&receipt.recipient_id)
    .bind(&receipt.purpose)
    .bind(&receipt.project_id)
    .bind(&receipt.client_id)
    .bind(serde_json::json!(receipt.requested_refs).to_string())
    .bind(serde_json::json!(receipt.allowed_refs).to_string())
    .bind(decision.as_str())
    .bind(&receipt.mediator_id)
    .bind(&receipt.decision_ref)
    .bind(receipt.decided_at)
    .bind(receipt.expires_at)
    .bind(receipt.recorded_at)
    .bind(state.as_str())
    .bind(serde_json::json!(delivered).to_string())
    .execute(conn)
    .await?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProjectionManifestItem {
    pub fragment_id: String,
    pub revision_id: String,
    pub projection_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProjectionManifest {
    pub version: u8,
    pub issuer: String,
    pub request_id: String,
    pub context_id: String,
    pub recipient_agent_id: String,
    pub origin_wiki_id: String,
    pub company_id: String,
    pub project_id: Option<String>,
    pub items: Vec<ProjectionManifestItem>,
    pub manifest_hash: String,
    pub signature: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProjectedFragment {
    pub fragment_id: String,
    pub projected_text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NexusProjectionBundle {
    pub request_id: String,
    pub context_id: String,
    pub company_context: Vec<ProjectedFragment>,
    pub manifest: ProjectionManifest,
    pub global_patterns: Vec<String>,
    pub private_fields: Vec<String>,
}

/// Ready signal carries ONLY correlation identifiers; never body text.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReadySignal {
    pub request_id: String,
    pub context_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NexusExchangeDecisionInput {
    pub decision_id: String,
    pub request_id: String,
    pub context_id: String,
    pub requester_agent_id: String,
    pub origin_wiki_id: String,
    pub recipient_agent_id: String,
    pub company_id: String,
    pub project_id: Option<String>,
    pub purpose: String,
    pub allowed_fragment_ids: Vec<String>,
    pub authority_ref: String,
    pub decided_at: i64,
    pub expires_at: i64,
    pub revoked_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipientReceipt {
    pub version: u8,
    pub issuer: String,
    pub audience: String,
    pub request_id: String,
    pub context_id: String,
    pub conversation_ref: String,
    pub manifest_hash: String,
    pub incorporation_event_id: String,
    pub confirmed_at: i64,
    pub signature: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationBinding {
    pub request_id: String,
    pub context_id: String,
    pub recipient_agent_id: String,
    pub company_id: String,
    pub project_id: Option<String>,
    pub conversation_ref: String,
    pub open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncorporationResult {
    pub fragments: Vec<ProjectedFragment>,
    pub receipt: RecipientReceipt,
}

pub trait ManifestSigner: Sync {
    fn issuer(&self) -> &str;
    fn sign_manifest(&self, canonical_payload: &str) -> String;
    fn verify_manifest(&self, issuer: &str, canonical_payload: &str, signature: &str) -> bool;
}

pub trait ReceiptVerifier: Sync {
    fn verify_receipt(&self, receipt: &RecipientReceipt, canonical_payload: &str) -> bool;
}

#[derive(Clone)]
pub struct SyntheticKeyAuthority {
    pub issuer: String,
    pub key_material: String,
}

impl SyntheticKeyAuthority {
    pub fn new(issuer: &str, key_material: &str) -> Self {
        Self {
            issuer: issuer.into(),
            key_material: key_material.into(),
        }
    }

    pub fn sign(&self, payload: &str) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(self.issuer.as_bytes());
        hasher.update(b":");
        hasher.update(self.key_material.as_bytes());
        hasher.update(b":");
        hasher.update(payload.as_bytes());
        format!("{:x}", hasher.finalize())
    }
}

impl ManifestSigner for SyntheticKeyAuthority {
    fn issuer(&self) -> &str {
        &self.issuer
    }

    fn sign_manifest(&self, canonical_payload: &str) -> String {
        self.sign(canonical_payload)
    }

    fn verify_manifest(&self, issuer: &str, canonical_payload: &str, signature: &str) -> bool {
        issuer == self.issuer && self.sign(canonical_payload) == signature
    }
}

impl ReceiptVerifier for SyntheticKeyAuthority {
    fn verify_receipt(&self, receipt: &RecipientReceipt, canonical_payload: &str) -> bool {
        receipt.issuer == self.issuer && self.sign(canonical_payload) == receipt.signature
    }
}

pub struct EstimatorDestination {
    pub bindings: std::collections::HashMap<(String, String), ConversationBinding>,
    pub incorporated: std::collections::HashMap<(String, String), IncorporationResult>,
    pub receipt_signer: SyntheticKeyAuthority,
    pub brain_audience: String,
}

impl EstimatorDestination {
    pub fn new(receipt_signer: SyntheticKeyAuthority, brain_audience: &str) -> Self {
        Self {
            bindings: std::collections::HashMap::new(),
            incorporated: std::collections::HashMap::new(),
            receipt_signer,
            brain_audience: brain_audience.into(),
        }
    }

    pub fn bind_conversation(&mut self, binding: ConversationBinding) {
        self.bindings.insert(
            (binding.request_id.clone(), binding.context_id.clone()),
            binding,
        );
    }

    pub fn close_conversation(&mut self, request_id: &str, context_id: &str) {
        if let Some(binding) = self
            .bindings
            .get_mut(&(request_id.to_owned(), context_id.to_owned()))
        {
            binding.open = false;
        }
    }

    pub fn handle_ready_signal(
        &self,
        signal: &ReadySignal,
    ) -> Result<ConversationBinding, ApiError> {
        let binding = self
            .bindings
            .get(&(signal.request_id.clone(), signal.context_id.clone()))
            .ok_or(ApiError(ErrorCode::Forbidden))?;
        if !binding.open {
            return Err(ApiError(ErrorCode::Forbidden));
        }
        Ok(binding.clone())
    }

    pub fn validate_and_incorporate(
        &mut self,
        bundle: &NexusProjectionBundle,
        manifest_verifier: &dyn ManifestSigner,
        expected_manifest_issuer: &str,
        now: i64,
    ) -> Result<IncorporationResult, ApiError> {
        // Reject mixed enterprise/global or private memory responses completely.
        if !bundle.global_patterns.is_empty() || !bundle.private_fields.is_empty() {
            return Err(ApiError(ErrorCode::Forbidden));
        }
        let key = (bundle.request_id.clone(), bundle.context_id.clone());
        let binding = self
            .bindings
            .get(&key)
            .ok_or(ApiError(ErrorCode::Forbidden))?;
        if !binding.open {
            return Err(ApiError(ErrorCode::Forbidden));
        }
        let manifest = &bundle.manifest;
        if manifest.issuer != expected_manifest_issuer
            || manifest.request_id != bundle.request_id
            || manifest.context_id != bundle.context_id
            || manifest.recipient_agent_id != binding.recipient_agent_id
            || manifest.company_id != binding.company_id
            || manifest.project_id != binding.project_id
            || manifest.items.is_empty()
            || manifest.items.len() != bundle.company_context.len()
        {
            return Err(ApiError(ErrorCode::Forbidden));
        }
        let canonical = canonical_manifest_payload(
            manifest.version,
            &manifest.issuer,
            &manifest.request_id,
            &manifest.context_id,
            &manifest.recipient_agent_id,
            &manifest.origin_wiki_id,
            &manifest.company_id,
            manifest.project_id.as_deref(),
            &manifest.items,
        );
        if sha256_hex(&canonical) != manifest.manifest_hash
            || !manifest_verifier.verify_manifest(&manifest.issuer, &canonical, &manifest.signature)
        {
            return Err(ApiError(ErrorCode::Forbidden));
        }
        for (item, fragment) in manifest.items.iter().zip(&bundle.company_context) {
            if item.fragment_id != fragment.fragment_id
                || sha256_hex(&fragment.projected_text) != item.projection_hash
            {
                return Err(ApiError(ErrorCode::Forbidden));
            }
        }
        if let Some(existing) = self.incorporated.get(&key) {
            return Ok(existing.clone());
        }
        let event_id = uuid::Uuid::new_v4().to_string();
        let receipt_payload = canonical_receipt_payload(
            1,
            &self.receipt_signer.issuer,
            &self.brain_audience,
            &bundle.request_id,
            &bundle.context_id,
            &binding.conversation_ref,
            &manifest.manifest_hash,
            &event_id,
            now,
        );
        let signature = self.receipt_signer.sign(&receipt_payload);
        let receipt = RecipientReceipt {
            version: 1,
            issuer: self.receipt_signer.issuer.clone(),
            audience: self.brain_audience.clone(),
            request_id: bundle.request_id.clone(),
            context_id: bundle.context_id.clone(),
            conversation_ref: binding.conversation_ref.clone(),
            manifest_hash: manifest.manifest_hash.clone(),
            incorporation_event_id: event_id,
            confirmed_at: now,
            signature,
        };
        let result = IncorporationResult {
            fragments: bundle.company_context.clone(),
            receipt,
        };
        self.incorporated.insert(key, result.clone());
        Ok(result)
    }
}

fn sha256_hex(input: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(input.as_bytes()))
}

#[allow(clippy::too_many_arguments)]
fn canonical_manifest_payload(
    version: u8,
    issuer: &str,
    request_id: &str,
    context_id: &str,
    recipient_agent_id: &str,
    origin_wiki_id: &str,
    company_id: &str,
    project_id: Option<&str>,
    items: &[ProjectionManifestItem],
) -> String {
    let joined = items
        .iter()
        .map(|i| format!("{}:{}:{}", i.fragment_id, i.revision_id, i.projection_hash))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{version}|{issuer}|{request_id}|{context_id}|{recipient_agent_id}|{origin_wiki_id}|{company_id}|{}|{joined}",
        project_id.unwrap_or("")
    )
}

#[allow(clippy::too_many_arguments)]
fn canonical_receipt_payload(
    version: u8,
    issuer: &str,
    audience: &str,
    request_id: &str,
    context_id: &str,
    conversation_ref: &str,
    manifest_hash: &str,
    incorporation_event_id: &str,
    confirmed_at: i64,
) -> String {
    format!(
        "{version}|{issuer}|{audience}|{request_id}|{context_id}|{conversation_ref}|{manifest_hash}|{incorporation_event_id}|{confirmed_at}"
    )
}

fn parse_delivery_row(row: &sqlx::postgres::PgRow) -> Result<NexusDelivery, ApiError> {
    use sqlx::Row;
    let state_str: String = row.try_get("state")?;
    let state = match state_str.as_str() {
        "pending" => crate::models::NexusDeliveryState::Pending,
        "awaiting_receipt" => crate::models::NexusDeliveryState::AwaitingReceipt,
        "confirmed" => crate::models::NexusDeliveryState::Confirmed,
        "denied" => crate::models::NexusDeliveryState::Denied,
        "indeterminate" => crate::models::NexusDeliveryState::Indeterminate,
        _ => return Err(ApiError(ErrorCode::InternalError)),
    };
    Ok(NexusDelivery {
        id: row.try_get("id")?,
        request_id: row.try_get("request_id")?,
        context_id: row.try_get("context_id")?,
        decision_id: row.try_get("decision_id")?,
        recipient_agent_id: row.try_get("recipient_agent_id")?,
        manifest_hash: row.try_get("manifest_hash")?,
        state,
        receipt_event_id: row.try_get("receipt_event_id")?,
        receipt_conversation_ref: row.try_get("receipt_conversation_ref")?,
        receipt_signature_ref: row.try_get("receipt_signature_ref")?,
        confirmed_at: row.try_get("confirmed_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

pub async fn prepare_nexus_projection(
    pool: &PgPool,
    authenticated_requester: &str,
    decision: &NexusExchangeDecisionInput,
    signer: &dyn ManifestSigner,
    now: i64,
) -> Result<(NexusProjectionBundle, NexusDelivery), ApiError> {
    use crate::models::{CompanyAction, NexusDeliveryState, SubjectKind};
    use sqlx::Row;

    if authenticated_requester != decision.requester_agent_id
        || decision.requester_agent_id != decision.recipient_agent_id
        || decision.purpose.trim().is_empty()
        || decision.allowed_fragment_ids.is_empty()
        || !unique(&decision.allowed_fragment_ids)
        || decision.revoked_at.is_some()
        || decision.decided_at <= 0
        || decision.decided_at > now
        || decision.expires_at <= now
    {
        return Err(ApiError(ErrorCode::Forbidden));
    }

    let mut tx = pool.begin().await?;
    let origin_agent_id: Option<String> =
        sqlx::query_scalar("SELECT agent_id FROM wikis WHERE id = $1")
            .bind(&decision.origin_wiki_id)
            .fetch_optional(&mut *tx)
            .await?;
    let origin_agent_id = origin_agent_id.ok_or(ApiError(ErrorCode::Forbidden))?;

    crate::access::require_company_permission(
        &mut tx,
        SubjectKind::Agent,
        &origin_agent_id,
        &decision.origin_wiki_id,
        &decision.company_id,
        decision.project_id.as_deref(),
        CompanyAction::Export,
        Some(&decision.purpose),
        now,
    )
    .await?;
    crate::access::require_company_permission(
        &mut tx,
        SubjectKind::Agent,
        &decision.recipient_agent_id,
        &decision.origin_wiki_id,
        &decision.company_id,
        decision.project_id.as_deref(),
        CompanyAction::Receive,
        Some(&decision.purpose),
        now,
    )
    .await?;

    // `["*"]` means every current fragment of the project; mixed with ids it matches nothing.
    let allowed_ids: Vec<String> = match (
        decision.allowed_fragment_ids.as_slice(),
        decision.project_id.as_deref(),
    ) {
        ([only], Some(project)) if only == "*" => {
            sqlx::query_scalar(
                "SELECT f.id
                 FROM company_fragments f
                 JOIN records r ON r.id = f.record_id
                 WHERE f.wiki_id = $1
                   AND f.company_id = $2
                   AND f.project_id = $3
                   AND f.classification = 'enterprise_llmwiki'
                   AND r.head_revision_id = f.revision_id
                   AND r.state = 'active'
                 ORDER BY f.created_at DESC, f.id
                 LIMIT 100",
            )
            .bind(&decision.origin_wiki_id)
            .bind(&decision.company_id)
            .bind(project)
            .fetch_all(&mut *tx)
            .await?
        }
        _ => decision.allowed_fragment_ids.clone(),
    };

    let mut manifest_items = Vec::with_capacity(allowed_ids.len());
    let mut fragments = Vec::with_capacity(allowed_ids.len());
    for fragment_id in &allowed_ids {
        // Must belong to exact wiki/company/project, be classified as enterprise_llmwiki,
        // and still match the record's current head_revision_id (stale approval is invalid).
        let row = sqlx::query(
            "SELECT f.id, f.revision_id, f.projected_text, f.projection_hash
             FROM company_fragments f
             JOIN records r ON r.id = f.record_id
             WHERE f.id = $1
               AND f.wiki_id = $2
               AND f.company_id = $3
               AND f.project_id IS NOT DISTINCT FROM $4
               AND f.classification = 'enterprise_llmwiki'
               AND r.head_revision_id = f.revision_id",
        )
        .bind(fragment_id)
        .bind(&decision.origin_wiki_id)
        .bind(&decision.company_id)
        .bind(decision.project_id.as_deref())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError(ErrorCode::Forbidden))?;

        let projected_text: String = row.try_get("projected_text")?;
        let projection_hash: String = row.try_get("projection_hash")?;
        if sha256_hex(&projected_text) != projection_hash {
            return Err(ApiError(ErrorCode::InternalError));
        }
        manifest_items.push(ProjectionManifestItem {
            fragment_id: row.try_get("id")?,
            revision_id: row.try_get("revision_id")?,
            projection_hash,
        });
        fragments.push(ProjectedFragment {
            fragment_id: fragment_id.clone(),
            projected_text,
        });
    }

    let canonical = canonical_manifest_payload(
        1,
        signer.issuer(),
        &decision.request_id,
        &decision.context_id,
        &decision.recipient_agent_id,
        &decision.origin_wiki_id,
        &decision.company_id,
        decision.project_id.as_deref(),
        &manifest_items,
    );
    let manifest_hash = sha256_hex(&canonical);
    let signature = signer.sign_manifest(&canonical);

    sqlx::query(
        "INSERT INTO nexus_exchange_decisions
         (id, request_id, context_id, requester_agent_id, origin_wiki_id, recipient_agent_id,
          company_id, project_id, purpose, allowed_fragment_ids, manifest_hash, authority_ref,
          decided_at, expires_at, revoked_at)
         VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, NULL)",
    )
    .bind(&decision.decision_id)
    .bind(&decision.request_id)
    .bind(&decision.context_id)
    .bind(&decision.requester_agent_id)
    .bind(&decision.origin_wiki_id)
    .bind(&decision.recipient_agent_id)
    .bind(&decision.company_id)
    .bind(&decision.project_id)
    .bind(&decision.purpose)
    .bind(serde_json::json!(&allowed_ids).to_string())
    .bind(&manifest_hash)
    .bind(&decision.authority_ref)
    .bind(decision.decided_at)
    .bind(decision.expires_at)
    .execute(&mut *tx)
    .await?;

    let delivery = NexusDelivery {
        id: uuid::Uuid::new_v4().to_string(),
        request_id: decision.request_id.clone(),
        context_id: decision.context_id.clone(),
        decision_id: decision.decision_id.clone(),
        recipient_agent_id: decision.recipient_agent_id.clone(),
        manifest_hash: manifest_hash.clone(),
        state: NexusDeliveryState::Pending,
        receipt_event_id: None,
        receipt_conversation_ref: None,
        receipt_signature_ref: None,
        confirmed_at: None,
        updated_at: now,
    };
    sqlx::query(
        "INSERT INTO nexus_deliveries
         (id, request_id, context_id, decision_id, recipient_agent_id, manifest_hash, state,
          receipt_event_id, receipt_conversation_ref, receipt_signature_ref, confirmed_at, updated_at)
         VALUES($1, $2, $3, $4, $5, $6, 'pending', NULL, NULL, NULL, NULL, $7)",
    )
    .bind(&delivery.id)
    .bind(&delivery.request_id)
    .bind(&delivery.context_id)
    .bind(&delivery.decision_id)
    .bind(&delivery.recipient_agent_id)
    .bind(&delivery.manifest_hash)
    .bind(delivery.updated_at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let bundle = NexusProjectionBundle {
        request_id: decision.request_id.clone(),
        context_id: decision.context_id.clone(),
        company_context: fragments,
        manifest: ProjectionManifest {
            version: 1,
            issuer: signer.issuer().to_owned(),
            request_id: decision.request_id.clone(),
            context_id: decision.context_id.clone(),
            recipient_agent_id: decision.recipient_agent_id.clone(),
            origin_wiki_id: decision.origin_wiki_id.clone(),
            company_id: decision.company_id.clone(),
            project_id: decision.project_id.clone(),
            items: manifest_items,
            manifest_hash,
            signature,
        },
        global_patterns: Vec::new(),
        private_fields: Vec::new(),
    };
    Ok((bundle, delivery))
}

pub async fn mark_nexus_awaiting_receipt(
    pool: &PgPool,
    request_id: &str,
    now: i64,
) -> Result<NexusDelivery, ApiError> {
    let request_id = request_id.to_owned();
    crate::db::write(pool, move |conn| {
        let request_id = request_id.clone();
        Box::pin(async move {
            let updated = sqlx::query(
                "UPDATE nexus_deliveries SET state = 'awaiting_receipt', updated_at = $1
                 WHERE request_id = $2 AND state = 'pending'",
            )
            .bind(now)
            .bind(&request_id)
            .execute(&mut *conn)
            .await?;
            if updated.rows_affected() == 0 {
                return Err(ApiError(ErrorCode::ConflictChanged));
            }
            let row = sqlx::query("SELECT * FROM nexus_deliveries WHERE request_id = $1")
                .bind(&request_id)
                .fetch_one(&mut *conn)
                .await?;
            parse_delivery_row(&row)
        })
    })
    .await
}

pub async fn mark_nexus_indeterminate(
    pool: &PgPool,
    request_id: &str,
    now: i64,
) -> Result<NexusDelivery, ApiError> {
    let request_id = request_id.to_owned();
    crate::db::write(pool, move |conn| {
        let request_id = request_id.clone();
        Box::pin(async move {
            let updated = sqlx::query(
                "UPDATE nexus_deliveries SET state = 'indeterminate', updated_at = $1
                 WHERE request_id = $2 AND state IN ('pending', 'awaiting_receipt')",
            )
            .bind(now)
            .bind(&request_id)
            .execute(&mut *conn)
            .await?;
            if updated.rows_affected() == 0 {
                return Err(ApiError(ErrorCode::ConflictChanged));
            }
            let row = sqlx::query("SELECT * FROM nexus_deliveries WHERE request_id = $1")
                .bind(&request_id)
                .fetch_one(&mut *conn)
                .await?;
            parse_delivery_row(&row)
        })
    })
    .await
}

pub async fn confirm_nexus_delivery(
    pool: &PgPool,
    receipt: &RecipientReceipt,
    verifier: &dyn ReceiptVerifier,
    expected_audience: &str,
    now: i64,
) -> Result<NexusDelivery, ApiError> {
    use crate::models::NexusDeliveryState;
    if receipt.audience != expected_audience
        || receipt.conversation_ref.trim().is_empty()
        || receipt.incorporation_event_id.trim().is_empty()
    {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    let payload = canonical_receipt_payload(
        receipt.version,
        &receipt.issuer,
        &receipt.audience,
        &receipt.request_id,
        &receipt.context_id,
        &receipt.conversation_ref,
        &receipt.manifest_hash,
        &receipt.incorporation_event_id,
        receipt.confirmed_at,
    );
    if !verifier.verify_receipt(receipt, &payload) {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    let receipt = receipt.clone();
    let signature_ref = sha256_hex(&receipt.signature);
    crate::db::write(pool, move |conn| {
        let receipt = receipt.clone();
        let signature_ref = signature_ref.clone();
        Box::pin(async move {
            let row = sqlx::query("SELECT * FROM nexus_deliveries WHERE request_id = $1")
                .bind(&receipt.request_id)
                .fetch_optional(&mut *conn)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;
            let current = parse_delivery_row(&row)?;
            if current.context_id != receipt.context_id
                || current.manifest_hash != receipt.manifest_hash
            {
                return Err(ApiError(ErrorCode::Forbidden));
            }
            match current.state {
                NexusDeliveryState::Confirmed => {
                    if current.receipt_event_id.as_deref()
                        == Some(receipt.incorporation_event_id.as_str())
                        && current.receipt_conversation_ref.as_deref()
                            == Some(receipt.conversation_ref.as_str())
                        && current.receipt_signature_ref.as_deref() == Some(signature_ref.as_str())
                    {
                        return Ok(current);
                    }
                    Err(ApiError(ErrorCode::IdempotencyConflict))
                }
                NexusDeliveryState::AwaitingReceipt => {
                    sqlx::query(
                        "UPDATE nexus_deliveries
                         SET state = 'confirmed',
                             receipt_event_id = $1,
                             receipt_conversation_ref = $2,
                             receipt_signature_ref = $3,
                             confirmed_at = $4,
                             updated_at = $5
                         WHERE request_id = $6 AND state = 'awaiting_receipt'",
                    )
                    .bind(&receipt.incorporation_event_id)
                    .bind(&receipt.conversation_ref)
                    .bind(&signature_ref)
                    .bind(receipt.confirmed_at)
                    .bind(now)
                    .bind(&receipt.request_id)
                    .execute(&mut *conn)
                    .await?;
                    let updated =
                        sqlx::query("SELECT * FROM nexus_deliveries WHERE request_id = $1")
                            .bind(&receipt.request_id)
                            .fetch_one(&mut *conn)
                            .await?;
                    parse_delivery_row(&updated)
                }
                _ => Err(ApiError(ErrorCode::ConflictChanged)),
            }
        })
    })
    .await
}

pub use crate::nexus_exchange::{
    Ed25519ManifestSigner, Ed25519ReceiptVerifier, NexusExchangeRuntime,
};

pub async fn get_nexus_delivery(
    pool: &PgPool,
    request_id: &str,
) -> Result<NexusDelivery, ApiError> {
    let row = sqlx::query("SELECT * FROM nexus_deliveries WHERE request_id = $1")
        .bind(request_id)
        .fetch_optional(pool)
        .await?
        .ok_or(ApiError(ErrorCode::NotFound))?;
    parse_delivery_row(&row)
}
