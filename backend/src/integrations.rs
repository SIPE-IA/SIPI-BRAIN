use crate::config::{EXCHANGE_CONNECTION_LIMIT, EXCHANGE_TOTAL_LIMIT, ExchangeConfig, exchange_id};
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
