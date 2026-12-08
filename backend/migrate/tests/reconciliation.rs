mod common;

use common::{DisposableTarget, FixtureSources, build_full_0021_sqlite_source};
use sipibrain_migrate::cutover_state::CutoverPhase;
use sipibrain_migrate::import::ImportOptions;
use sipibrain_migrate::snapshot::hash_file_sha256;
use sipibrain_migrate::{execute_import, execute_verify};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::fs;
use tempfile::TempDir;

#[tokio::test]
async fn reconciles_100_percent_for_0013_fixture_and_0021_main_schema() {
    // Part A: Archived 0013 representative fixture
    let fixtures = FixtureSources::generate();
    let source_0013 = fixtures.path("representative.db");
    let sha_0013_before = hash_file_sha256(&source_0013).unwrap();
    let target_0013 = DisposableTarget::start().await.unwrap();

    let (ok, rep) = execute_import(
        &source_0013,
        target_0013.migrator_dsn(),
        None,
        ImportOptions::default(),
    )
    .await;
    assert!(ok, "0013 import failed: {:?}", rep.error_summary);
    assert_eq!(rep.entities.len(), 26);
    assert!(rep.entities.iter().all(|e| e.matched && e.source_rows > 0));
    assert_eq!(hash_file_sha256(&source_0013).unwrap(), sha_0013_before);

    // Verify exact NULL vs "", UTF-8, boolean fidelity, and identity sequences.
    let (title, locator, note, tech_active, tech_flag): (
        String,
        Option<String>,
        String,
        bool,
        bool,
    ) = sqlx::query_as(
        "SELECT
            (SELECT title FROM records WHERE id = 'r-020'),
            (SELECT locator FROM source_references WHERE revision_id = 'rev-020-2'),
            (SELECT note FROM knowledge_reviews WHERE sequence = 6),
            (SELECT active FROM users WHERE id = 'technical-a'),
            (SELECT insight_technical_author FROM users WHERE id = 'technical-a')",
    )
    .fetch_one(target_0013.migrator_pool())
    .await
    .unwrap();
    assert_eq!(title, "Synthetic requisito: sofá");
    assert_eq!(locator, None);
    assert_eq!(note, "");
    assert!(!tech_active);
    assert!(tech_flag);

    // Next generated sequence must be > imported max (23 for wiki_events, 6 for knowledge_reviews).
    let next_event_seq: i64 = sqlx::query_scalar(
        "INSERT INTO wiki_events(id,wiki_id,actor_id,action,reference_id,created_at)
         VALUES ('event-post-import','wiki-a','editor-a','record_updated','r-020','2026-01-01T00:00:00Z')
         RETURNING sequence",
    )
    .fetch_one(target_0013.migrator_pool())
    .await
    .unwrap();
    assert_eq!(next_event_seq, 24);
    target_0013.cleanup().unwrap();

    // Part B: Full 0021 main schema (44 business tables + excluded tower_sessions)
    let (_guard, source_0021) = build_full_0021_sqlite_source().await;
    let sha_0021_before = hash_file_sha256(&source_0021).unwrap();
    let target_0021 = DisposableTarget::start().await.unwrap();

    let (ok_21, rep_21) = execute_import(
        &source_0021,
        target_0021.migrator_dsn(),
        None,
        ImportOptions::default(),
    )
    .await;
    assert!(ok_21, "0021 import failed: {:?}", rep_21.error_summary);
    assert_eq!(rep_21.source_schema_version, Some(21));
    assert_eq!(rep_21.entities.len(), 44);
    assert!(rep_21.entities.iter().all(|e| e.matched));
    assert_eq!(hash_file_sha256(&source_0021).unwrap(), sha_0021_before);

    // Verify customized layer_governance_rules replaced default PG seed row faithfully.
    let summary: String = sqlx::query_scalar(
        "SELECT criteria_summary FROM layer_governance_rules WHERE layer_key = 'llmwiki_company'",
    )
    .fetch_one(target_0021.migrator_pool())
    .await
    .unwrap();
    assert_eq!(summary, "Customized governance rule");

    // Verify excluded tower_sessions table was NOT created or populated on target.
    let sessions_table: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.tower_sessions')::text")
            .fetch_one(target_0021.migrator_pool())
            .await
            .unwrap();
    assert!(sessions_table.is_none());

    let (ok_ver, ver_21) = execute_verify(&source_0021, target_0021.migrator_dsn(), None).await;
    assert!(ok_ver, "0021 verify failed: {:?}", ver_21.error_summary);
    assert_eq!(ver_21.status, "verified");
    target_0021.cleanup().unwrap();
}

