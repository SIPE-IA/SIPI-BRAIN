use crate::cutover_state::{CutoverPhase, CutoverRecord, read_cutover_state};
use crate::mapping::{
    BUSINESS_TABLES, TableSpec, mapping_fingerprint, validate_source_schema_classification,
};
use crate::snapshot::ConsistentSnapshot;
use sqlx::{PgPool, Row};
use std::collections::{BTreeMap, HashSet};

pub const REQUIRED_PGVECTOR_VERSION: &str = "0.8.7";

#[derive(Debug, Clone, Copy)]
struct KnownMigration {
    version: i64,
    sha384_lf: &'static str,
    sha384_crlf: &'static str,
}

const MIGRATIONS_0001_TO_0013: &[KnownMigration] = &[
    KnownMigration {
        version: 1,
        sha384_lf: "31de8b38499475ae9c56a1462a48e03395fb36b99d0745b467ad97c9423568b3ce7225158031209003e90196d1f31fcf",
        sha384_crlf: "8c54ddda9aed3c341316bc0a63cbb9495e6c2fdc3f16ead8bad1082736dc568b1ff09b3a454cf6c7963f44cc2639053c",
    },
    KnownMigration {
        version: 2,
        sha384_lf: "64738cf3e239ece298d6b74380bf5862d1b8b4f8a94339dc20c4d0ae96ea5a271bc0827f4eec12d520921167b6bd8c2b",
        sha384_crlf: "d91b11b59d53f9ff4fdb72dbe12fc68fbc5a3531a4a60235e98c2324ce1e33305cb2626690807751a725ac73167e4225",
    },
    KnownMigration {
        version: 3,
        sha384_lf: "59677e90c100cbcf42169fa83fb6d3681d1592e46d01daa0db4839b72d4e660aa6ef8b84851b73440ad57cb0b196220f",
        sha384_crlf: "abb98b14da9b906b0e9119d31156504db25f6385d8c320a5957757ce77e7e89f5b1a1bf4ca052d1e82cdee93ff1e6502",
    },
    KnownMigration {
        version: 4,
        sha384_lf: "180256414e62705f78ce662448e58be4e118aa4a02c29424507fd1333a9e245cd95d8a36e09f2d416b711da130ff5676",
        sha384_crlf: "32d1dac32a0e7da2fd44bb17506054a5411a68c2eb7ecfddf219ba6de90287e5d361dfd8abf531e1af13583acb115a1c",
    },
    KnownMigration {
        version: 5,
        sha384_lf: "398aa9418d4b921a2fe43747edbdb2efe2af37e1a1b85f7a55b6c38797cbaa1bef2d8f4ca64fe2bde0594f6d3de489c7",
        sha384_crlf: "0cf7b87ebd7bef148823d51bfdd0d76cbe82bc2c5848b8b5aaad3e8f8ff4843577d7451f287b636bb1bedafb04bef62f",
    },
    KnownMigration {
        version: 6,
        sha384_lf: "dc596d77870d10e713f297dd86af76ce4b94e52502dc8b4ff2c666c35cdf74d757dceb92884b7705594bf898c6013362",
        sha384_crlf: "5287f13b75bea361174b9bc01eabb92a4ddce181f302b5e28ad64329645d71713c640966fd51cfdad9ddc16f7e969abd",
    },
    KnownMigration {
        version: 7,
        sha384_lf: "7709abf8be8ef4cc16d7b7822c2bbfc1add40358228e833af94226dc686af2e05b7cdbdb75d3f6d64a8db8c0dffed945",
        sha384_crlf: "ef2391e27eb4512a66eb1cab842f133311be539883e31a9b8c041d694784ed98acb34eebf09795a37bf66098ad669461",
    },
    KnownMigration {
        version: 9,
        sha384_lf: "01a82c6f7a0b24cd6c0c4113393bde361dff3dc978e1407c5d86ca1cf29aed37fec3eb2704c1693621c6ca92d2ade89d",
        sha384_crlf: "8b48824ba8ffb14c2c9bfbbc8ef8f4ae4a2d3942de99557ef27161f48c409fa12698ad51bb5a278544c3c073d57adfae",
    },
    KnownMigration {
        version: 10,
        sha384_lf: "af4e407999a9b4c6b6ea059a603a1f1568377a0f71be4917666706f10d17ce5df2840f50b54dcc26fec8dd2a21f8d57a",
        sha384_crlf: "b4bf045975b26a1daaa862d15eb9ef84f904c66d6f1da0e44edc796d180ae99eba76be1dded2875a0322ba4b002ab0ea",
    },
    KnownMigration {
        version: 12,
        sha384_lf: "a5e46a94693d9d98e87bdf8aea5f865de3560686636d8b85c97802bcea1147790a997c3b970e8c9161d11c160fe7e68d",
        sha384_crlf: "25bf8445674dee68150b3d7b771a5c847b7843edef052836cf4b3d79d93bc97c1d31531900ffa0ca3e2b9df6d4864fcb",
    },
    KnownMigration {
        version: 13,
        sha384_lf: "8c93cf7596f6b029b4b62cc1f5dc0579346d8a5c928029dcc38bc0de46e07392056fda2c3434a098c77f5baa23607665",
        sha384_crlf: "5d73fb9391639d603d26065d7b732313e903fa1f41782b0034da0d8687a558988877e53cbd6237f8ab81e65a5bc454df",
    },
];

