pub mod cutover_state;
pub mod import;
pub mod mapping;
pub mod preflight;
pub mod reconcile;
pub mod snapshot;

use crate::cutover_state::{CutoverPhase, TARGET_SCHEMA_VERSION};
use crate::import::{ImportOptions, run_import};
use crate::preflight::{TargetDisposition, run_preflight};
use crate::reconcile::{EntityReconciliation, PrivateFingerprintManifest, reconcile_all_tables};
use crate::snapshot::ConsistentSnapshot;
use serde::{Deserialize, Serialize};
use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Duration;

pub const DATABASE_URL_ENV: &str = "SIPIBRAIN_DATABASE_URL";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationKind {
    Preflight,
    Import,
    Verify,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TimingsMs {
    pub snapshot_ms: u64,
    pub import_ms: Option<u64>,
    pub reconcile_ms: Option<u64>,
}

/// Secret-free operational report written to `--report <path>` and stdout.
/// Never stores DSNs, credentials, password hashes, or business row contents.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationReport {
    pub operation: OperationKind,
    pub status: String,
    pub cutover_state: Option<CutoverPhase>,
    pub transfer_id: Option<String>,
    pub source_fingerprint: Option<String>,
    pub mapping_fingerprint: Option<String>,
    pub source_schema_version: Option<i64>,
    pub target_schema_version: Option<i64>,
    pub target_database: Option<String>,
    pub pgvector_version: Option<String>,
    pub empty_source: Option<bool>,
    pub idempotent_replay: Option<bool>,
    pub legacy_unmarked_technical_authors_count: i64,
    pub source_row_counts: BTreeMap<String, i64>,
    pub entities: Vec<EntityReconciliation>,
    pub timings_ms: TimingsMs,
    pub error_code: Option<String>,
    pub error_summary: Option<String>,
}

impl MigrationReport {
    fn failure(operation: OperationKind, code: &str, summary: String) -> Self {
        Self {
            operation,
            status: "failed".to_owned(),
            cutover_state: None,
            transfer_id: None,
            source_fingerprint: None,
            mapping_fingerprint: None,
            source_schema_version: None,
            target_schema_version: None,
            target_database: None,
            pgvector_version: None,
            empty_source: None,
            idempotent_replay: None,
            legacy_unmarked_technical_authors_count: 0,
            source_row_counts: BTreeMap::new(),
            entities: Vec::new(),
            timings_ms: TimingsMs::default(),
            error_code: Some(code.to_owned()),
            error_summary: Some(sanitize_diagnostic(&summary)),
        }
    }
}

/// Strips any accidental URI/DSN/credential pattern from diagnostic text.
pub fn sanitize_diagnostic(raw: &str) -> String {
    let mut sanitized = raw.to_owned();
    for scheme in ["postgres://", "postgresql://"] {
        while let Some(idx) = sanitized.find(scheme) {
            let end = sanitized[idx..]
                .find(char::is_whitespace)
                .map(|off| idx + off)
                .unwrap_or(sanitized.len());
            sanitized.replace_range(idx..end, "[redacted-dsn]");
        }
    }
    sanitized
}

pub async fn connect_target_from_dsn(dsn: &str) -> Result<PgPool, (&'static str, String)> {
    let trimmed = dsn.trim();
    if trimmed.is_empty() {
        return Err((
            "missing_database_url",
            format!("Environment variable {DATABASE_URL_ENV} is empty or unset"),
        ));
    }
    let options = trimmed.parse::<PgConnectOptions>().map_err(|_| {
        (
            "invalid_database_url",
            format!("Environment variable {DATABASE_URL_ENV} is not a valid PostgreSQL connection string"),
        )
    })?;
    PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(options)
        .await
        .map_err(|_| {
            (
                "target_connection_failed",
                "Could not connect to target PostgreSQL database configured in SIPIBRAIN_DATABASE_URL".to_owned(),
            )
        })
}