#[tokio::test]
async fn rollback_on_pre_commit_failure_and_idempotent_vs_different_fingerprint() {
    let fixtures = FixtureSources::generate();
    let source = fixtures.path("representative.db");
    let source_sha_before = hash_file_sha256(&source).unwrap();
    let target = DisposableTarget::start().await.unwrap();

    // 1. Simulate pre-commit crash -> entire transaction rolls back leaving ZERO partial rows.
    let (ok_fail, rep_fail) = execute_import(
        &source,
        target.migrator_dsn(),
        None,
        ImportOptions {
            fail_before_commit: true,
        },
    )
    .await;
    assert!(!ok_fail);
    assert_eq!(
        rep_fail.error_code.as_deref(),
        Some("simulated_pre_commit_failure")
    );

    let (users_cnt, records_cnt, cutover_cnt): (i64, i64, i64) = sqlx::query_as(
        "SELECT
            (SELECT count(*) FROM users),
            (SELECT count(*) FROM records),
            (SELECT count(*) FROM migration_cutover_state)",
    )
    .fetch_one(target.migrator_pool())
    .await
    .unwrap();
    assert_eq!((users_cnt, records_cnt, cutover_cnt), (0, 0, 0));

    // 2. Clean import succeeds on the rolled-back target.
    let (ok_1, rep_1) = execute_import(
        &source,
        target.migrator_dsn(),
        None,
        ImportOptions::default(),
    )
    .await;
    assert!(ok_1, "first clean import failed: {:?}", rep_1.error_summary);
    assert_eq!(rep_1.cutover_state, Some(CutoverPhase::Validated));
    assert_eq!(rep_1.idempotent_replay, Some(false));

    // 3. Re-running import with the EXACT same source is idempotent (revalidates, zero duplicates).
    let (ok_2, rep_2) = execute_import(
        &source,
        target.migrator_dsn(),
        None,
        ImportOptions::default(),
    )
    .await;
    assert!(ok_2, "idempotent replay failed: {:?}", rep_2.error_summary);
    assert_eq!(rep_2.idempotent_replay, Some(true));
    assert_eq!(rep_2.transfer_id, rep_1.transfer_id);
    let record_count: i64 = sqlx::query_scalar("SELECT count(*) FROM records")
        .fetch_one(target.migrator_pool())
        .await
        .unwrap();
    assert_eq!(record_count, 4);

    // 4. Attempting to import a DIFFERENT source fingerprint into the same target is rejected.
    let tmp = TempDir::new().unwrap();
    let modified_source = tmp.path().join("different-fingerprint.db");
    fs::copy(&source, &modified_source).unwrap();
    {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&modified_source))
            .await
            .unwrap();
        sqlx::query("INSERT INTO clients(id, display_name) VALUES ('client-z', 'Different fingerprint client')")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
    }
    let (ok_diff, rep_diff) = execute_import(
        &modified_source,
        target.migrator_dsn(),
        None,
        ImportOptions::default(),
    )
    .await;
    assert!(!ok_diff);
    assert_eq!(rep_diff.error_code.as_deref(), Some("fingerprint_mismatch"));

    // Confirm original target data and original source file remain untouched.
    let client_z: i64 =
        sqlx::query_scalar("SELECT count(*) FROM clients WHERE id = 'client-z'")
            .fetch_one(target.migrator_pool())
            .await
            .unwrap();
    assert_eq!(client_z, 0);
    assert_eq!(hash_file_sha256(&source).unwrap(), source_sha_before);

    target.cleanup().unwrap();
}
