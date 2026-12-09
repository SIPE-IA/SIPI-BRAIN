mod common;

use common::{DisposableTarget, FixtureSources};
use sipibrain_migrate::MigrationReport;
use sipibrain_migrate::snapshot::hash_file_sha256;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn migrate_bin() -> &'static str {
    env!("CARGO_BIN_EXE_sipibrain-migrate")
}

fn assert_no_secrets_or_row_content(text: &str, dsn: &str, password: &str) {
    for forbidden in [
        dsn,
        password,
        "postgresql://",
        "postgres://",
        "not-a-password-hash",
        "Synthetic requisito: sofá",
        "Synthetic private content",
        "Synthetic original",
    ] {
        assert!(
            !text.contains(forbidden),
            "Sensitive or row-content value leaked in output/report: {forbidden}"
        );
    }
}

#[tokio::test]
async fn preflight_import_verify_cli_contract_and_no_secrets_leaked() {
    let fixtures = FixtureSources::generate();
    let target = DisposableTarget::start().await.unwrap();
    let workdir = TempDir::new().unwrap();
    let source = fixtures.path("representative.db");
    let source_hash_before = hash_file_sha256(&source).unwrap();

    // 1. Missing SIPIBRAIN_DATABASE_URL returns exit code 2 without secrets.
    let report_missing = workdir.path().join("missing-dsn.json");
    let out = Command::new(migrate_bin())
        .args(["preflight", "--source"])
        .arg(&source)
        .arg("--report")
        .arg(&report_missing)
        .env_remove("SIPIBRAIN_DATABASE_URL")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let rep: MigrationReport =
        serde_json::from_str(&fs::read_to_string(&report_missing).unwrap()).unwrap();
    assert_eq!(rep.status, "failed");
    assert_eq!(rep.error_code.as_deref(), Some("missing_database_url"));

    // 2. Passing DSN as a CLI argument is rejected by clap (never accepted via argv).
    let out_argv = Command::new(migrate_bin())
        .args([
            "preflight",
            "--database-url",
            "postgresql://forbidden@127.0.0.1/db",
            "--source",
        ])
        .arg(&source)
        .arg("--report")
        .arg(workdir.path().join("argv.json"))
        .output()
        .unwrap();
    assert!(!out_argv.status.success());

    // 3. Preflight is strictly read-only on both source and destination.
    let report_pre = workdir.path().join("preflight.json");
    let out_pre = Command::new(migrate_bin())
        .args(["preflight", "--source"])
        .arg(&source)
        .arg("--report")
        .arg(&report_pre)
        .env("SIPIBRAIN_DATABASE_URL", target.migrator_dsn())
        .output()
        .unwrap();
    assert!(out_pre.status.success(), "stderr: {}", String::from_utf8_lossy(&out_pre.stderr));
    let pre_raw = fs::read_to_string(&report_pre).unwrap();
    let pre_stdout = String::from_utf8_lossy(&out_pre.stdout);
    let pre_stderr = String::from_utf8_lossy(&out_pre.stderr);
    assert_no_secrets_or_row_content(&pre_raw, target.migrator_dsn(), target.migrator_password());
    assert_no_secrets_or_row_content(&pre_stdout, target.migrator_dsn(), target.migrator_password());
    assert_no_secrets_or_row_content(&pre_stderr, target.migrator_dsn(), target.migrator_password());

    let pre_rep: MigrationReport = serde_json::from_str(&pre_raw).unwrap();
    assert_eq!(pre_rep.status, "validated");
    assert_eq!(pre_rep.source_schema_version, Some(13));
    assert_eq!(pre_rep.empty_source, Some(false));

    // Confirm preflight created ZERO tables in PostgreSQL.
    let pg_tables: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_tables WHERE schemaname = 'public'",
    )
    .fetch_one(target.migrator_pool())
    .await
    .unwrap();
    assert_eq!(pg_tables, 0);
    assert_eq!(hash_file_sha256(&source).unwrap(), source_hash_before);

    // 4. Verify BEFORE import fails with target_not_imported and does not mutate target.
    let report_verify_early = workdir.path().join("verify-early.json");
    let out_early = Command::new(migrate_bin())
        .args(["verify", "--source"])
        .arg(&source)
        .arg("--report")
        .arg(&report_verify_early)
        .env("SIPIBRAIN_DATABASE_URL", target.migrator_dsn())
        .output()
        .unwrap();
    assert!(!out_early.status.success());
    let early_rep: MigrationReport =
        serde_json::from_str(&fs::read_to_string(&report_verify_early).unwrap()).unwrap();
    assert_eq!(early_rep.error_code.as_deref(), Some("target_not_imported"));

    // 5. Import succeeds, writes private manifest, leaks ZERO secrets/row contents, never promotes writes_enabled.
    let report_imp = workdir.path().join("import.json");
    let manifest_imp = workdir.path().join("private-manifest.json");
    let out_imp = Command::new(migrate_bin())
        .args(["import", "--source"])
        .arg(&source)
        .arg("--report")
        .arg(&report_imp)
        .arg("--manifest")
        .arg(&manifest_imp)
        .env("SIPIBRAIN_DATABASE_URL", target.migrator_dsn())
        .output()
        .unwrap();
    assert!(out_imp.status.success(), "stderr: {}", String::from_utf8_lossy(&out_imp.stderr));
    let imp_raw = fs::read_to_string(&report_imp).unwrap();
    let manifest_raw = fs::read_to_string(&manifest_imp).unwrap();
    assert_no_secrets_or_row_content(&imp_raw, target.migrator_dsn(), target.migrator_password());
    assert_no_secrets_or_row_content(&manifest_raw, target.migrator_dsn(), target.migrator_password());
    assert_no_secrets_or_row_content(
        &String::from_utf8_lossy(&out_imp.stdout),
        target.migrator_dsn(),
        target.migrator_password(),
    );

    let imp_rep: MigrationReport = serde_json::from_str(&imp_raw).unwrap();
    assert_eq!(imp_rep.status, "imported");
    assert_eq!(imp_rep.cutover_state, Some(sipibrain_migrate::cutover_state::CutoverPhase::Validated));
    assert_eq!(imp_rep.idempotent_replay, Some(false));
    assert!(imp_rep.entities.iter().all(|e| e.matched));

    // Snapshot cutover_state timestamps before verify to prove verify is strictly read-only.
    let cutover_before: (String, String, Option<String>) = sqlx::query_as(
        "SELECT transfer_id, state, validated_at FROM migration_cutover_state WHERE id = 1",
    )
    .fetch_one(target.migrator_pool())
    .await
    .unwrap();
    assert_eq!(cutover_before.1, "validated");

    // 6. Verify succeeds strictly read-only without mutating source or target.
    let report_ver = workdir.path().join("verify.json");
    let out_ver = Command::new(migrate_bin())
        .args(["verify", "--source"])
        .arg(&source)
        .arg("--report")
        .arg(&report_ver)
        .env("SIPIBRAIN_DATABASE_URL", target.migrator_dsn())
        .output()
        .unwrap();
    assert!(out_ver.status.success(), "stderr: {}", String::from_utf8_lossy(&out_ver.stderr));
    let ver_raw = fs::read_to_string(&report_ver).unwrap();
    assert_no_secrets_or_row_content(&ver_raw, target.migrator_dsn(), target.migrator_password());
    let ver_rep: MigrationReport = serde_json::from_str(&ver_raw).unwrap();
    assert_eq!(ver_rep.status, "verified");
    assert!(ver_rep.entities.iter().all(|e| e.matched));

    let cutover_after: (String, String, Option<String>) = sqlx::query_as(
        "SELECT transfer_id, state, validated_at FROM migration_cutover_state WHERE id = 1",
    )
    .fetch_one(target.migrator_pool())
    .await
    .unwrap();
    assert_eq!(cutover_before, cutover_after);
    assert_eq!(hash_file_sha256(&source).unwrap(), source_hash_before);

    target.cleanup().unwrap();
}

