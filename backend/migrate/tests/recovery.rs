mod common;

use common::{DisposableTarget, FixtureSources};
use sipibrain_migrate::cutover_state::{CutoverPhase, now_rfc3339, read_cutover_state};
use sipibrain_migrate::import::ImportOptions;
use sipibrain_migrate::snapshot::hash_file_sha256;
use sipibrain_migrate::{execute_import, execute_verify};
use sqlx::PgPool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::fs;
use std::time::Instant;
use tempfile::TempDir;

async fn assert_runtime_denied(pool: &PgPool, sql: &str) {
    let err = sqlx::query(sql)
        .execute(pool)
        .await
        .expect_err("runtime operation should have been denied");
    let code = err.as_database_error().and_then(|e| e.code());
    assert_eq!(
        code.as_deref(),
        Some("42501"),
        "expected insufficient_privilege (42501) for `{sql}`, got: {err}"
    );
}

#[tokio::test]
async fn pre_cutover_runtime_blocked_uncertain_authority_and_sqlite_recovery() {
    let fixtures = FixtureSources::generate();
    let workdir = TempDir::new().unwrap();
    let source = workdir.path().join("validated-source.db");
    fs::copy(fixtures.path("representative.db"), &source).unwrap();

    // Add a legacy session row to verify pre-cutover SQLite recovery purges old sessions.
    {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&source))
            .await
            .unwrap();
        sqlx::raw_sql(
            "CREATE TABLE tower_sessions (id TEXT PRIMARY KEY, data BLOB NOT NULL, expiry_date INTEGER NOT NULL);
             INSERT INTO tower_sessions VALUES ('pre-cutover-session', X'0102', 9999999999);",
        )
        .execute(&pool)
        .await
        .unwrap();
        pool.close().await;
    }

    let source_sha_locked = hash_file_sha256(&source).unwrap();
    let target = DisposableTarget::start().await.unwrap();

    // Import + verify (neither may promote writes_enabled or grant runtime permissions).
    let (ok_imp, rep_imp) =
        execute_import(&source, target.migrator_dsn(), None, ImportOptions::default()).await;
    assert!(ok_imp, "import failed: {:?}", rep_imp.error_summary);
    let (ok_ver, rep_ver) = execute_verify(&source, target.migrator_dsn(), None).await;
    assert!(ok_ver, "verify failed: {:?}", rep_ver.error_summary);

    // 1. Runtime role MUST be blocked from all writes/reads on business and cutover tables before cutover.
    for sql in [
        "SELECT count(*) FROM records",
        "INSERT INTO clients(id,display_name) VALUES ('c-unauth','Unauthorized')",
        "UPDATE records SET title = 'mutated' WHERE id = 'r-020'",
        "DELETE FROM wiki_events WHERE sequence = 11",
        "UPDATE migration_cutover_state SET state = 'writes_enabled' WHERE id = 1",
    ] {
        assert_runtime_denied(target.runtime_pool(), sql).await;
    }

    // 2. Simulate interrupted / unconfirmed cutover transaction (uncertain authority):
    // rollback leaves BOTH paths closed (PostgreSQL runtime still denied, cutover state != writes_enabled).
    let mut uncertain_tx = target.migrator_pool().begin().await.unwrap();
    sqlx::query(
        "UPDATE migration_cutover_state
         SET state = 'writes_enabled', writes_enabled_at = $1, operator_id = 'op-aborted'
         WHERE id = 1 AND state = 'validated'",
    )
    .bind(now_rfc3339())
    .execute(&mut *uncertain_tx)
    .await
    .unwrap();
    sqlx::query("GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO sipibrain_test_runtime")
        .execute(&mut *uncertain_tx)
        .await
        .unwrap();
    // Connection drops / transaction rolls back before confirmation.
    uncertain_tx.rollback().await.unwrap();

    let state = read_cutover_state(target.migrator_pool())
        .await
        .unwrap()
        .expect("cutover state exists");
    assert_eq!(state.state, CutoverPhase::Validated);
    assert_runtime_denied(
        target.runtime_pool(),
        "INSERT INTO clients(id,display_name) VALUES ('c-still-blocked','Blocked')",
    )
    .await;

    // 3. Pre-cutover recovery to validated SQLite source (proven never promoted):
    // validate source fingerprint/integrity and purge stale sessions before reopening.
    let recovery_started = Instant::now();
    assert_eq!(hash_file_sha256(&source).unwrap(), source_sha_locked);
    assert_ne!(state.state, CutoverPhase::WritesEnabled);
    let sqlite_pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(SqliteConnectOptions::new().filename(&source))
        .await
        .unwrap();
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&sqlite_pool)
        .await
        .unwrap();
    assert_eq!(integrity, "ok");
    sqlx::query("DELETE FROM tower_sessions")
        .execute(&sqlite_pool)
        .await
        .unwrap();
    let remaining_sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM tower_sessions")
        .fetch_one(&sqlite_pool)
        .await
        .unwrap();
    assert_eq!(remaining_sessions, 0);
    sqlite_pool.close().await;
    let pre_cutover_recovery_ms = recovery_started.elapsed().as_millis();

    println!(
        "T014 pre-cutover timings: snapshot_ms={} import_ms={:?} reconcile_ms={:?} pre_cutover_recovery_ms={}",
        rep_imp.timings_ms.snapshot_ms,
        rep_imp.timings_ms.import_ms,
        rep_ver.timings_ms.reconcile_ms,
        pre_cutover_recovery_ms
    );

    target.cleanup().unwrap();
}

