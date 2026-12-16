//! Spec 017: Brain serves memory only while the configured SIPI Nexus answers its health check.

use std::{
    sync::{Arc, RwLock},
    time::Duration,
};

use serde::Serialize;
use sqlx::PgPool;
use tokio::time::Instant;

use crate::{
    db,
    models::{ApiError, ErrorCode},
};

/// A Nexus that keeps failing for longer than this blocks Brain.
pub const TOLERANCE: Duration = Duration::from_secs(10);
const CHECK_EVERY: Duration = Duration::from_secs(5);
const CHECK_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    NotConfigured,
    Unreachable,
    Connected,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::NotConfigured => "not_configured",
            Status::Unreachable => "unreachable",
            Status::Connected => "connected",
        }
    }

    fn parse(value: &str) -> Self {
        match value {
            "connected" => Status::Connected,
            "unreachable" => Status::Unreachable,
            _ => Status::NotConfigured,
        }
    }
}

#[derive(Clone, Debug)]
struct Snapshot {
    url: Option<String>,
    status: Status,
    last_checked_at: Option<String>,
    last_error: Option<String>,
    failing_since: Option<Instant>,
}

/// Shared in-memory view of the Nexus connection; the database row is its durable copy.
#[derive(Clone)]
pub struct NexusGate {
    inner: Arc<RwLock<Snapshot>>,
    always_connected: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConnectionView {
    pub url: Option<String>,
    pub status: Status,
    pub last_checked_at: Option<String>,
    pub last_error: Option<String>,
    pub blocked: bool,
}

impl NexusGate {
    /// Gate that never blocks. Only the test constructors in `api.rs` use it; `serve` loads the real one.
    pub fn always_connected() -> Self {
        let mut gate = Self::new(Snapshot {
            url: None,
            status: Status::Connected,
            last_checked_at: None,
            last_error: None,
            failing_since: None,
        });
        gate.always_connected = true;
        gate
    }

    fn new(snapshot: Snapshot) -> Self {
        Self { inner: Arc::new(RwLock::new(snapshot)), always_connected: false }
    }

    /// Restores the saved URL; a saved `connected` stays unproven until the first check.
    pub async fn load(pool: &PgPool) -> Result<Self, ApiError> {
        let row: (Option<String>, String, Option<String>, Option<String>) = sqlx::query_as(
            "SELECT url, status, last_checked_at, last_error FROM nexus_connection WHERE id = 1",
        )
        .fetch_one(pool)
        .await
        .map_err(|_| ApiError(ErrorCode::InternalError))?;
        let status = match (Status::parse(&row.1), &row.0) {
            (Status::NotConfigured, _) | (_, None) => Status::NotConfigured,
            _ => Status::Unreachable,
        };
        Ok(Self::new(Snapshot {
            url: row.0,
            status,
            last_checked_at: row.2,
            last_error: row.3,
            failing_since: None,
        }))
    }

    pub fn is_connected(&self) -> bool {
        self.always_connected || self.read().status == Status::Connected
    }

    pub fn view(&self, include_url: bool) -> ConnectionView {
        let s = self.read();
        ConnectionView {
            url: if include_url { s.url.clone() } else { None },
            status: s.status,
            last_checked_at: s.last_checked_at.clone(),
            last_error: s.last_error.clone(),
            blocked: !(self.always_connected || s.status == Status::Connected),
        }
    }

    pub fn url(&self) -> Option<String> {
        self.read().url.clone()
    }

    fn read(&self) -> Snapshot {
        self.inner.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn write(&self, f: impl FnOnce(&mut Snapshot)) {
        f(&mut self.inner.write().unwrap_or_else(|e| e.into_inner()));
    }

    /// Stores a checked URL (or clears it), records the event, and checks it right away.
    pub async fn set_url(
        &self,
        pool: &PgPool,
        actor_id: &str,
        new_url: Option<String>,
    ) -> Result<ConnectionView, ApiError> {
        let now = db::now();
        let status = if new_url.is_some() { Status::Unreachable } else { Status::NotConfigured };
        let mut tx = pool.begin().await.map_err(|_| ApiError(ErrorCode::InternalError))?;
        sqlx::query(
            "UPDATE nexus_connection SET url = $1, status = $2, last_error = NULL, last_checked_at = NULL,
                    updated_by = $3, updated_at = $4 WHERE id = 1",
        )
        .bind(&new_url)
        .bind(status.as_str())
        .bind(actor_id)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError(ErrorCode::InternalError))?;
        log_event(&mut *tx, "url_changed", actor_id, None).await?;
        tx.commit().await.map_err(|_| ApiError(ErrorCode::InternalError))?;
        self.write(|s| {
            s.url = new_url;
            s.status = status;
            s.last_error = None;
            s.last_checked_at = None;
            s.failing_since = None;
        });
        self.check_once(pool).await;
        Ok(self.view(true))
    }