pub fn write_report_file(path: &Path, report: &MigrationReport) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating report directory: {e}"))?;
        }
    }
    let json = serde_json::to_string_pretty(report)
        .map_err(|e| format!("Failed serializing report JSON: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Failed writing report file: {e}"))?;
    Ok(())
}

pub fn write_private_manifest(
    path: &Path,
    manifest: &PrivateFingerprintManifest,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating manifest directory: {e}"))?;
        }
    }
    let json = serde_json::to_string_pretty(manifest)
        .map_err(|e| format!("Failed serializing private fingerprint manifest: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Failed writing private fingerprint manifest: {e}"))?;
    Ok(())
}

pub async fn execute_preflight(source: &Path, dsn: &str) -> (bool, MigrationReport) {
    let pg = match connect_target_from_dsn(dsn).await {
        Ok(pool) => pool,
        Err((code, msg)) => return (false, MigrationReport::failure(OperationKind::Preflight, code, msg)),
    };
    let snapshot = match ConsistentSnapshot::capture(source).await {
        Ok(s) => s,
        Err(e) => {
            return (
                false,
                MigrationReport::failure(OperationKind::Preflight, e.code, e.message),
            );
        }
    };
    let snap_ms = snapshot.snapshot_ms();
    let src_fp = snapshot.source_fingerprint().to_owned();

    match run_preflight(&snapshot, &pg, false).await {
        Ok(pre) => {
            let cutover_state = match &pre.target_disposition {
                TargetDisposition::FreshEmpty => CutoverPhase::Preflight,
                TargetDisposition::SameFingerprintExisting(rec) => rec.state,
            };
            let transfer_id = match &pre.target_disposition {
                TargetDisposition::FreshEmpty => None,
                TargetDisposition::SameFingerprintExisting(rec) => Some(rec.transfer_id.clone()),
            };
            (
                true,
                MigrationReport {
                    operation: OperationKind::Preflight,
                    status: "validated".to_owned(),
                    cutover_state: Some(cutover_state),
                    transfer_id,
                    source_fingerprint: Some(src_fp),
                    mapping_fingerprint: Some(pre.mapping_fingerprint),
                    source_schema_version: Some(pre.source_schema_version),
                    target_schema_version: Some(TARGET_SCHEMA_VERSION),
                    target_database: Some(pre.target_database),
                    pgvector_version: Some(pre.pgvector_version),
                    empty_source: Some(pre.empty_source),
                    idempotent_replay: None,
                    legacy_unmarked_technical_authors_count: 0,
                    source_row_counts: pre.source_row_counts,
                    entities: Vec::new(),
                    timings_ms: TimingsMs {
                        snapshot_ms: snap_ms,
                        import_ms: None,
                        reconcile_ms: None,
                    },
                    error_code: None,
                    error_summary: None,
                },
            )
        }
        Err(e) => {
            let mut report = MigrationReport::failure(OperationKind::Preflight, e.code, e.message);
            report.source_fingerprint = Some(src_fp);
            report.legacy_unmarked_technical_authors_count =
                e.legacy_unmarked_technical_authors_count;
            report.timings_ms.snapshot_ms = snap_ms;
            (false, report)
        }
    }
}

