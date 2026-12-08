use crate::cutover_state::{
    CutoverPhase, CutoverRecord, TARGET_SCHEMA_VERSION, mark_validated_in_tx, now_rfc3339,
    record_imported_in_tx,
};
use crate::mapping::{
    TableSpec, TypedRow, TypedValue, order_rows_ancestors_first, read_sqlite_table_rows,
};
use crate::preflight::{PreflightResult, TargetDisposition};
use crate::reconcile::{
    EntityReconciliation, PrivateFingerprintManifest, ReconciliationOutcome, reconcile_all_tables,
};
use crate::snapshot::ConsistentSnapshot;
use sqlx::{PgConnection, PgPool, Postgres, QueryBuilder};
use std::time::Instant;
use uuid::Uuid;

static PG_MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../migrations/postgres");

#[derive(Debug, Default, Clone, Copy)]
pub struct ImportOptions {
    /// Test-only fault injection hook simulating an unexpected crash right before COMMIT.
    pub fail_before_commit: bool,
}

#[derive(Debug)]
pub struct ImportError {
    pub code: &'static str,
    pub message: String,
}

impl ImportError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ImportError {}

#[derive(Debug)]
pub struct ImportResult {
    pub transfer_id: String,
    pub cutover_state: CutoverPhase,
    pub idempotent_replay: bool,
    pub import_ms: u64,
    pub reconcile_ms: u64,
    pub entities: Vec<EntityReconciliation>,
    pub manifest: PrivateFingerprintManifest,
}

