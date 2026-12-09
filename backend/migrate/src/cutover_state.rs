use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub const TARGET_SCHEMA_VERSION: i64 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutoverPhase {
    Preflight,
    Imported,
    Validated,
    WritesEnabled,
}

impl CutoverPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Preflight => "preflight",
            Self::Imported => "imported",
            Self::Validated => "validated",
            Self::WritesEnabled => "writes_enabled",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "preflight" => Ok(Self::Preflight),
            "imported" => Ok(Self::Imported),
            "validated" => Ok(Self::Validated),
            "writes_enabled" => Ok(Self::WritesEnabled),
            _ => Err(format!("Unknown cutover state: {raw}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutoverRecord {
    pub transfer_id: String,
    pub state: CutoverPhase,
    pub source_fingerprint: String,
    pub mapping_fingerprint: String,
    pub source_schema_version: i64,
    pub target_schema_version: i64,
    pub target_database: String,
    pub entity_summary_json: String,
    pub imported_at: String,
    pub validated_at: Option<String>,
    pub writes_enabled_at: Option<String>,
    pub operator_id: Option<String>,
}

pub fn now_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .expect("RFC3339 formatting")
}

pub async fn cutover_table_exists(pg: &PgPool) -> Result<bool, String> {
    let reg: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.migration_cutover_state')::text")
            .fetch_one(pg)
            .await
            .map_err(|_| "Failed checking migration_cutover_state existence".to_owned())?;
    Ok(reg.is_some())
}

pub async fn read_cutover_state(pg: &PgPool) -> Result<Option<CutoverRecord>, String> {
    if !cutover_table_exists(pg).await? {
        return Ok(None);
    }
    let row: Option<(
        String,
        String,
        String,
        String,
        i64,
        i64,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        "SELECT transfer_id, state, source_fingerprint, mapping_fingerprint,
                source_schema_version, target_schema_version, target_database,
                entity_summary_json, imported_at, validated_at, writes_enabled_at, operator_id
         FROM migration_cutover_state
         WHERE id = 1",
    )
    .fetch_optional(pg)
    .await
    .map_err(|_| "Failed reading migration_cutover_state".to_owned())?;

    match row {
        None => Ok(None),
        Some((
            transfer_id,
            state,
            source_fingerprint,
            mapping_fingerprint,
            source_schema_version,
            target_schema_version,
            target_database,
            entity_summary_json,
            imported_at,
            validated_at,
            writes_enabled_at,
            operator_id,
        )) => Ok(Some(CutoverRecord {
            transfer_id,
            state: CutoverPhase::parse(&state)?,
            source_fingerprint,
            mapping_fingerprint,
            source_schema_version,
            target_schema_version,
            target_database,
            entity_summary_json,
            imported_at,
            validated_at,
            writes_enabled_at,
            operator_id,
        })),
    }
}

pub async fn record_imported_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    record: &CutoverRecord,
) -> Result<(), String> {
    sqlx::query(
        "INSERT INTO migration_cutover_state
            (id, transfer_id, state, source_fingerprint, mapping_fingerprint,
             source_schema_version, target_schema_version, target_database,
             entity_summary_json, imported_at)
         VALUES (1, $1, 'imported', $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(&record.transfer_id)
    .bind(&record.source_fingerprint)
    .bind(&record.mapping_fingerprint)
    .bind(record.source_schema_version)
    .bind(record.target_schema_version)
    .bind(&record.target_database)
    .bind(&record.entity_summary_json)
    .bind(&record.imported_at)
    .execute(&mut **tx)
    .await
    .map_err(|_| "Failed recording imported cutover state".to_owned())?;
    Ok(())
}

pub async fn mark_validated_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    entity_summary_json: &str,
    validated_at: &str,
) -> Result<(), String> {
    sqlx::query(
        "UPDATE migration_cutover_state
         SET state = 'validated', entity_summary_json = $1, validated_at = $2
         WHERE id = 1",
    )
    .bind(entity_summary_json)
    .bind(validated_at)
    .execute(&mut **tx)
    .await
    .map_err(|_| "Failed advancing cutover state to validated".to_owned())?;
    Ok(())
}