pub async fn execute_import(
    source: &Path,
    dsn: &str,
    manifest_path: Option<&Path>,
    options: ImportOptions,
) -> (bool, MigrationReport) {
    let pg = match connect_target_from_dsn(dsn).await {
        Ok(pool) => pool,
        Err((code, msg)) => return (false, MigrationReport::failure(OperationKind::Import, code, msg)),
    };
    let snapshot = match ConsistentSnapshot::capture(source).await {
        Ok(s) => s,
        Err(e) => {
            return (
                false,
                MigrationReport::failure(OperationKind::Import, e.code, e.message),
            );
        }
    };
    let snap_ms = snapshot.snapshot_ms();
    let src_fp = snapshot.source_fingerprint().to_owned();

    let pre = match run_preflight(&snapshot, &pg, false).await {
        Ok(p) => p,
        Err(e) => {
            let mut report = MigrationReport::failure(OperationKind::Import, e.code, e.message);
            report.source_fingerprint = Some(src_fp);
            report.legacy_unmarked_technical_authors_count =
                e.legacy_unmarked_technical_authors_count;
            report.timings_ms.snapshot_ms = snap_ms;
            return (false, report);
        }
    };

    match run_import(&snapshot, &pg, &pre, options).await {
        Ok(res) => {
            if let Some(mpath) = manifest_path {
                if let Err(err) = write_private_manifest(mpath, &res.manifest) {
                    let mut report = MigrationReport::failure(
                        OperationKind::Import,
                        "manifest_write_failed",
                        err,
                    );
                    report.source_fingerprint = Some(src_fp);
                    report.timings_ms.snapshot_ms = snap_ms;
                    return (false, report);
                }
            }
            (
                true,
                MigrationReport {
                    operation: OperationKind::Import,
                    status: "imported".to_owned(),
                    cutover_state: Some(res.cutover_state),
                    transfer_id: Some(res.transfer_id),
                    source_fingerprint: Some(src_fp),
                    mapping_fingerprint: Some(pre.mapping_fingerprint),
                    source_schema_version: Some(pre.source_schema_version),
                    target_schema_version: Some(TARGET_SCHEMA_VERSION),
                    target_database: Some(pre.target_database),
                    pgvector_version: Some(pre.pgvector_version),
                    empty_source: Some(pre.empty_source),
                    idempotent_replay: Some(res.idempotent_replay),
                    legacy_unmarked_technical_authors_count: 0,
                    source_row_counts: pre.source_row_counts,
                    entities: res.entities,
                    timings_ms: TimingsMs {
                        snapshot_ms: snap_ms,
                        import_ms: Some(res.import_ms),
                        reconcile_ms: Some(res.reconcile_ms),
                    },
                    error_code: None,
                    error_summary: None,
                },
            )
        }
        Err(e) => {
            let mut report = MigrationReport::failure(OperationKind::Import, e.code, e.message);
            report.source_fingerprint = Some(src_fp);
            report.mapping_fingerprint = Some(pre.mapping_fingerprint);
            report.source_schema_version = Some(pre.source_schema_version);
            report.target_database = Some(pre.target_database);
            report.timings_ms.snapshot_ms = snap_ms;
            (false, report)
        }
    }
}