const MIGRATIONS_0014_TO_0021: &[KnownMigration] = &[
    KnownMigration {
        version: 14,
        sha384_lf: "f76c9f160561fafb5016d92a92b9f5eae45207303a284bd97ca51e391ad1520307426aff02eceb38a25e44c27877069b",
        sha384_crlf: "cdb76c323110045e100ec473c1708520fae5b10f2836a7e9dcf69b0a663d7904eb0f1c5ad6ec9137da03aeae7dd3b298",
    },
    KnownMigration {
        version: 15,
        sha384_lf: "776d34274af34ba57496a71dfd701c0f62401e45002380af8959026150dc71e867d99dd9cab1e8ee75d5cebba18d58ed",
        sha384_crlf: "8e43dd1fdd8fb6302eaf2e3f3d02d64cd60b99d6a617bd787e458108d0fafd2b09fd673a2950a94482f39bf3059893b5",
    },
    KnownMigration {
        version: 16,
        sha384_lf: "8721e313250766aa223620c3e8850279de81848689868f510f61ab2ef23546f56d3561899599fceee49afd5600b20042",
        sha384_crlf: "296192dbf02c1e4871ef9a73f03d4d8ef8c6d7d5b1a7e3640e57e48cc6d131a132fba4f771c4a429e4d37f3b12be5527",
    },
    KnownMigration {
        version: 17,
        sha384_lf: "cef56dba14fe316cd37c77968b311ce44d216ae6823a2bd795574a7364e9a4dc9c92ebddddcd6343fb39b616f88ca4be",
        sha384_crlf: "e797ae173e0ca9111f91ac01c0e8827c3b2a7acc791971d5a506a8039a498751dae28e380e960259266aa1cd52b75f93",
    },
    KnownMigration {
        version: 18,
        sha384_lf: "89dc13387735e9236e25709a6577e5176b90112627fa2b4ae96bbad7e8dc4efd52fa01b49b71cf17fdc5c17022f5c536",
        sha384_crlf: "02b5920cd6c0aced113fc9e75e2d2c6e57fe33e54e16750848670e5cc8eff2d1e6018af4dda0db3d47fd2146d52a6138",
    },
    KnownMigration {
        version: 19,
        sha384_lf: "5b17044bb30e9e98ecef2a04348e9b1ec3e990adbd64ba3abf8e6ef6f7bd875ad407e96e09b0ee82e859ab2a8c1c315a",
        sha384_crlf: "68775998ecca20e7d26f92a116ae8f611f7f29303f88ad4bd2123df9ae3e8df04ca086e937728c9bc2e7fd2fa0e92367",
    },
    KnownMigration {
        version: 20,
        sha384_lf: "2d9df696035df304f74f2509820e5312b3c43e945078fec7f5af726847099b0b4cdc900aed35da8db6cd4f9eab8194db",
        sha384_crlf: "7b24f71e5593ab5c1d6292c881b7740ccba57c129f163702462afa52188375b132616eb0263604a62826c9289f3bb7fc",
    },
    KnownMigration {
        version: 21,
        sha384_lf: "a54b43b9948d06117a187b468f5d7042d0749a73c24c96444d39d6d4c597a53b2781f91392e1e5db1a3a61d8239d48f7",
        sha384_crlf: "5476a44b62254a4b3cf35cccd274059e8d3babdffa2e2202c0507c21b1b9c4894267035f7838bb1f9f7e6d582b6f82a7",
    },
];

#[derive(Debug)]
pub struct PreflightError {
    pub code: &'static str,
    pub message: String,
    pub legacy_unmarked_technical_authors_count: i64,
}