#[tokio::test]
async fn explicit_operator_cutover_and_post_cutover_recovery_with_external_log() {
    let fixtures = FixtureSources::generate();
    let source = fixtures.path("representative.db");
    let target = DisposableTarget::start().await.unwrap();

    let (ok_imp, rep_imp) =
        execute_import(&source, target.migrator_dsn(), None, ImportOptions::default()).await;
    assert!(ok_imp, "import failed: {:?}", rep_imp.error_summary);
    let transfer_id = rep_imp.transfer_id.clone().expect("transfer_id");
    let source_fp = rep_imp.source_fingerprint.clone().expect("source_fingerprint");

    // 1. Explicit atomic operator cutover transaction:
    // verify validated state + exact transfer/source identity, record writes_enabled + operator metadata,
    // and grant runtime table/sequence privileges in the SAME transaction (never granting cutover table).
    let mut cutover_tx = target.migrator_pool().begin().await.unwrap();
    let updated = sqlx::query(
        "UPDATE migration_cutover_state
         SET state = 'writes_enabled',
             writes_enabled_at = $1,
             operator_id = 'operator-synthetic-006'
         WHERE id = 1
           AND state = 'validated'
           AND transfer_id = $2
           AND source_fingerprint = $3",
    )
    .bind(now_rfc3339())
    .bind(&transfer_id)
    .bind(&source_fp)
    .execute(&mut *cutover_tx)
    .await
    .unwrap();
    assert_eq!(updated.rows_affected(), 1);

    sqlx::raw_sql(
        "GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO sipibrain_test_runtime;
         GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO sipibrain_test_runtime;
         REVOKE ALL ON TABLE migration_cutover_state FROM sipibrain_test_runtime;
         REVOKE ALL ON TABLE _sqlx_migrations FROM sipibrain_test_runtime;",
    )
    .execute(&mut *cutover_tx)
    .await
    .unwrap();
    cutover_tx.commit().await.unwrap();

    // 2. Once promoted to writes_enabled, sipibrain-migrate import MUST be rejected even with same fingerprint.
    let (ok_post_imp, rep_post_imp) =
        execute_import(&source, target.migrator_dsn(), None, ImportOptions::default()).await;
    assert!(!ok_post_imp);
    assert_eq!(
        rep_post_imp.error_code.as_deref(),
        Some("already_promoted_writes_enabled")
    );

    // 3. Runtime performs post-cutover business writes while an independent external confirmation log records them.
    // Runtime still cannot mutate migration_cutover_state or perform DDL.
    assert_runtime_denied(
        target.runtime_pool(),
        "UPDATE migration_cutover_state SET operator_id = 'hijack' WHERE id = 1",
    )
    .await;
    assert_runtime_denied(
        target.runtime_pool(),
        "CREATE TABLE public.runtime_ddl_forbidden (id INTEGER)",
    )
    .await;

    let mut external_confirmed_log: Vec<(&str, &str)> = Vec::new();
    sqlx::query("INSERT INTO clients(id, display_name) VALUES ('client-post-cutover', 'Post-cutover client')")
        .execute(target.runtime_pool())
        .await
        .unwrap();
    external_confirmed_log.push(("client", "client-post-cutover"));

    let new_seq: i64 = sqlx::query_scalar(
        "INSERT INTO wiki_events(id,wiki_id,actor_id,action,reference_id,created_at)
         VALUES ('event-post-cutover-1','wiki-a','editor-a','record_updated','r-020','2026-12-08T12:00:00Z')
         RETURNING sequence",
    )
    .fetch_one(target.runtime_pool())
    .await
    .unwrap();
    assert_eq!(new_seq, 24);
    external_confirmed_log.push(("wiki_event", "event-post-cutover-1"));

    // 4. Simulate post-cutover incident: halt runtime writers before verifying intact PostgreSQL storage.
    let recovery_started = Instant::now();
    sqlx::query("REVOKE INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public FROM sipibrain_test_runtime")
        .execute(target.migrator_pool())
        .await
        .unwrap();
    assert_runtime_denied(
        target.runtime_pool(),
        "INSERT INTO clients(id,display_name) VALUES ('c-during-halt','Halted')",
    )
    .await;

    // Reconcile 100% of external confirmation log against PostgreSQL before reopening.
    let verify_external_log = |pool: &PgPool, log: &[(&str, &str)]| {
        let pool = pool.clone();
        let entries: Vec<(String, String)> =
            log.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        async move {
            for (kind, id) in entries {
                let exists: bool = match kind.as_str() {
                    "client" => {
                        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM clients WHERE id = $1)")
                            .bind(&id)
                            .fetch_one(&pool)
                            .await
                            .unwrap()
                    }
                    "wiki_event" => {
                        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM wiki_events WHERE id = $1)")
                            .bind(&id)
                            .fetch_one(&pool)
                            .await
                            .unwrap()
                    }
                    _ => false,
                };
                if !exists {
                    return Err(format!("Missing externally confirmed operation: {kind}:{id}"));
                }
            }
            Ok(())
        }
    };

    // Positive check: every confirmed operation is present -> safe to reopen PostgreSQL writers.
    verify_external_log(target.migrator_pool(), &external_confirmed_log)
        .await
        .expect("all confirmed operations present on intact PostgreSQL");

    // Negative check: if an externally confirmed operation is absent, recovery MUST refuse to reopen.
    let mut incomplete_log = external_confirmed_log.clone();
    incomplete_log.push(("client", "client-missing-from-pg"));
    assert!(
        verify_external_log(target.migrator_pool(), &incomplete_log)
            .await
            .is_err()
    );

    // Reopen runtime writers ONLY after positive reconciliation against PostgreSQL.
    sqlx::raw_sql(
        "GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO sipibrain_test_runtime;
         REVOKE ALL ON TABLE migration_cutover_state FROM sipibrain_test_runtime;
         REVOKE ALL ON TABLE _sqlx_migrations FROM sipibrain_test_runtime;",
    )
    .execute(target.migrator_pool())
    .await
    .unwrap();
    sqlx::query("INSERT INTO clients(id, display_name) VALUES ('client-after-reopen', 'Reopened client')")
        .execute(target.runtime_pool())
        .await
        .unwrap();
    let post_cutover_recovery_ms = recovery_started.elapsed().as_millis();

    println!(
        "T014 post-cutover timings: snapshot_ms={} import_ms={:?} reconcile_ms={:?} post_cutover_recovery_ms={}",
        rep_imp.timings_ms.snapshot_ms,
        rep_imp.timings_ms.import_ms,
        rep_imp.timings_ms.reconcile_ms,
        post_cutover_recovery_ms
    );

    target.cleanup().unwrap();
}
