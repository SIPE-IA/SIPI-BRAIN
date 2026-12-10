use std::{net::SocketAddr, time::Duration};

pub const DATABASE_URL_ENV: &str = "SIPIBRAIN_DATABASE_URL";

/// Reads the PostgreSQL connection string strictly from `SIPIBRAIN_DATABASE_URL`.
/// Never echoes the DSN or credentials in diagnostic errors.
pub fn database_url() -> Result<String, String> {
    let raw = std::env::var(DATABASE_URL_ENV)
        .map_err(|_| "Set SIPIBRAIN_DATABASE_URL to a PostgreSQL 18 connection string.".to_owned())?;
    validate_database_url(&raw)
}

pub fn validate_database_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Set SIPIBRAIN_DATABASE_URL to a PostgreSQL 18 connection string.".into());
    }
    if !(trimmed.starts_with("postgres://") || trimmed.starts_with("postgresql://")) {
        return Err(
            "SIPIBRAIN_DATABASE_URL must use a postgres:// or postgresql:// connection string."
                .into(),
        );
    }
    trimmed
        .parse::<sqlx::postgres::PgConnectOptions>()
        .map_err(|_| "SIPIBRAIN_DATABASE_URL is not a valid PostgreSQL connection string.".to_owned())?;
    Ok(trimmed.to_owned())
}

pub fn validate_bind(bind: SocketAddr) -> Result<(), String> {
    if !bind.ip().is_loopback() {
        return Err("Only loopback bind addresses are permitted.".into());
    }
    Ok(())
}

pub fn origin(bind: SocketAddr) -> Result<String, String> {
    let origin = std::env::var("SIPIBRAIN_ORIGIN").unwrap_or_else(|_| format!("http://{bind}"));
    validate_origin(&origin)?;
    Ok(origin)
}

/// A remote host is only accepted over `https`: the listener stays on loopback and a
/// TLS proxy in front of it publishes that origin.
pub fn validate_origin(origin: &str) -> Result<(), String> {
    let uri: axum::http::Uri = origin.parse().map_err(|_| "Invalid application origin.")?;
    let local = matches!(
        uri.host(),
        Some("127.0.0.1" | "[::1]" | "::1" | "localhost")
    );
    let allowed_scheme = match uri.scheme_str() {
        Some("https") => true,
        Some("http") => local,
        _ => false,
    };
    if !allowed_scheme
        || uri.host().is_none_or(str::is_empty)
        || uri.path_and_query().is_some_and(|p| p.as_str() != "/")
        || origin.ends_with('/')
        || uri.authority().is_some_and(|a| a.as_str().contains('@'))
    {
        return Err(
            "Application origin must be an exact https origin (http only for loopback), without a trailing slash."
                .into(),
        );
    }
    Ok(())
}

pub const EXCHANGE_CONNECTION_LIMIT: Duration = Duration::from_secs(3);
pub const EXCHANGE_TOTAL_LIMIT: Duration = Duration::from_secs(10);

/// Local, explicitly injected fixture configuration. There is no live adapter or
/// environment/config-file loader at this boundary.
#[derive(Clone, Copy, Default)]
pub struct ExchangeConfig<'a> {
    sources: &'a [(&'a str, &'a str)],
    recipients: &'a [&'a str],
    mediator: Option<&'a str>,
}

impl<'a> ExchangeConfig<'a> {
    pub fn synthetic(
        sources: &'a [(&'a str, &'a str)],
        recipients: &'a [&'a str],
        mediator: &'a str,
    ) -> Self {
        Self {
            sources,
            recipients,
            mediator: Some(mediator),
        }
    }

    pub(crate) fn parties(&self, wiki: &str, recipient: &str) -> Option<(&str, &str)> {
        let mut bindings = self.sources.iter().filter(|(id, _)| *id == wiki);
        let (_, source) = *bindings.next()?;
        let mediator = self.mediator?;
        (bindings.next().is_none()
            && exchange_id(source)
            && exchange_id(mediator)
            && self.recipients.contains(&recipient))
        .then_some((source, mediator))
    }
}

pub(crate) fn exchange_id(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._:-".contains(&c))
}