impl PreflightError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            legacy_unmarked_technical_authors_count: 0,
        }
    }

    pub fn with_legacy_authors(mut self, count: i64) -> Self {
        self.legacy_unmarked_technical_authors_count = count;
        self
    }
}

impl std::fmt::Display for PreflightError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for PreflightError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetDisposition {
    FreshEmpty,
    SameFingerprintExisting(CutoverRecord),
}

#[derive(Debug)]
pub struct PreflightResult {
    pub source_schema_version: i64,
    pub mapping_fingerprint: String,
    pub target_database: String,
    pub pgvector_version: String,
    pub empty_source: bool,
    pub source_row_counts: BTreeMap<String, i64>,
    pub tables: Vec<&'static TableSpec>,
    pub target_disposition: TargetDisposition,
}

/// Read-only preflight validation of both the SQLite snapshot and target PostgreSQL database.
/// Never writes to either source or destination.
pub async fn run_preflight(
    snapshot: &ConsistentSnapshot,
    pg: &PgPool,
    allow_writes_enabled_read: bool,
) -> Result<PreflightResult, PreflightError> {
    let sqlite = snapshot.pool();

    // 1. SQLite physical integrity check.
    let integrity_rows: Vec<String> = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_all(sqlite)
        .await
        .map_err(|_| {
            PreflightError::new(
                "source_integrity_check_failed",
                "Failed executing PRAGMA integrity_check on SQLite snapshot",
            )
        })?;
    if integrity_rows.len() != 1 || integrity_rows[0] != "ok" {
        return Err(PreflightError::new(
            "source_corrupt",
            "SQLite PRAGMA integrity_check did not return ok",
        ));
    }

    // 2. SQLite foreign key integrity check.
    let fk_violations = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(sqlite)
        .await
        .map_err(|_| {
            PreflightError::new(
                "source_fk_check_failed",
                "Failed executing PRAGMA foreign_key_check on SQLite snapshot",
            )
        })?;
    if !fk_violations.is_empty() {
        return Err(PreflightError::new(
            "source_foreign_key_violation",
            format!(
                "SQLite snapshot contains {} foreign key violation(s)",
                fk_violations.len()
            ),
        ));
    }

    // 3. Validate `_sqlx_migrations` against exact supported baselines (0013 or 0021).
    let source_schema_version = validate_sqlite_migrations(sqlite).await?;

    // 4. Exhaustive table & column classification via mapping manifest.
    let tables = validate_source_schema_classification(sqlite, source_schema_version)
        .await
        .map_err(|e| PreflightError::new(e.code, e.message))?;
    let mapping_fp = mapping_fingerprint(source_schema_version);

    // 5. Detect legacy unmarked technical authors without ever granting access.
    let legacy_unmarked: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM insight_principals p
         JOIN users u ON u.id = p.author_id
         WHERE u.insight_technical_author = 0",
    )
    .fetch_one(sqlite)
    .await
    .map_err(|_| {
        PreflightError::new(
            "source_technical_author_check_failed",
            "Failed verifying insight technical author invariants",
        )
    })?;
    if legacy_unmarked > 0 {
        return Err(PreflightError::new(
            "legacy_unmarked_technical_author",
            format!(
                "Detected {legacy_unmarked} legacy insight principal(s) bound to unmarked technical author(s); refusing to infer or grant access"
            ),
        )
        .with_legacy_authors(legacy_unmarked));
    }

    let invalid_technical_flag: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM users
         WHERE insight_technical_author = 1 AND (active != 0 OR role != 'programmer')",
    )
    .fetch_one(sqlite)
    .await
    .map_err(|_| {
        PreflightError::new(
            "source_technical_author_check_failed",
            "Failed verifying technical author inactivity invariant",
        )
    })?;
    if invalid_technical_flag > 0 {
        return Err(PreflightError::new(
            "invalid_technical_author_state",
            "Detected technical author marked active or with non-programmer role",
        ));
    }

    // 6. Inspect business table row counts (detects empty source without inventing rows).
    let mut source_row_counts = BTreeMap::new();
    let mut total_business_rows: i64 = 0;
    for table in &tables {
        let count: i64 =
            sqlx::query_scalar(&format!("SELECT count(*) FROM \"{}\"", table.name))
                .fetch_one(sqlite)
                .await
                .map_err(|_| {
                    PreflightError::new(
                        "source_count_failed",
                        format!("Failed counting rows in SQLite table {}", table.name),
                    )
                })?;
        // For 0019+ sources, default unmodified governance rules still count as stored rows;
        // empty_source reflects zero rows across all non-seeded tables (or all tables for 0013).
        if table.name != "layer_governance_rules" {
            total_business_rows += count;
        } else if source_schema_version < 19 {
            total_business_rows += count;
        }
        source_row_counts.insert(table.name.to_owned(), count);
    }
    let empty_source = total_business_rows == 0;

    // 7. Verify PostgreSQL server version, pgvector extension, and functional vector operator.
    let (target_database, pg_major_num): (String, String) = sqlx::query_as(
        "SELECT current_database()::text, current_setting('server_version_num')::text",
    )
    .fetch_one(pg)
    .await
    .map_err(|_| {
        PreflightError::new(
            "target_connection_failed",
            "Failed querying target PostgreSQL database metadata",
        )
    })?;
    let major: i64 = pg_major_num.parse::<i64>().unwrap_or(0) / 10_000;
    if major < 18 {
        return Err(PreflightError::new(
            "unsupported_postgres_version",
            format!("Target PostgreSQL major version {major} is below required 18"),
        ));
    }

    let pgvector_check: Option<(String, f64)> = sqlx::query_as(
        "SELECT extversion::text, ('[1,0]'::vector <-> '[0,0]'::vector)::double precision
         FROM pg_extension
         WHERE extname = 'vector'",
    )
    .fetch_optional(pg)
    .await
    .map_err(|_| {
        PreflightError::new(
            "pgvector_check_failed",
            "Failed checking pgvector extension in target PostgreSQL",
        )
    })?;
    let (pgvector_version, distance) = pgvector_check.ok_or_else(|| {
        PreflightError::new(
            "pgvector_missing",
            "Required PostgreSQL extension 'vector' is not installed in target database",
        )
    })?;
    if !pgvector_version.starts_with("0.8.") || (distance - 1.0).abs() > f64::EPSILON {
        return Err(PreflightError::new(
            "pgvector_incompatible",
            format!("Unexpected pgvector version ({pgvector_version}) or distance check failure"),
        ));
    }

    // 8. Verify target database is dedicated and inspect cutover state (strictly read-only).
    let target_disposition = inspect_target_disposition(
        pg,
        snapshot.source_fingerprint(),
        &mapping_fp,
        allow_writes_enabled_read,
    )
    .await?;

    Ok(PreflightResult {
        source_schema_version,
        mapping_fingerprint: mapping_fp,
        target_database,
        pgvector_version,
        empty_source,
        source_row_counts,
        tables,
        target_disposition,
    })
}