/// Strictly read-only verification of an imported target against the SQLite snapshot.
/// Never mutates source or target business data or cutover state.
pub async fn execute_verify(
    source: &Path,
    dsn: &str,
    manifest_path: Option<&Path>,
) -> (bool, MigrationReport) {
    let pg = match connect_target_from_dsn(dsn).await {
        Ok(pool) => pool,
        Err((code, msg)) => return (false, MigrationReport::failure(OperationKind::Verify, code, msg)),
    };
    let snapshot = match ConsistentSnapshot::capture(source).await {
        Ok(s) => s,
        Err(e) => {
            return (
                false,
                MigrationReport::failure(OperationKind::Verify, e.code, e.message),
            );
        }
    };
    let snap_ms = snapshot.snapshot_ms();
    let src_fp = snapshot.source_fingerprint().to_owned();

    // Allow read-only inspection even if target is already validated; reject fresh un-imported target.
    let pre = match run_preflight(&snapshot, &pg, true).await {
        Ok(p) => p,
        Err(e) => {
            let mut report = MigrationReport::failure(OperationKind::Verify, e.code, e.message);
            report.source_fingerprint = Some(src_fp);
            report.legacy_unmarked_technical_authors_count =
                e.legacy_unmarked_technical_authors_count;
            report.timings_ms.snapshot_ms = snap_ms;
            return (false, report);
        }
    };

    let cutover = match &pre.target_disposition {
        TargetDisposition::SameFingerprintExisting(rec) => rec.clone(),
        TargetDisposition::FreshEmpty => {
            let mut report = MigrationReport::failure(
                OperationKind::Verify,
                "target_not_imported",
                "Target PostgreSQL database does not have a confirmed import transfer record".to_owned(),
            );
            report.source_fingerprint = Some(src_fp);
            report.mapping_fingerprint = Some(pre.mapping_fingerprint);
            report.timings_ms.snapshot_ms = snap_ms;
            return (false, report);
        }
    };

    let mut conn = match pg.acquire().await {
        Ok(c) => c,
        Err(_) => {
            return (
                false,
                MigrationReport::failure(
                    OperationKind::Verify,
                    "target_acquire_failed",
                    "Failed acquiring target PostgreSQL connection".to_owned(),
                ),
            );
        }
    };

    let outcome = match reconcile_all_tables(
        snapshot.pool(),
        &mut conn,
        &pre.tables,
        pre.source_schema_version,
    )
    .await
    {
        Ok(o) => o,
        Err(e) => {
            let mut report = MigrationReport::failure(OperationKind::Verify, e.code, e.message);
            report.source_fingerprint = Some(src_fp);
            report.transfer_id = Some(cutover.transfer_id);
            report.cutover_state = Some(cutover.state);
            report.timings_ms.snapshot_ms = snap_ms;
            return (false, report);
        }
    };

    if !outcome.all_matched {
        let mut report = MigrationReport::failure(
            OperationKind::Verify,
            "reconciliation_mismatch",
            outcome
                .mismatch_summary
                .unwrap_or_else(|| "Target data does not match SQLite snapshot".into()),
        );
        report.source_fingerprint = Some(src_fp);
        report.mapping_fingerprint = Some(pre.mapping_fingerprint);
        report.transfer_id = Some(cutover.transfer_id);
        report.cutover_state = Some(cutover.state);
        report.entities = outcome.entities;
        report.timings_ms.snapshot_ms = snap_ms;
        report.timings_ms.reconcile_ms = Some(outcome.reconcile_ms);
        return (false, report);
    }

    if let Some(mpath) = manifest_path {
        let manifest = PrivateFingerprintManifest {
            transfer_id: cutover.transfer_id.clone(),
            source_fingerprint: cutover.source_fingerprint.clone(),
            mapping_fingerprint: cutover.mapping_fingerprint.clone(),
            source_schema_version: cutover.source_schema_version,
            target_schema_version: cutover.target_schema_version,
            tables: outcome.table_fingerprints,
        };
        if let Err(err) = write_private_manifest(mpath, &manifest) {
            let mut report =
                MigrationReport::failure(OperationKind::Verify, "manifest_write_failed", err);
            report.source_fingerprint = Some(src_fp);
            report.timings_ms.snapshot_ms = snap_ms;
            return (false, report);
        }
    }

    (
        true,
        MigrationReport {
            operation: OperationKind::Verify,
            status: "verified".to_owned(),
            cutover_state: Some(cutover.state),
            transfer_id: Some(cutover.transfer_id),
            source_fingerprint: Some(src_fp),
            mapping_fingerprint: Some(pre.mapping_fingerprint),
            source_schema_version: Some(pre.source_schema_version),
            target_schema_version: Some(cutover.target_schema_version),
            target_database: Some(pre.target_database),
            pgvector_version: Some(pre.pgvector_version),
            empty_source: Some(pre.empty_source),
            idempotent_replay: None,
            legacy_unmarked_technical_authors_count: 0,
            source_row_counts: pre.source_row_counts,
            entities: outcome.entities,
            timings_ms: TimingsMs {
                snapshot_ms: snap_ms,
                import_ms: None,
                reconcile_ms: Some(outcome.reconcile_ms),
            },
            error_code: None,
            error_summary: None,
        },
    )
}
