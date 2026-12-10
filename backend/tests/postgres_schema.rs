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

#[tokio::test]
async fn extended_0004_and_cutover_0005_invariants_are_enforced() {
    let fixture = DisposablePostgres::start().await.unwrap();
    let pool = fixture.pool();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations/postgres");
    let migrations = sqlx::migrate::Migrator::new(path.as_path()).await.unwrap();
    migrations.run(pool).await.unwrap();

    let rule_count: i64 = sqlx::query_scalar("SELECT count(*) FROM layer_governance_rules")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(rule_count, 3);

    sqlx::raw_sql(
        "
        BEGIN;
        INSERT INTO users(id,username,password_hash,role) VALUES
            ('admin','synthetic-admin','hash','admin'),
            ('mgr','synthetic-mgr','hash','programmer'),
            ('usr','synthetic-usr','hash','programmer');
        INSERT INTO agents(id,name,port,connection_type,nexus_status,source_origin) VALUES
            ('a1','Agent 1',8081,'a2a','active','sipi_nexus'),
            ('a2','Agent 2',8082,'cli','active','local_seed');
        INSERT INTO wikis VALUES ('w1','a1','Wiki 1');
        INSERT INTO clients VALUES ('c1','Client 1'),('c2','Client 2');
        INSERT INTO projects VALUES ('p1','Project 1','c1'),('p2','Project 2','c2');
        INSERT INTO company_permission_managers VALUES ('mgr','2026-01-01T00:00:00Z','ref-1',true);
        INSERT INTO company_compartments VALUES ('cc1','w1','acme','Acme Corp','2026-01-01T00:00:00Z');
        INSERT INTO records(id,wiki_id,kind,title,project_id,client_id,head_revision_id,generation,state,company_id)
            VALUES ('r1','w1','rfd','RFD 1','p1','c1','rev1',1,'active','acme');
        INSERT INTO revisions(id,record_id,parent_revision_id,body_markdown,author_id,created_at,epistemic_kind,author_agent_id)
            VALUES ('rev1','r1',NULL,'Body','usr','2026-01-01T00:00:00Z','decision','a1');
        INSERT INTO insight_human_project_permissions(user_id,wiki_id,client_id,project_id,granted_by,granted_at)
            VALUES ('usr','w1','c1','p1','mgr','2026-01-01T00:00:00Z');
        COMMIT;",
    )
    .execute(pool)
    .await
    .unwrap();

    // 0015: revision author_agent_id must match wiki owner agent.
    assert_rejected(
        pool,
        "INSERT INTO revisions(id,record_id,parent_revision_id,body_markdown,author_id,created_at,epistemic_kind,author_agent_id)
         VALUES ('rev2','r1','rev1','Body','usr','2026-01-02T00:00:00Z','decision','a2')",
        &["23514"],
    )
    .await;

    // 0019: record company_id must belong to an existing compartment on the same wiki.
    assert_rejected(
        pool,
        "UPDATE records SET company_id = 'unknown-co' WHERE id = 'r1'",
        &["23514"],
    )
    .await;

    // 0021: human project permission requires designated active manager and matching client/project.
    assert_rejected(
        pool,
        "INSERT INTO insight_human_project_permissions(user_id,wiki_id,client_id,project_id,granted_by,granted_at)
         VALUES ('admin','w1','c1','p1','usr','2026-01-01T00:00:00Z')",
        &["23514"],
    )
    .await;
    assert_rejected(
        pool,
        "INSERT INTO insight_human_project_permissions(user_id,wiki_id,client_id,project_id,granted_by,granted_at)
         VALUES ('admin','w1','c1','p2','mgr','2026-01-01T00:00:00Z')",
        &["23514"],
    )
    .await;

    // 0005: cutover state monotonicity, immutability once writes_enabled, and no-delete.
    let fp = "a".repeat(64);
    sqlx::query(
        "INSERT INTO migration_cutover_state
            (id, transfer_id, state, source_fingerprint, mapping_fingerprint,
             source_schema_version, target_schema_version, target_database,
             entity_summary_json, imported_at)
         VALUES (1, 'tx-1', 'imported', $1, $1, 13, 5, 'sipibrain_test', '{}', '2026-01-01T00:00:00Z')",
    )
    .bind(&fp)
    .execute(pool)
    .await
    .unwrap();
    assert_rejected(
        pool,
        "UPDATE migration_cutover_state SET state = 'preflight' WHERE id = 1",
        &["23514"],
    )
    .await;
    assert_rejected(pool, "DELETE FROM migration_cutover_state WHERE id = 1", &["23514"]).await;
    sqlx::query(
        "UPDATE migration_cutover_state
         SET state = 'validated', validated_at = '2026-01-01T00:01:00Z'
         WHERE id = 1",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE migration_cutover_state
         SET state = 'writes_enabled', writes_enabled_at = '2026-01-01T00:02:00Z', operator_id = 'op-1'
         WHERE id = 1",
    )
    .execute(pool)
    .await
    .unwrap();
    assert_rejected(
        pool,
        "UPDATE migration_cutover_state SET state = 'validated' WHERE id = 1",
        &["23514"],
    )
    .await;
    fixture.cleanup().unwrap();
}

#[tokio::test]
async fn sector_tables_start_with_five_sectors_and_reject_duplicates() {
    let fixture = DisposablePostgres::start().await.unwrap();
    let pool = fixture.pool();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations/postgres");
    let migrations = sqlx::migrate::Migrator::new(path.as_path()).await.unwrap();
    migrations.run(pool).await.unwrap();
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM sectors ORDER BY id COLLATE \"C\"")
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(ids, ["banca", "comercio", "manufactura", "salud", "sector-publico"]);
    assert_rejected(
        pool,
        "INSERT INTO sectors(id,name,created_at) VALUES('x','SALUD','2026-12-10T00:00:00Z')",
        &["23505"],
    )
    .await;
    assert_rejected(
        pool,
        "INSERT INTO sectors(id,name,created_at) VALUES('y','ab','2026-12-10T00:00:00Z')",
        &["23514"],
    )
    .await;
    let assignments: i64 = sqlx::query_scalar("SELECT count(*) FROM record_sector_assignments")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(assignments, 0);
    fixture.cleanup().unwrap();
}

#[tokio::test]
async fn a_company_has_one_sector_per_wiki() {
    let fixture = DisposablePostgres::start().await.unwrap();
    let pool = fixture.pool();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations/postgres");
    let migrations = sqlx::migrate::Migrator::new(path.as_path()).await.unwrap();
    migrations.run(pool).await.unwrap();
    let columns: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.columns WHERE (table_name = 'company_sectors'
            AND column_name IN ('wiki_id','company_id','sector_id','assigned_by','assigned_at'))
         OR (table_name = 'record_sector_assignments' AND column_name = 'by_company')",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(columns, 6);
    let key: String = sqlx::query_scalar(
        "SELECT pg_get_constraintdef(oid) FROM pg_constraint
         WHERE conrelid = 'company_sectors'::regclass AND contype = 'p'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(key, "PRIMARY KEY (wiki_id, company_id)");
    fixture.cleanup().unwrap();
}