/// Applies PostgreSQL migrations if needed and imports the validated snapshot atomically
/// in a single transaction. Never enables runtime writes or promotes to `writes_enabled`.
pub async fn run_import(
    snapshot: &ConsistentSnapshot,
    pg: &PgPool,
    preflight: &PreflightResult,
    options: ImportOptions,
) -> Result<ImportResult, ImportError> {
    let started = Instant::now();

    // Idempotent retry path: same fingerprint, not promoted to writes_enabled.
    // Revalidate ownership and 100% integrity WITHOUT writing any business rows.
    if let TargetDisposition::SameFingerprintExisting(existing) = &preflight.target_disposition {
        let mut conn = pg.acquire().await.map_err(|_| {
            ImportError::new(
                "target_acquire_failed",
                "Failed acquiring PostgreSQL connection for idempotent verification",
            )
        })?;
        let outcome = reconcile_all_tables(
            snapshot.pool(),
            &mut conn,
            &preflight.tables,
            preflight.source_schema_version,
        )
        .await
        .map_err(|e| ImportError::new(e.code, e.message))?;

        if !outcome.all_matched {
            return Err(ImportError::new(
                "idempotent_revalidation_failed",
                outcome
                    .mismatch_summary
                    .unwrap_or_else(|| "Existing target no longer matches source snapshot".into()),
            ));
        }

        let manifest = PrivateFingerprintManifest {
            transfer_id: existing.transfer_id.clone(),
            source_fingerprint: existing.source_fingerprint.clone(),
            mapping_fingerprint: existing.mapping_fingerprint.clone(),
            source_schema_version: existing.source_schema_version,
            target_schema_version: existing.target_schema_version,
            tables: outcome.table_fingerprints,
        };

        return Ok(ImportResult {
            transfer_id: existing.transfer_id.clone(),
            cutover_state: existing.state,
            idempotent_replay: true,
            import_ms: started.elapsed().as_millis() as u64,
            reconcile_ms: outcome.reconcile_ms,
            entities: outcome.entities,
            manifest,
        });
    }

    // Fresh dedicated target: ensure PostgreSQL schema migrations are installed.
    PG_MIGRATOR.run(pg).await.map_err(|_| {
        ImportError::new(
            "target_schema_migration_failed",
            "Failed applying PostgreSQL schema migrations on target database",
        )
    })?;

    // Pre-read and topologically sort all source rows before opening the write transaction.
    let mut staged: Vec<(&'static TableSpec, Vec<TypedRow>)> =
        Vec::with_capacity(preflight.tables.len());
    for table in &preflight.tables {
        let rows = read_sqlite_table_rows(snapshot.pool(), table, preflight.source_schema_version)
            .await
            .map_err(|e| ImportError::new(e.code, e.message))?;
        let ordered = order_rows_ancestors_first(table, preflight.source_schema_version, rows)
            .map_err(|e| ImportError::new(e.code, e.message))?;
        staged.push((*table, ordered));
    }

    let transfer_id = format!("tx-{}", Uuid::new_v4().simple());
    let imported_at = now_rfc3339();

    let mut tx = pg.begin().await.map_err(|_| {
        ImportError::new(
            "target_tx_begin_failed",
            "Failed starting PostgreSQL import transaction",
        )
    })?;

    // Allow circular FK records.head_revision_id -> revisions(record_id, id) to validate at COMMIT.
    sqlx::query("SET CONSTRAINTS ALL DEFERRED")
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ImportError::new(
                "target_constraints_defer_failed",
                "Failed deferring PostgreSQL constraints inside import transaction",
            )
        })?;

    // If source >= 0019 includes layer_governance_rules, replace the 3 default seed rows from PG 0004
    // with the exact rows from the SQLite snapshot so even customized rules match 100%.
    if preflight.source_schema_version >= 19 {
        sqlx::query("DELETE FROM layer_governance_rules")
            .execute(&mut *tx)
            .await
            .map_err(|_| {
                ImportError::new(
                    "target_seed_clear_failed",
                    "Failed clearing default layer_governance_rules seed rows prior to import",
                )
            })?;
    }

    // Insert every table in strict dependency order.
    for (table, rows) in &staged {
        if rows.is_empty() {
            continue;
        }
        insert_table_rows(&mut tx, table, preflight.source_schema_version, rows).await?;
    }

    // Sync identity sequences for tables with GENERATED BY DEFAULT AS IDENTITY.
    for table in &preflight.tables {
        if let Some(id_col) = table.identity_column {
            sync_identity_sequence(&mut tx, table.name, id_col).await?;
        }
    }

    // Record `imported` cutover state atomically with the data transfer.
    let initial_cutover = CutoverRecord {
        transfer_id: transfer_id.clone(),
        state: CutoverPhase::Imported,
        source_fingerprint: snapshot.source_fingerprint().to_owned(),
        mapping_fingerprint: preflight.mapping_fingerprint.clone(),
        source_schema_version: preflight.source_schema_version,
        target_schema_version: TARGET_SCHEMA_VERSION,
        target_database: preflight.target_database.clone(),
        entity_summary_json: "[]".to_owned(),
        imported_at,
        validated_at: None,
        writes_enabled_at: None,
        operator_id: None,
    };
    record_imported_in_tx(&mut tx, &initial_cutover)
        .await
        .map_err(|m| ImportError::new("cutover_record_failed", m))?;

    // Reconcile 100% inside the same transaction before committing!
    let outcome: ReconciliationOutcome = reconcile_all_tables(
        snapshot.pool(),
        &mut tx,
        &preflight.tables,
        preflight.source_schema_version,
    )
    .await
    .map_err(|e| ImportError::new(e.code, e.message))?;

    if !outcome.all_matched {
        return Err(ImportError::new(
            "reconciliation_mismatch",
            outcome
                .mismatch_summary
                .unwrap_or_else(|| "Post-import reconciliation failed".into()),
        ));
    }

    let summary_json = serde_json::to_string(&outcome.entities).map_err(|_| {
        ImportError::new(
            "summary_serialization_failed",
            "Failed serializing entity reconciliation summary",
        )
    })?;
    let validated_at = now_rfc3339();
    mark_validated_in_tx(&mut tx, &summary_json, &validated_at)
        .await
        .map_err(|m| ImportError::new("cutover_validate_failed", m))?;

    // Explicitly validate all deferred constraints right before commit.
    sqlx::query("SET CONSTRAINTS ALL IMMEDIATE")
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ImportError::new(
                "deferred_constraint_violation",
                "Deferred foreign key constraints failed validation before commit",
            )
        })?;

    if options.fail_before_commit {
        // Explicit rollback on simulated pre-commit failure (T008).
        let _ = tx.rollback().await;
        return Err(ImportError::new(
            "simulated_pre_commit_failure",
            "Simulated pre-commit failure triggered; transaction rolled back cleanly",
        ));
    }

    tx.commit().await.map_err(|_| {
        ImportError::new(
            "target_tx_commit_failed",
            "Failed committing PostgreSQL import transaction",
        )
    })?;

    let manifest = PrivateFingerprintManifest {
        transfer_id: transfer_id.clone(),
        source_fingerprint: snapshot.source_fingerprint().to_owned(),
        mapping_fingerprint: preflight.mapping_fingerprint.clone(),
        source_schema_version: preflight.source_schema_version,
        target_schema_version: TARGET_SCHEMA_VERSION,
        tables: outcome.table_fingerprints,
    };

    Ok(ImportResult {
        transfer_id,
        cutover_state: CutoverPhase::Validated,
        idempotent_replay: false,
        import_ms: started.elapsed().as_millis() as u64,
        reconcile_ms: outcome.reconcile_ms,
        entities: outcome.entities,
        manifest,
    })
}

