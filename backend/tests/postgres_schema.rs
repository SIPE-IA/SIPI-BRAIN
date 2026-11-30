mod common;

use common::postgres::DisposablePostgres;
use sqlx::PgPool;

async fn assert_rejected(pool: &PgPool, sql: &str, allowed: &[&str]) {
    let error = sqlx::query(sql)
        .execute(pool)
        .await
        .expect_err("invalid fixture operation was accepted");
    let code = error.as_database_error().and_then(|e| e.code());
    assert!(
        code.as_deref().is_some_and(|code| allowed.contains(&code)),
        "{sql}: unexpected database error: {error}"
    );
}

#[tokio::test]
async fn runtime_can_use_pgvector_but_cannot_administer_schema() {
    let fixture = DisposablePostgres::start().await.unwrap();
    let result: (String, String, f64) = sqlx::query_as(
        "SELECT current_user::text, extversion::text, '[1,0]'::vector <-> '[0,0]'::vector
         FROM pg_extension WHERE extname = 'vector'",
    )
    .fetch_one(fixture.runtime_pool())
    .await
    .unwrap();
    assert_eq!(
        result,
        ("sipibrain_test_runtime".into(), "0.8.7".into(), 1.0)
    );
    sqlx::query("CREATE TABLE public.synthetic_guard (value integer)")
        .execute(fixture.pool())
        .await
        .unwrap();
    for statement in [
        "CREATE TABLE public.unexpected (value integer)",
        "DROP TABLE public.synthetic_guard",
        "INSERT INTO public.synthetic_guard VALUES (1)",
    ] {
        assert_rejected(fixture.runtime_pool(), statement, &["42501"]).await;
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM public.synthetic_guard")
        .fetch_one(fixture.pool())
        .await
        .unwrap();
    assert_eq!(count, 0);
    fixture.cleanup().unwrap();
}

#[tokio::test]
async fn migrated_schema_enforces_synthetic_business_invariants() {
    let fixture = DisposablePostgres::start().await.unwrap();
    let pool = fixture.pool();
    let migrations = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations/postgres");
    let migrator = sqlx::migrate::Migrator::new(migrations.as_path())
        .await
        .expect("T005/T006 must supply PostgreSQL migrations in migrations/postgres");
    assert!(migrator.iter().next().is_some(), "no PostgreSQL migrations");
    migrator.run(pool).await.unwrap();

    // Preserve the archived SQLite fixture; translate only literals in boolean columns.
    let seed = include_str!("fixtures/sqlite-006/seed.sql")
        .replace(",1,'admin',0", ",true,'admin',false")
        .replace(",1,'programmer',0", ",true,'programmer',false")
        .replace(",0,'programmer',1", ",false,'programmer',true")
        .replace("'project-a',1,1)", "'project-a',true,true)");
    sqlx::raw_sql(&seed).execute(pool).await.unwrap();

    for statement in [
        "UPDATE records SET head_revision_id = 'rev-090-1' WHERE id = 'r-020'",
        "UPDATE records SET client_id = 'client-b' WHERE id = 'r-020'",
        "INSERT INTO record_links VALUES ('r-020','r-090','related')",
        "INSERT INTO source_references VALUES ('rev-020-2','src-b',NULL)",
        "UPDATE revisions SET body_markdown = 'rewritten' WHERE id = 'rev-020-2'",
        "DELETE FROM original_sources WHERE id = 'src-a'",
        "UPDATE wiki_events SET id = 'rewritten' WHERE sequence = 11",
        "UPDATE users SET active = true WHERE id = 'technical-a'",
        "INSERT INTO insight_principals VALUES ('agent-b','editor-b')",
        r#"UPDATE exchange_receipts SET requested_refs = '["r-090"]' WHERE id = 'receipt-transferred'"#,
    ] {
        assert_rejected(pool, statement, &["23503", "23514", "P0001"]).await;
    }
    for statement in [
        "INSERT INTO record_submissions VALUES ('editor-a','fixture-submission-1','new-hash','r-020')",
        "INSERT INTO edit_conflicts VALUES ('conflict-duplicate','r-010','rev-010-1',1,'pending')",
    ] {
        assert_rejected(pool, statement, &["23505"]).await;
    }
    for statement in [
        "UPDATE original_sources SET body = 'rewritten' WHERE id = 'src-a'",
        "DELETE FROM knowledge_reviews WHERE sequence = 6",
        "UPDATE edit_proposals SET payload_hash = 'rewritten' WHERE id = 'proposal-a'",
        "DELETE FROM conflict_candidates WHERE conflict_id = 'conflict-now'",
        "DELETE FROM conflict_resolutions WHERE id = 'resolution-old'",
        "UPDATE users SET insight_technical_author = true, active = false WHERE id = 'editor-b'",
        "UPDATE insight_principals SET author_id = 'editor-b' WHERE agent_id = 'agent-a'",
    ] {
        assert_rejected(pool, statement, &["23514"]).await;
    }
    assert_rejected(pool,
        "INSERT INTO revisions VALUES ('foreign-parent','r-020','rev-090-1','Synthetic','editor-a','2000-01-01','decision')",
        &["23503"]).await;
    for statement in [
        "UPDATE exchange_receipts SET client_id = NULL WHERE id = 'receipt-transferred'",
        "UPDATE exchange_receipts SET requested_refs = 'not-json' WHERE id = 'receipt-transferred'",
        r#"UPDATE exchange_receipts SET allowed_refs = '["r-090"]' WHERE id = 'receipt-transferred'"#,
        r#"UPDATE exchange_receipts SET delivered_refs = '["r-090"]' WHERE id = 'receipt-transferred'"#,
    ] {
        assert_rejected(pool, statement, &["23514"]).await;
    }
    let receipt: (String, String, String, String) = sqlx::query_as(
        "SELECT requested_refs, allowed_refs, delivered_refs, state
         FROM exchange_receipts WHERE id = 'receipt-transferred'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        receipt,
        (
            r#"["r-020"]"#.into(),
            r#"["r-020"]"#.into(),
            r#"["r-020"]"#.into(),
            "transferred".into()
        )
    );
    let history: (String, i64, String) = sqlx::query_as(
        "SELECT (SELECT body FROM original_sources WHERE id = 'src-a'),
                (SELECT max(sequence) FROM wiki_events),
                (SELECT state FROM edit_conflicts WHERE id = 'conflict-now')",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(history, ("Synthetic original".into(), 23, "pending".into()));
    let (head, active, links): (String, bool, i64) = sqlx::query_as(
        "SELECT head_revision_id, (SELECT active FROM users WHERE id = 'technical-a'),
            (SELECT count(*) FROM record_links) FROM records WHERE id = 'r-020'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!((head, active, links), ("rev-020-2".into(), false, 1));
    fixture.cleanup().unwrap();
}

#[tokio::test]
async fn base_migration_preserves_identity_and_scoped_relationships() {
    let fixture = DisposablePostgres::start().await.unwrap();
    let pool = fixture.pool();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations/postgres");
    let migrations = sqlx::migrate::Migrator::new(path.as_path()).await.unwrap();
    migrations.run(pool).await.unwrap();
    sqlx::raw_sql(
        "
        BEGIN;
        INSERT INTO users(id,username,password_hash,role)
            VALUES ('admin','synthetic','synthetic-hash','admin');
        INSERT INTO agents(id,name) VALUES ('a','Synthetic');
        INSERT INTO wikis VALUES ('w','a','Synthetic');
        INSERT INTO clients VALUES ('c','Synthetic C'),('d','Synthetic D');
        INSERT INTO projects VALUES ('p','Synthetic P','c'),('unowned','Synthetic Global',NULL);
        INSERT INTO records VALUES
            ('r1','w','rfd','Synthetic','p','c','v1',1,'active'),
            ('r2','w','note','Synthetic','unowned',NULL,'v2',1,'active');
        INSERT INTO revisions VALUES
            ('v1','r1',NULL,'Original','admin','2000-01-01','decision'),
            ('v2','r2',NULL,'Other','admin','2000-01-01','decision');
        INSERT INTO record_submissions VALUES ('admin','dedupe','hash','r1');
        COMMIT;",
    )
    .execute(pool)
    .await
    .unwrap();
    let saved: (String, String, String, bool) = sqlx::query_as(
        "SELECT id, password_hash, role, active FROM users WHERE username = 'synthetic'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        saved,
        (
            "admin".into(),
            "synthetic-hash".into(),
            "admin".into(),
            true
        )
    );
    let assigned: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM wiki_assignments WHERE user_id = 'admin' AND wiki_id = 'w')",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert!(!assigned);
    assert_rejected(
        pool,
        "UPDATE records SET client_id = 'd' WHERE id = 'r1'",
        &["23503"],
    )
    .await;
    assert_rejected(
        pool,
        "UPDATE projects SET client_id = 'd' WHERE id = 'p'",
        &["23503"],
    )
    .await;
    assert_rejected(
        pool,
        "UPDATE records SET head_revision_id = 'v2' WHERE id = 'r1'",
        &["23503"],
    )
    .await;
    assert_rejected(
        pool,
        "INSERT INTO record_submissions VALUES ('admin','dedupe','other','r2')",
        &["23505"],
    )
    .await;
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT head_revision_id FROM records WHERE id = 'r1'")
            .fetch_one(pool)
            .await
            .unwrap(),
        "v1"
    );
    fixture.cleanup().unwrap();
}