async fn validate_sqlite_migrations(sqlite: &sqlx::SqlitePool) -> Result<i64, PreflightError> {
    let has_ledger: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_one(sqlite)
    .await
    .map_err(|_| {
        PreflightError::new(
            "source_ledger_missing",
            "Failed inspecting _sqlx_migrations table in SQLite source",
        )
    })?;
    if has_ledger == 0 {
        return Err(PreflightError::new(
            "unsupported_schema_version",
            "SQLite source is missing _sqlx_migrations ledger",
        ));
    }

    let rows = sqlx::query(
        "SELECT version, success, lower(hex(checksum)) AS checksum_hex
         FROM _sqlx_migrations
         ORDER BY version ASC",
    )
    .fetch_all(sqlite)
    .await
    .map_err(|_| {
        PreflightError::new(
            "source_ledger_read_failed",
            "Failed reading _sqlx_migrations ledger from SQLite source",
        )
    })?;

    let mut applied = Vec::with_capacity(rows.len());
    for row in rows {
        let version: i64 = row.get("version");
        let success: i64 = row.get("success");
        let checksum_hex: String = row.get("checksum_hex");
        if success != 1 {
            return Err(PreflightError::new(
                "source_failed_migration",
                format!("SQLite source has unsuccessful migration version {version}"),
            ));
        }
        applied.push((version, checksum_hex));
    }

    let baseline_0013: Vec<KnownMigration> = MIGRATIONS_0001_TO_0013.to_vec();
    let mut baseline_0021: Vec<KnownMigration> = MIGRATIONS_0001_TO_0013.to_vec();
    baseline_0021.extend_from_slice(MIGRATIONS_0014_TO_0021);

    if matches_migration_baseline(&applied, &baseline_0013) {
        return Ok(13);
    }
    if matches_migration_baseline(&applied, &baseline_0021) {
        return Ok(21);
    }

    let max_version = applied.last().map(|(v, _)| *v).unwrap_or(0);
    Err(PreflightError::new(
        "unsupported_schema_version",
        format!(
            "SQLite migration ledger (max version {max_version}, count {}) does not match supported schema baselines (0013 or 0021)",
            applied.len()
        ),
    ))
}