    /// One health check; applies the tolerance and persists a change of status.
    pub async fn check_once(&self, pool: &PgPool) {
        let Some(url) = self.url() else { return };
        let result = check(&url).await;
        let now = db::now();
        let before = self.read();
        let mut after = before.clone();
        after.last_checked_at = Some(now.clone());
        match &result {
            Ok(()) => {
                after.status = Status::Connected;
                after.last_error = None;
                after.failing_since = None;
            }
            Err(code) => {
                after.last_error = Some(code.clone());
                let since = *after.failing_since.get_or_insert_with(Instant::now);
                // A connected Brain keeps serving until the failure outlasts the tolerance.
                if before.status != Status::Connected || since.elapsed() >= TOLERANCE {
                    after.status = Status::Unreachable;
                }
            }
        }
        // The URL may have been replaced while the check was running; then this result is stale.
        let kept = {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            if guard.url == before.url { *guard = after.clone(); true } else { false }
        };
        if !kept {
            return;
        }
        let connected = after.status == Status::Connected;
        let _ = sqlx::query(
            "UPDATE nexus_connection SET status = $1, last_checked_at = $2, last_error = $3,
                    last_connected_at = CASE WHEN $1 = 'connected' THEN $2 ELSE last_connected_at END
             WHERE id = 1 AND url IS NOT DISTINCT FROM $4",
        )
        .bind(after.status.as_str())
        .bind(&now)
        .bind(&after.last_error)
        .bind(&after.url)
        .execute(pool)
        .await;
        if after.status != before.status {
            let kind = if connected { "connected" } else { "blocked" };
            let _ = log_event(pool, kind, "system", after.last_error.as_deref()).await;
        }
    }

    /// Background loop for `serve`.
    pub async fn run(self, pool: PgPool) {
        loop {
            self.check_once(&pool).await;
            tokio::time::sleep(CHECK_EVERY).await;
        }
    }
}

async fn log_event<'e>(
    exec: impl sqlx::PgExecutor<'e>,
    kind: &str,
    actor: &str,
    detail: Option<&str>,
) -> Result<(), ApiError> {
    sqlx::query("INSERT INTO nexus_connection_events(at, kind, actor, detail) VALUES ($1, $2, $3, $4)")
        .bind(db::now())
        .bind(kind)
        .bind(actor)
        .bind(detail)
        .execute(exec)
        .await
        .map_err(|_| ApiError(ErrorCode::InternalError))?;
    Ok(())
}

/// `https` for any host, `http` only on loopback; no credentials, query or fragment; not Brain itself.
pub fn validate_url(raw: &str, own_origin: &str) -> Result<String, ApiError> {
    let invalid = || ApiError(ErrorCode::InvalidInput);
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > 512 {
        return Err(invalid());
    }
    let url = reqwest::Url::parse(raw).map_err(|_| invalid())?;
    let host = url.host_str().ok_or_else(invalid)?.trim_matches(['[', ']']);
    let loopback = host.eq_ignore_ascii_case("localhost")
        || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback());
    let scheme_ok = url.scheme() == "https" || (url.scheme() == "http" && loopback);
    if !scheme_ok
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.query().is_some()
    {
        return Err(invalid());
    }
    if let Ok(own) = reqwest::Url::parse(own_origin) {
        if own.scheme() == url.scheme()
            && own.host_str() == url.host_str()
            && own.port_or_known_default() == url.port_or_known_default()
        {
            return Err(invalid());
        }
    }
    Ok(url.to_string())
}

/// For one-shot processes (the private stdio channel) that cannot hold the gate: trusts the saved
/// status only while the running server keeps refreshing it.
pub async fn persisted_connected(pool: &PgPool) -> bool {
    let row: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT status, last_checked_at FROM nexus_connection WHERE id = 1")
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
    let Some((status, Some(checked))) = row else { return false };
    let fresh = time::OffsetDateTime::parse(&checked, &time::format_description::well_known::Rfc3339)
        .is_ok_and(|at| (time::OffsetDateTime::now_utc() - at).whole_seconds() <= 30);
    status == "connected" && fresh
}

/// Short failure code (`timeout`, `tls`, `refused`, `http_<n>`); never a message that could carry secrets.
async fn check(base: &str) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .timeout(CHECK_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "client".to_owned())?;
    let target = reqwest::Url::parse(base)
        .and_then(|u| u.join("health/ready"))
        .map_err(|_| "url".to_owned())?;
    match client.get(target).send().await {
        Ok(r) if r.status().is_success() => Ok(()),
        Ok(r) => Err(format!("http_{}", r.status().as_u16())),
        Err(e) if e.is_timeout() => Err("timeout".into()),
        Err(e) if e.is_connect() => {
            let text = format!("{e:?}").to_ascii_lowercase();
            Err(if text.contains("certificate") || text.contains("tls") { "tls" } else { "refused" }.into())
        }
        Err(_) => Err("failed".into()),
    }
}
