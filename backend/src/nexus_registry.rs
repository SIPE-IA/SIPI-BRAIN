use crate::models::{AgentConnectionType, NexusAgentStatus};
use sqlx::{Connection, Row, SqliteConnection, sqlite::SqliteConnectOptions};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NexusRegistryAgent {
    pub agent_id: String,
    pub name: String,
    pub connection_type: AgentConnectionType,
    pub ready_url: Option<String>,
    pub port: Option<u16>,
    pub nexus_status: NexusAgentStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NexusRegistryRead {
    pub resolved_registry_path: PathBuf,
    pub agents: Vec<NexusRegistryAgent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NexusReadError {
    InvalidRootPath,
    RootNotNexus,
    InvalidDataDir,
    RegistryNotFound,
    RegistryUnreadable,
    InvalidAgentRecord,
}

impl NexusReadError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidRootPath => "invalid_nexus_root_path",
            Self::RootNotNexus => "invalid_nexus_directory",
            Self::InvalidDataDir => "invalid_nexus_data_dir",
            Self::RegistryNotFound => "nexus_registry_not_found",
            Self::RegistryUnreadable => "nexus_registry_unreadable",
            Self::InvalidAgentRecord => "invalid_nexus_agent_record",
        }
    }

    pub fn spanish_message(&self) -> &'static str {
        match self {
            Self::InvalidRootPath => "La ruta local de SIPI Nexus no es válida o no existe.",
            Self::RootNotNexus => {
                "La carpeta indicada no corresponde a una instalación válida de SIPI Nexus."
            }
            Self::InvalidDataDir => "El directorio de datos de SIPI Nexus no es válido.",
            Self::RegistryNotFound => {
                "No se encontró el archivo registry.db de SIPI Nexus en la ubicación configurada."
            }
            Self::RegistryUnreadable => {
                "No se pudo leer el registro de agentes de SIPI Nexus en modo solo lectura."
            }
            Self::InvalidAgentRecord => {
                "El registro de SIPI Nexus contiene un agente con formato inválido."
            }
        }
    }
}

pub fn spanish_error_for_code(code: &str) -> &'static str {
    match code {
        "invalid_nexus_root_path" => NexusReadError::InvalidRootPath.spanish_message(),
        "invalid_nexus_directory" => NexusReadError::RootNotNexus.spanish_message(),
        "invalid_nexus_data_dir" => NexusReadError::InvalidDataDir.spanish_message(),
        "nexus_registry_not_found" => NexusReadError::RegistryNotFound.spanish_message(),
        "nexus_registry_unreadable" => NexusReadError::RegistryUnreadable.spanish_message(),
        "invalid_nexus_agent_record" => NexusReadError::InvalidAgentRecord.spanish_message(),
        _ => "No se pudo sincronizar el registro de agentes de SIPI Nexus.",
    }
}

fn valid_local_path_text(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > 512
        || trimmed.contains('\0')
        || trimmed.starts_with("\\\\")
        || trimmed.starts_with("//")
    {
        return None;
    }
    Some(trimmed.to_owned())
}

fn has_nexus_markers(root: &Path) -> bool {
    root.join("packages").join("nexus-registry").is_dir()
        || root.join("apps").join("agents").join("sipi-nexus").is_dir()
        || root.join("apps").join("monolith").is_dir()
}

fn default_nexus_data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|base| PathBuf::from(base).join("sipi-nexus"))
}

pub fn resolve_registry_path(
    nexus_root_path: &str,
    nexus_data_dir: Option<&str>,
) -> Result<(String, Option<String>, PathBuf), NexusReadError> {
    let root_text = valid_local_path_text(nexus_root_path).ok_or(NexusReadError::InvalidRootPath)?;
    let root = Path::new(&root_text);
    if !root.is_dir() {
        return Err(NexusReadError::InvalidRootPath);
    }
    if !has_nexus_markers(root) {
        return Err(NexusReadError::RootNotNexus);
    }

    let cleaned_data_dir = match nexus_data_dir {
        Some(raw) if !raw.trim().is_empty() => {
            Some(valid_local_path_text(raw).ok_or(NexusReadError::InvalidDataDir)?)
        }
        _ => None,
    };

    if let Some(ref data_dir_text) = cleaned_data_dir {
        let candidate = Path::new(data_dir_text);
        let db_path = if candidate.is_file() {
            candidate.to_path_buf()
        } else if candidate.is_dir() {
            candidate.join("registry.db")
        } else {
            return Err(NexusReadError::InvalidDataDir);
        };
        if !db_path.is_file() {
            return Err(NexusReadError::RegistryNotFound);
        }
        return Ok((root_text, cleaned_data_dir, db_path));
    }

    let in_root = root.join("registry.db");
    if in_root.is_file() {
        return Ok((root_text, None, in_root));
    }

    if let Some(default_dir) = default_nexus_data_dir() {
        let default_db = default_dir.join("registry.db");
        if default_db.is_file() {
            return Ok((root_text, None, default_db));
        }
    }

    Err(NexusReadError::RegistryNotFound)
}

