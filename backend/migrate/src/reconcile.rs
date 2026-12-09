use crate::mapping::{
    ColumnKind, TableSpec, TypedRow, TypedValue, digest_table_rows, read_sqlite_table_rows,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, Row, SqlitePool, ValueRef};
use std::time::Instant;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityReconciliation {
    pub table: String,
    pub source_rows: i64,
    pub target_rows: i64,
    pub matched: bool,
    pub pk_digest_matched: bool,
    pub content_digest_matched: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateTableFingerprint {
    pub table: String,
    pub row_count: i64,
    pub pk_digest_sha256: String,
    pub content_digest_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateFingerprintManifest {
    pub transfer_id: String,
    pub source_fingerprint: String,
    pub mapping_fingerprint: String,
    pub source_schema_version: i64,
    pub target_schema_version: i64,
    pub tables: Vec<PrivateTableFingerprint>,
}

#[derive(Debug)]
pub struct ReconciliationOutcome {
    pub entities: Vec<EntityReconciliation>,
    pub table_fingerprints: Vec<PrivateTableFingerprint>,
    pub all_matched: bool,
    pub mismatch_summary: Option<String>,
    pub reconcile_ms: u64,
}

#[derive(Debug)]
pub struct ReconcileError {
    pub code: &'static str,
    pub message: String,
}

impl ReconcileError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ReconcileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ReconcileError {}

/// Reconciles 100% of applicable business tables between the read-only SQLite snapshot
/// and the target PostgreSQL connection (works both inside an open transaction and read-only).
pub async fn reconcile_all_tables(
    sqlite: &SqlitePool,
    pg: &mut PgConnection,
    tables: &[&'static TableSpec],
    source_schema_version: i64,
) -> Result<ReconciliationOutcome, ReconcileError> {
    let started = Instant::now();
    let mut entities = Vec::with_capacity(tables.len());
    let mut fingerprints = Vec::with_capacity(tables.len());
    let mut mismatches = Vec::new();

    for table in tables {
        let src_rows = read_sqlite_table_rows(sqlite, table, source_schema_version)
            .await
            .map_err(|e| ReconcileError::new(e.code, e.message))?;
        let dst_rows = read_postgres_table_rows(pg, table, source_schema_version).await?;

        let (src_pk_digest, src_content_digest) =
            digest_table_rows(table, source_schema_version, &src_rows);
        let (dst_pk_digest, dst_content_digest) =
            digest_table_rows(table, source_schema_version, &dst_rows);

        let count_ok = src_rows.len() == dst_rows.len();
        let pk_ok = src_pk_digest == dst_pk_digest;
        let content_ok = src_content_digest == dst_content_digest;
        let matched = count_ok && pk_ok && content_ok;

        if !matched {
            mismatches.push(format!(
                "{}(src={},dst={},pk_ok={},content_ok={})",
                table.name,
                src_rows.len(),
                dst_rows.len(),
                pk_ok,
                content_ok
            ));
        }

        entities.push(EntityReconciliation {
            table: table.name.to_owned(),
            source_rows: src_rows.len() as i64,
            target_rows: dst_rows.len() as i64,
            matched,
            pk_digest_matched: pk_ok,
            content_digest_matched: content_ok,
        });

        fingerprints.push(PrivateTableFingerprint {
            table: table.name.to_owned(),
            row_count: dst_rows.len() as i64,
            pk_digest_sha256: dst_pk_digest,
            content_digest_sha256: dst_content_digest,
        });
    }

    // Verify key relational & sequence invariants on target PostgreSQL.
    verify_postgres_relational_invariants(pg).await?;

    let reconcile_ms = started.elapsed().as_millis() as u64;
    let all_matched = mismatches.is_empty();
    let mismatch_summary = if mismatches.is_empty() {
        None
    } else {
        Some(format!("Reconciliation mismatch in: {}", mismatches.join(", ")))
    };

    Ok(ReconciliationOutcome {
        entities,
        table_fingerprints: fingerprints,
        all_matched,
        mismatch_summary,
        reconcile_ms,
    })
}

async fn read_postgres_table_rows(
    pg: &mut PgConnection,
    table: &TableSpec,
    schema_version: i64,
) -> Result<Vec<TypedRow>, ReconcileError> {
    let cols = table.columns_for_version(schema_version);
    let col_list = cols
        .iter()
        .map(|c| format!("\"{}\"", c.name))
        .collect::<Vec<_>>()
        .join(", ");

    // Use C collation for text PK ordering so byte-order sorting matches SQLite BINARY order.
    let order_by = table
        .primary_key
        .iter()
        .map(|pk| {
            let is_text = cols
                .iter()
                .find(|c| c.name == *pk)
                .is_some_and(|c| c.kind == ColumnKind::Text);
            if is_text {
                format!("\"{pk}\" COLLATE \"C\" ASC")
            } else {
                format!("\"{pk}\" ASC")
            }
        })
        .collect::<Vec<_>>()
        .join(", ");

    let query = format!(
        "SELECT {col_list} FROM \"{}\" ORDER BY {order_by}",
        table.name
    );
    let rows = sqlx::query(&query)
        .fetch_all(&mut *pg)
        .await
        .map_err(|_| {
            ReconcileError::new(
                "target_table_read_failed",
                format!("Failed reading rows from PostgreSQL table {}", table.name),
            )
        })?;

    let mut typed_rows = Vec::with_capacity(rows.len());
    for row in rows {
        let mut values = Vec::with_capacity(cols.len());
        for (idx, col) in cols.iter().enumerate() {
            let raw = row.try_get_raw(idx).map_err(|_| {
                ReconcileError::new(
                    "target_value_read_failed",
                    format!("Failed reading PostgreSQL {}.{}", table.name, col.name),
                )
            })?;
            if raw.is_null() {
                values.push(TypedValue::Null);
                continue;
            }
            let value = match col.kind {
                ColumnKind::Text => TypedValue::Text(row.try_get::<String, _>(idx).map_err(|_| {
                    ReconcileError::new(
                        "target_type_mismatch",
                        format!("Expected TEXT in PostgreSQL {}.{}", table.name, col.name),
                    )
                })?),
                ColumnKind::Bool => TypedValue::Bool(row.try_get::<bool, _>(idx).map_err(|_| {
                    ReconcileError::new(
                        "target_type_mismatch",
                        format!("Expected BOOLEAN in PostgreSQL {}.{}", table.name, col.name),
                    )
                })?),
                ColumnKind::Int32 => TypedValue::Int32(row.try_get::<i32, _>(idx).map_err(|_| {
                    ReconcileError::new(
                        "target_type_mismatch",
                        format!("Expected INTEGER in PostgreSQL {}.{}", table.name, col.name),
                    )
                })?),
                ColumnKind::Int64 => TypedValue::Int64(row.try_get::<i64, _>(idx).map_err(|_| {
                    ReconcileError::new(
                        "target_type_mismatch",
                        format!("Expected BIGINT in PostgreSQL {}.{}", table.name, col.name),
                    )
                })?),
                ColumnKind::Bytes => TypedValue::Bytes(row.try_get::<Vec<u8>, _>(idx).map_err(|_| {
                    ReconcileError::new(
                        "target_type_mismatch",
                        format!("Expected BYTEA in PostgreSQL {}.{}", table.name, col.name),
                    )
                })?),
            };
            values.push(value);
        }
        typed_rows.push(TypedRow { values });
    }
    Ok(typed_rows)
}

async fn verify_postgres_relational_invariants(pg: &mut PgConnection) -> Result<(), ReconcileError> {
    let checks: &[(&str, &str)] = &[
        (
            "head_revision_scope",
            "SELECT count(*) FROM records r
             LEFT JOIN revisions v ON v.id = r.head_revision_id AND v.record_id = r.id
             WHERE v.id IS NULL",
        ),
        (
            "record_project_client_scope",
            "SELECT count(*) FROM records r
             JOIN projects p ON p.id = r.project_id
             WHERE p.client_id IS DISTINCT FROM r.client_id",
        ),
        (
            "source_reference_wiki_scope",
            "SELECT count(*) FROM source_references sr
             JOIN revisions v ON v.id = sr.revision_id
             JOIN records r ON r.id = v.record_id
             JOIN original_sources s ON s.id = sr.source_id
             WHERE s.wiki_id <> r.wiki_id",
        ),
        (
            "record_link_wiki_scope",
            "SELECT count(*) FROM record_links l
             JOIN records a ON a.id = l.source_record_id
             JOIN records b ON b.id = l.target_record_id
             WHERE a.wiki_id <> b.wiki_id",
        ),
        (
            "technical_author_isolation",
            "SELECT count(*) FROM insight_principals p
             JOIN users u ON u.id = p.author_id
             WHERE NOT u.insight_technical_author OR u.active OR u.role <> 'programmer'",
        ),
    ];

    for (name, sql) in checks {
        let violations: i64 = sqlx::query_scalar(sql)
            .fetch_one(&mut *pg)
            .await
            .map_err(|_| {
                ReconcileError::new(
                    "relational_invariant_check_failed",
                    format!("Failed executing relational invariant check '{name}'"),
                )
            })?;
        if violations > 0 {
            return Err(ReconcileError::new(
                "relational_invariant_violation",
                format!("Relational invariant '{name}' failed with {violations} violation(s)"),
            ));
        }
    }

    // Check identity sequence alignment for knowledge_reviews and wiki_events.
    for table in ["knowledge_reviews", "wiki_events"] {
        let max_seq: Option<i64> =
            sqlx::query_scalar(&format!("SELECT max(sequence) FROM \"{table}\""))
                .fetch_one(&mut *pg)
                .await
                .map_err(|_| {
                    ReconcileError::new(
                        "sequence_check_failed",
                        format!("Failed reading max sequence for {table}"),
                    )
                })?;
        if let Some(max_val) = max_seq {
            let seq_name: String = sqlx::query_scalar(&format!(
                "SELECT pg_get_serial_sequence('{table}', 'sequence')::text"
            ))
            .fetch_one(&mut *pg)
            .await
            .map_err(|_| {
                ReconcileError::new(
                    "sequence_check_failed",
                    format!("Failed resolving identity sequence for {table}"),
                )
            })?;
            let (last_value, is_called): (i64, bool) = sqlx::query_as(&format!(
                "SELECT last_value, is_called FROM {seq_name}"
            ))
            .fetch_one(&mut *pg)
            .await
            .map_err(|_| {
                ReconcileError::new(
                    "sequence_check_failed",
                    format!("Failed reading sequence state for {table}"),
                )
            })?;
            if !is_called || last_value < max_val {
                return Err(ReconcileError::new(
                    "sequence_out_of_sync",
                    format!("Identity sequence for {table} is behind imported max sequence"),
                ));
            }
        }
    }

    Ok(())
}