#[tokio::test]
async fn rejects_foreign_target_and_invalid_sources_and_handles_empty_and_crlf() {
    let fixtures = FixtureSources::generate();
    let target = DisposableTarget::start().await.unwrap();
    let workdir = TempDir::new().unwrap();

    // 1. Corrupt, unsupported, broken FK, and legacy unmarked technical author are all rejected.
    let cases = [
        ("corrupt.db", "source_corrupt"),
        ("unsupported.db", "unsupported_schema_version"),
        ("broken-reference.db", "source_foreign_key_violation"),
        ("legacy-author.db", "legacy_unmarked_technical_author"),
    ];
    for (file, expected_code) in cases {
        let rep_path = workdir.path().join(format!("{file}.json"));
        let out = Command::new(migrate_bin())
            .args(["preflight", "--source"])
            .arg(fixtures.path(file))
            .arg("--report")
            .arg(&rep_path)
            .env("SIPIBRAIN_DATABASE_URL", target.migrator_dsn())
            .output()
            .unwrap();
        assert!(!out.status.success(), "{file} should have failed");
        let rep: MigrationReport =
            serde_json::from_str(&fs::read_to_string(&rep_path).unwrap()).unwrap();
        assert_eq!(
            rep.error_code.as_deref(),
            Some(expected_code),
            "unexpected error code for {file}: {:?}",
            rep.error_summary
        );
        if file == "legacy-author.db" {
            assert_eq!(rep.legacy_unmarked_technical_authors_count, 1);
        }
    }

    // 2. Unclassified table in SQLite source is rejected.
    let extra_table_db = workdir.path().join("extra-table.db");
    fs::copy(fixtures.path("empty.db"), &extra_table_db).unwrap();
    {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&extra_table_db))
            .await
            .unwrap();
        sqlx::query("CREATE TABLE stray_business_table (id TEXT PRIMARY KEY)")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
    }
    let rep_extra = workdir.path().join("extra.json");
    let out_extra = Command::new(migrate_bin())
        .args(["preflight", "--source"])
        .arg(&extra_table_db)
        .arg("--report")
        .arg(&rep_extra)
        .env("SIPIBRAIN_DATABASE_URL", target.migrator_dsn())
        .output()
        .unwrap();
    assert!(!out_extra.status.success());
    let extra_rep: MigrationReport =
        serde_json::from_str(&fs::read_to_string(&rep_extra).unwrap()).unwrap();
    assert_eq!(extra_rep.error_code.as_deref(), Some("unclassified_table"));

    // 3. Windows CRLF _sqlx_migrations ledger is recognized cleanly.
    let rep_crlf = workdir.path().join("crlf.json");
    let out_crlf = Command::new(migrate_bin())
        .args(["preflight", "--source"])
        .arg(fixtures.path("crlf-ledger.db"))
        .arg("--report")
        .arg(&rep_crlf)
        .env("SIPIBRAIN_DATABASE_URL", target.migrator_dsn())
        .output()
        .unwrap();
    assert!(out_crlf.status.success());
    let crlf_rep: MigrationReport =
        serde_json::from_str(&fs::read_to_string(&rep_crlf).unwrap()).unwrap();
    assert_eq!(crlf_rep.status, "validated");
    assert_eq!(crlf_rep.empty_source, Some(true));

    // 4. Empty source imports cleanly without inventing any business data.
    let rep_empty = workdir.path().join("empty-import.json");
    let out_empty = Command::new(migrate_bin())
        .args(["import", "--source"])
        .arg(fixtures.path("empty.db"))
        .arg("--report")
        .arg(&rep_empty)
        .env("SIPIBRAIN_DATABASE_URL", target.migrator_dsn())
        .output()
        .unwrap();
    assert!(out_empty.status.success(), "stderr: {}", String::from_utf8_lossy(&out_empty.stderr));
    let empty_rep: MigrationReport =
        serde_json::from_str(&fs::read_to_string(&rep_empty).unwrap()).unwrap();
    assert_eq!(empty_rep.empty_source, Some(true));
    let user_count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(target.migrator_pool())
        .await
        .unwrap();
    assert_eq!(user_count, 0);

    // 5. Foreign database (unrelated table in public schema) is rejected immediately.
    let foreign_target = DisposableTarget::start().await.unwrap();
    sqlx::query("CREATE TABLE public.unrelated_app_table (id INTEGER PRIMARY KEY)")
        .execute(foreign_target.migrator_pool())
        .await
        .unwrap();
    let rep_foreign = workdir.path().join("foreign.json");
    let out_foreign = Command::new(migrate_bin())
        .args(["preflight", "--source"])
        .arg(fixtures.path("representative.db"))
        .arg("--report")
        .arg(&rep_foreign)
        .env("SIPIBRAIN_DATABASE_URL", foreign_target.migrator_dsn())
        .output()
        .unwrap();
    assert!(!out_foreign.status.success());
    let foreign_rep: MigrationReport =
        serde_json::from_str(&fs::read_to_string(&rep_foreign).unwrap()).unwrap();
    assert_eq!(foreign_rep.error_code.as_deref(), Some("foreign_target_database"));
    assert!(Path::new(&rep_foreign).exists());

    target.cleanup().unwrap();
    foreign_target.cleanup().unwrap();
}