fn valid_agent_id(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && !value.bytes().all(|b| b == b'.')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn parse_a2a_url_and_port(raw: Option<String>) -> Result<(Option<String>, Option<u16>), NexusReadError> {
    let Some(text) = raw else {
        return Ok((None, None));
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok((None, None));
    }
    if trimmed.chars().count() > 512 || trimmed.contains('\0') {
        return Err(NexusReadError::InvalidAgentRecord);
    }
    let uri: axum::http::Uri = trimmed
        .parse()
        .map_err(|_| NexusReadError::InvalidAgentRecord)?;
    if !matches!(uri.scheme_str(), Some("http" | "https")) || uri.host().is_none() {
        return Err(NexusReadError::InvalidAgentRecord);
    }
    Ok((Some(trimmed.to_owned()), uri.port_u16()))
}

/// Strictly read-only inspection of SIPI Nexus's local `registry.db`.
/// Never opens `.env`, never selects `secret_sha256`, and never mutates the file.
pub async fn read_local_registry(
    nexus_root_path: &str,
    nexus_data_dir: Option<&str>,
) -> Result<(String, Option<String>, NexusRegistryRead), NexusReadError> {
    let (root_text, data_dir_text, registry_path) =
        resolve_registry_path(nexus_root_path, nexus_data_dir)?;

    let options = SqliteConnectOptions::new()
        .filename(&registry_path)
        .read_only(true);
    let mut conn = SqliteConnection::connect_with(&options)
        .await
        .map_err(|_| NexusReadError::RegistryUnreadable)?;

    let rows = sqlx::query(
        "SELECT
             CAST(agent_id AS TEXT) AS agent_id,
             CAST(COALESCE(name, '') AS TEXT) AS name,
             CAST(connection_type AS TEXT) AS connection_type,
             CASE WHEN ready_url IS NULL THEN NULL ELSE CAST(ready_url AS TEXT) END AS ready_url,
             CASE WHEN revoked IN (1, '1', 'true', 'TRUE') THEN 1 ELSE 0 END AS revoked_flag
         FROM agents
         ORDER BY agent_id",
    )
    .fetch_all(&mut conn)
    .await
    .map_err(|_| NexusReadError::RegistryUnreadable)?;

    let mut agents = Vec::with_capacity(rows.len());
    for row in rows {
        let agent_id: String = row
            .try_get("agent_id")
            .map_err(|_| NexusReadError::InvalidAgentRecord)?;
        if !valid_agent_id(&agent_id) {
            return Err(NexusReadError::InvalidAgentRecord);
        }
        let raw_name: String = row
            .try_get("name")
            .map_err(|_| NexusReadError::InvalidAgentRecord)?;
        let name = if raw_name.trim().is_empty() {
            agent_id.clone()
        } else {
            raw_name.trim().to_owned()
        };
        let conn_str: String = row
            .try_get("connection_type")
            .map_err(|_| NexusReadError::InvalidAgentRecord)?;
        let connection_type = match conn_str.as_str() {
            "a2a" => AgentConnectionType::A2a,
            "cli" => AgentConnectionType::Cli,
            "foundry" => AgentConnectionType::Foundry,
            _ => return Err(NexusReadError::InvalidAgentRecord),
        };
        let raw_ready_url: Option<String> = row
            .try_get("ready_url")
            .map_err(|_| NexusReadError::InvalidAgentRecord)?;
        let (ready_url, port) = match connection_type {
            AgentConnectionType::A2a => parse_a2a_url_and_port(raw_ready_url)?,
            AgentConnectionType::Cli | AgentConnectionType::Foundry => (None, None),
        };
        let revoked_flag: i64 = row
            .try_get("revoked_flag")
            .map_err(|_| NexusReadError::InvalidAgentRecord)?;
        let nexus_status = if revoked_flag != 0 {
            NexusAgentStatus::Revoked
        } else if connection_type == AgentConnectionType::Foundry {
            NexusAgentStatus::Unavailable
        } else {
            NexusAgentStatus::Active
        };

        agents.push(NexusRegistryAgent {
            agent_id,
            name,
            connection_type,
            ready_url,
            port,
            nexus_status,
        });
    }

    let _ = conn.close().await;
    Ok((
        root_text,
        data_dir_text,
        NexusRegistryRead {
            resolved_registry_path: registry_path,
            agents,
        },
    ))
}