fn matches_migration_baseline(applied: &[(i64, String)], expected: &[KnownMigration]) -> bool {
    if applied.len() != expected.len() {
        return false;
    }
    applied.iter().zip(expected.iter()).all(|((ver, hex), exp)| {
        *ver == exp.version && (hex == exp.sha384_lf || hex == exp.sha384_crlf)
    })
}

async fn inspect_target_disposition(
    pg: &PgPool,
    source_fingerprint: &str,
    mapping_fp: &str,
    allow_writes_enabled_read: bool,
) -> Result<TargetDisposition, PreflightError> {
    let public_tables: Vec<String> = sqlx::query_scalar(
        "SELECT tablename::text FROM pg_tables WHERE schemaname = 'public' ORDER BY tablename",
    )
    .fetch_all(pg)
    .await
    .map_err(|_| {
        PreflightError::new(
            "target_schema_read_failed",
            "Failed listing public tables in target PostgreSQL",
        )
    })?;

    if public_tables.is_empty() {
        return Ok(TargetDisposition::FreshEmpty);
    }

    let mut allowed: HashSet<&str> = BUSINESS_TABLES.iter().map(|t| t.name).collect();
    allowed.insert("_sqlx_migrations");
    allowed.insert("migration_cutover_state");
    allowed.insert("tower_sessions");
    allowed.insert("semantic_profiles");
    allowed.insert("semantic_index_jobs");
    allowed.insert("semantic_embeddings");
    allowed.insert("semantic_activation_state");
    allowed.insert("tech_entities");
    allowed.insert("tech_entity_sources");
    allowed.insert("tech_dependency_edges");
    allowed.insert("tech_dependency_edge_sources");
    allowed.insert("tech_dependency_disputes");
    allowed.insert("tech_entity_knowledge_links");
    allowed.insert("tech_graph_submissions");

    for table in &public_tables {
        if !allowed.contains(table.as_str()) {
            return Err(PreflightError::new(
                "foreign_target_database",
                format!(
                    "Target PostgreSQL database contains unexpected foreign table '{table}'; refusing to use non-dedicated database"
                ),
            ));
        }
    }

    let existing_cutover = read_cutover_state(pg)
        .await
        .map_err(|m| PreflightError::new("cutover_state_read_failed", m))?;

    if let Some(record) = existing_cutover {
        if record.state == CutoverPhase::WritesEnabled && !allow_writes_enabled_read {
            return Err(PreflightError::new(
                "already_promoted_writes_enabled",
                "Target database has already been promoted to writes_enabled; refusing further import operations",
            ));
        }
        if record.source_fingerprint != source_fingerprint
            || record.mapping_fingerprint != mapping_fp
        {
            return Err(PreflightError::new(
                "fingerprint_mismatch",
                "Target database belongs to a different transfer fingerprint; refusing to overwrite or mix transfers",
            ));
        }
        return Ok(TargetDisposition::SameFingerprintExisting(record));
    }

    // No cutover record yet: ensure every existing business table is empty
    // (allowing only the 3 unmodified default layer_governance_rules rows seeded by migration 0004).
    let existing_set: HashSet<&str> = public_tables.iter().map(|s| s.as_str()).collect();
    for table in BUSINESS_TABLES {
        if !existing_set.contains(table.name) {
            continue;
        }
        let count: i64 =
            sqlx::query_scalar(&format!("SELECT count(*) FROM \"{}\"", table.name))
                .fetch_one(pg)
                .await
                .map_err(|_| {
                    PreflightError::new(
                        "target_count_failed",
                        format!("Failed checking row count in target table {}", table.name),
                    )
                })?;
        if count == 0 {
            continue;
        }
        if table.name == "layer_governance_rules" && count == 3 {
            let untouched_defaults: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM layer_governance_rules
                 WHERE updated_by IS NULL
                   AND updated_at = '2026-12-08T00:00:00Z'
                   AND layer_key IN ('llmwiki_company', 'depthwiki_private', 'depthwiki_global')",
            )
            .fetch_one(pg)
            .await
            .map_err(|_| {
                PreflightError::new(
                    "target_count_failed",
                    "Failed verifying default seed rows in layer_governance_rules",
                )
            })?;
            if untouched_defaults == 3 {
                continue;
            }
        }
        return Err(PreflightError::new(
            "target_not_empty",
            format!(
                "Target PostgreSQL database already contains {count} unmanaged row(s) in '{}'",
                table.name
            ),
        ));
    }

    Ok(TargetDisposition::FreshEmpty)
}