async fn insert_table_rows(
    pg: &mut PgConnection,
    table: &TableSpec,
    schema_version: i64,
    rows: &[TypedRow],
) -> Result<(), ImportError> {
    let cols = table.columns_for_version(schema_version);
    let col_list = cols
        .iter()
        .map(|c| format!("\"{}\"", c.name))
        .collect::<Vec<_>>()
        .join(", ");

    // Insert row-by-row with typed bindings to preserve exact NULL/""/bool/int/bytes fidelity
    // and trigger clean constraint enforcement per row.
    for row in rows {
        let mut qb: QueryBuilder<Postgres> =
            QueryBuilder::new(format!("INSERT INTO \"{}\" ({col_list}) VALUES (", table.name));
        let mut separated = qb.separated(", ");
        for value in &row.values {
            match value {
                TypedValue::Null => {
                    separated.push("NULL");
                }
                TypedValue::Text(v) => {
                    separated.push_bind(v.as_str());
                }
                TypedValue::Bool(v) => {
                    separated.push_bind(*v);
                }
                TypedValue::Int32(v) => {
                    separated.push_bind(*v);
                }
                TypedValue::Int64(v) => {
                    separated.push_bind(*v);
                }
                TypedValue::Bytes(v) => {
                    separated.push_bind(v.as_slice());
                }
            }
        }
        qb.push(")");
        qb.build().execute(&mut *pg).await.map_err(|err| {
            let code = err
                .as_database_error()
                .and_then(|e| e.code())
                .map(|c| c.into_owned())
                .unwrap_or_else(|| "unknown".to_owned());
            ImportError::new(
                "target_insert_failed",
                format!(
                    "Failed inserting row into PostgreSQL table {} (sqlstate={code})",
                    table.name
                ),
            )
        })?;
    }
    Ok(())
}

async fn sync_identity_sequence(
    pg: &mut PgConnection,
    table: &str,
    column: &str,
) -> Result<(), ImportError> {
    let sql = format!(
        "SELECT setval(
            pg_get_serial_sequence('{table}', '{column}'),
            COALESCE((SELECT max(\"{column}\") FROM \"{table}\"), 1),
            (SELECT count(*) > 0 FROM \"{table}\")
        )"
    );
    sqlx::query(&sql).execute(&mut *pg).await.map_err(|_| {
        ImportError::new(
            "sequence_sync_failed",
            format!("Failed synchronizing identity sequence for {table}.{column}"),
        )
    })?;
    Ok(())
}
