mod common;
#[path = "common/insight_memory.rs"]
mod fixture;

use fixture::Fixture;
use serde_json::json;

#[tokio::test]
async fn default_app_never_authenticates_asserted_agent_identity_or_human_session() {
    let mut f = Fixture::new().await;
    f.client.session().await;
    f.client.login("one").await;
    let before = f.client.business_snapshot().await;
    let mut claimed = Fixture::payload();
    claimed["agent_id"] = json!("insight");
    claimed["wiki_id"] = json!("insight");
    for input in [Fixture::payload(), claimed] {
        let reply = f
            .post(input, |request| {
                for (header, value) in [
                    ("x-agent-id", "insight"),
                    ("authorization", "Bearer synthetic-unverified"),
                    ("cookie", f.client.cookie.as_str()),
                ] {
                    request.headers_mut().insert(header, value.parse().unwrap());
                }
            })
            .await;
        assert_eq!(reply.status, 401);
        assert_eq!(reply.body["code"], "unauthenticated");
    }
    assert_eq!(f.client.business_snapshot().await, before);
}

#[tokio::test]
async fn technical_author_cannot_open_human_session() {
    let mut f = Fixture::new().await;
    let activate = sqlx::query("UPDATE users SET active = true WHERE id='insight-author'")
        .execute(&f.client.pool)
        .await;
    let activate_err = activate.unwrap_err();
    assert_eq!(
        activate_err
            .as_database_error()
            .and_then(|e| e.code())
            .as_deref(),
        Some("23514"),
        "expected users_technical_author_inactive check violation: {activate_err}"
    );
    let active: bool = sqlx::query_scalar("SELECT active FROM users WHERE id='insight-author'")
        .fetch_one(&f.client.pool)
        .await
        .unwrap();
    assert!(!active);
    f.client.session().await;
    let reply = f
        .client
        .post(
            "/api/login",
            json!({"username":"insight-author","password":common::PASSWORD}),
        )
        .await;
    assert_eq!(reply.status, 401);
}

fn verified(request: &mut axum::http::Request<axum::body::Body>) {
    request
        .extensions_mut()
        .insert(sipibrain::insight_memory::VerifiedInsightAgent(
            "insight".into(),
        ));
}

#[tokio::test]
async fn denied_scopes_and_revocation_leave_storage_unchanged() {
    let f = Fixture::new().await;
    let before = f.client.business_snapshot().await;
    for (field, invalid) in [
        ("client_id", "client-b"),
        ("project_id", "project-other"),
        ("project_id", "project-b"),
        ("task_id", "missing-task"),
        ("task_id", "foreign-task"),
    ] {
        let mut body = Fixture::payload();
        body[field] = json!(invalid);
        let reply = f.post(body, verified).await;
        assert_eq!(reply.status, 403);
        assert_eq!(reply.body["code"], "forbidden");
    }
    sqlx::query("UPDATE insight_grants SET can_write = false, can_read = true WHERE agent_id='insight'")
        .execute(&f.client.pool)
        .await
        .unwrap();
    let denied = f.post(Fixture::payload(), verified).await;
    assert_eq!(denied.status, 403);
    assert_eq!(denied.body["code"], "forbidden");
    assert_eq!(f.client.business_snapshot().await, before);
    assert_eq!(f.receipt_count().await, 0);
}

#[tokio::test]
async fn only_supported_knowledge_and_exact_scope_commit_once() {
    let f = Fixture::new().await;
    let before = f.client.business_snapshot().await;
    for (field, invalid) in [
        ("epistemic_kind", json!("assumption")),
        ("source_ids", json!(["source-other"])),
        ("source_ids", json!(["source-b"])),
        ("source_ids", json!(["source-foreign"])),
        ("source_ids", json!([])),
    ] {
        let mut body = Fixture::payload();
        body[field] = invalid;
        let reply = f.post(body, verified).await;
        assert_eq!(reply.status, 400);
    }
    assert_eq!(f.client.business_snapshot().await, before);
    assert_eq!(f.receipt_count().await, 0);

    let outcome = f.post(Fixture::payload(), verified).await;
    assert_eq!(outcome.status, 201);
    let after = f.client.business_snapshot().await;
    let revision = &after["revisions"][0];
    assert_eq!(revision["author_id"], "insight-author");
    assert_eq!(revision["id"], outcome.body["revision_id"]);
    assert_eq!(after["records"][0]["id"], outcome.body["record_id"]);
    assert_eq!(after["records"][0]["client_id"], "client-a");
    assert_eq!(after["records"][0]["project_id"], "project-a");
    assert_eq!(after["source_references"][0]["source_id"], "source-a");
    assert_eq!(f.receipt_count().await, 1);

    let duplicate = f.post(Fixture::payload(), verified).await;
    assert_eq!(duplicate.status, 201);
    assert_eq!(duplicate.body, outcome.body);
    for (field, changed) in [
        ("title", "Different content"),
        ("task_id", "same-scope-other-task"),
    ] {
        let mut input = Fixture::payload();
        input[field] = json!(changed);
        let conflict = f.post(input, verified).await;
        assert_eq!(conflict.status, 409);
        assert_eq!(conflict.body["code"], "idempotency_conflict");
    }
    assert_eq!(f.client.business_snapshot().await, after);
    assert_eq!(f.receipt_count().await, 1);

    let mut fact = Fixture::payload();
    fact["epistemic_kind"] = json!("verified_fact");
    fact["submission_id"] = json!("df939fe8-4615-4c0d-a636-90bad64b266b");
    let confirmation = f.post(fact, verified).await;
    assert_eq!(confirmation.status, 201);
    let saved = f.client.business_snapshot().await;
    let revision = saved["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == confirmation.body["revision_id"])
        .unwrap();
    let record = saved["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == confirmation.body["record_id"])
        .unwrap();
    assert_eq!(revision["record_id"], record["id"]);
    assert_eq!(revision["epistemic_kind"], "verified_fact");
    assert_eq!(record["kind"], "note");
    assert_eq!(f.receipt_count().await, 2);
}

#[tokio::test]
async fn concurrent_replay_binds_one_task_and_revocation_denies_replay() {
    let f = Fixture::new().await;
    let mut other_task = Fixture::payload();
    other_task["task_id"] = json!("same-scope-other-task");
    let (a, b, c) = tokio::join!(
        f.post(Fixture::payload(), verified),
        f.post(Fixture::payload(), verified),
        f.post(other_task, verified),
    );
    match (a.status, b.status, c.status) {
        (201, 201, 409) => assert_eq!(a.body, b.body),
        (409, 409, 201) => {}
        other => panic!("unexpected concurrent result: {other:?}"),
    }
    assert_eq!(f.receipt_count().await, 1);
    let before = f.client.business_snapshot().await;
    sqlx::query("UPDATE insight_grants SET can_write = false WHERE agent_id='insight'")
        .execute(&f.client.pool)
        .await
        .unwrap();
    assert_eq!(f.post(Fixture::payload(), verified).await.status, 403);
    assert_eq!(f.client.business_snapshot().await, before);
    assert_eq!(f.receipt_count().await, 1);
}

#[tokio::test]
async fn inactive_human_cannot_be_bound_or_reclassified_as_technical_author() {
    let f = Fixture::new().await;
    sqlx::query("INSERT INTO agents (id, name) VALUES ('pending-agent','Synthetic')")
        .execute(&f.client.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET active = false WHERE id='two'")
        .execute(&f.client.pool)
        .await
        .unwrap();
    let binding = sqlx::query("INSERT INTO insight_principals VALUES ('pending-agent','two')")
        .execute(&f.client.pool)
        .await;
    assert!(
        binding.is_err(),
        "an inactive human must not be bound as a service author"
    );
    let promote = sqlx::query("UPDATE users SET insight_technical_author = true WHERE id='two'")
        .execute(&f.client.pool)
        .await;
    assert!(promote.is_err(), "an existing account must not be retagged");
    let technical: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM users WHERE insight_technical_author = true AND active = false",
    )
    .fetch_one(&f.client.pool)
    .await
    .unwrap();
    assert_eq!(technical, 2);
}

#[tokio::test]
async fn source_cap_and_duplicate_rejection_precede_the_write_lock() {
    let f = Fixture::new().await;
    sqlx::raw_sql("
        WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<33)
        INSERT INTO original_sources(id,wiki_id,body,content_hash,origin_kind,origin_ref,project_id,contributor_id,received_at)
        SELECT 'batch-'||n,'insight','Synthetic source','hash-'||n,'fixture','fixture-'||n,'project-a','one','2026-11-21' FROM seq;
    ").execute(&f.client.pool).await.unwrap();
    let baseline = f.client.business_snapshot().await;
    let mut lock = f.client.pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(sipibrain::db::BUSINESS_WRITE_LOCK_KEY)
        .execute(&mut *lock)
        .await
        .unwrap();
    let mut payload = Fixture::payload();
    let mut references: Vec<_> = (1..=33).map(|n| format!("batch-{n}")).collect();

    payload["source_ids"] = json!(references);
    assert_eq!(f.post(payload.clone(), verified).await.status, 400);
    payload["source_ids"] = json!(["source-a", "source-a"]);
    assert_eq!(f.post(payload.clone(), verified).await.status, 400);
    let mut assumption = Fixture::payload();
    assumption["epistemic_kind"] = json!("assumption");
    let unauthenticated = f.post(assumption.clone(), |_| {}).await;
    assert_eq!(unauthenticated.status, 401);
    assert_eq!(unauthenticated.body["code"], "unauthenticated");
    let unsupported = f.post(assumption, verified).await;
    assert_eq!(unsupported.status, 400);
    assert_eq!(unsupported.body["code"], "invalid_input");
    lock.rollback().await.unwrap();
    assert_eq!(f.client.business_snapshot().await, baseline);
    assert_eq!(f.receipt_count().await, 0);

    references.pop();
    payload["source_ids"] = json!(references);
    let saved = f.post(payload.clone(), verified).await;
    assert_eq!(saved.status, 201);
    let replay = f.post(payload, verified).await;
    assert_eq!(replay.status, 201);
    assert_eq!(replay.body, saved.body);
    assert_eq!(f.receipt_count().await, 1);
    assert_eq!(
        f.client.business_snapshot().await["source_references"]
            .as_array()
            .unwrap()
            .len(),
        32
    );
}

fn admin_user() -> sipibrain::models::User {
    sipibrain::models::User {
        id: "admin".into(),
        username: "admin".into(),
        role: sipibrain::models::Role::Admin,
    }
}

#[tokio::test]
async fn hu3_citations_verify_direct_lookup_exact_project_permission_and_revocation() {
    let mut f = Fixture::new().await;
    let saved = f.post(Fixture::payload(), verified).await;
    assert_eq!(saved.status, 201);
    let record_id = saved.body["record_id"].as_str().unwrap().to_owned();
    let revision_id = saved.body["revision_id"].as_str().unwrap().to_owned();

    // Agent direct lookup requires can_read=1 and exact (client_id, project_id)
    let path = format!("/api/agent-memory/v1/records/{record_id}?client_id=client-a&project_id=project-a");
    assert_eq!(f.send("GET", &path, None, |_| {}).await.status, 401);
    assert_eq!(f.send("GET", &path, None, verified).await.status, 403);

    sqlx::query("UPDATE insight_grants SET can_read = true WHERE agent_id = 'insight'")
        .execute(&f.client.pool)
        .await
        .unwrap();

    let ok = f.send("GET", &path, None, verified).await;
    assert_eq!(ok.status, 200);
    assert_eq!(ok.body["record_id"], record_id);
    assert_eq!(ok.body["head_revision_id"], revision_id);
    assert_eq!(ok.body["sources"][0]["source_id"], "source-a");
    assert_eq!(ok.body["revisions"][0]["revision_id"], revision_id);

    // Wrong project or missing ID produce identical 403 without revealing existence
    let wrong_proj = f
        .send(
            "GET",
            &format!("/api/agent-memory/v1/records/{record_id}?client_id=client-a&project_id=project-other"),
            None,
            verified,
        )
        .await;
    let missing = f
        .send(
            "GET",
            "/api/agent-memory/v1/records/does-not-exist?client_id=client-a&project_id=project-a",
            None,
            verified,
        )
        .await;
    assert_eq!(wrong_proj.status, 403);
    assert_eq!(missing.status, 403);
    assert_eq!(wrong_proj.body, missing.body);

    // Human reviewer (`one`, already assigned to wiki `insight`) needs explicit project permission
    f.client.session().await;
    f.client.login("one").await;
    let human_url = format!("/api/wikis/insight/insight-citations/{record_id}");
    let no_perm = f.client.get(&human_url).await;
    let missing_human = f
        .client
        .get("/api/wikis/insight/insight-citations/does-not-exist")
        .await;
    assert_eq!(no_perm.status, 404);
    assert_eq!(no_perm.body, missing_human.body);

    // Designate admin as permission manager; granting ONLY project-other still denies uniformly
    sipibrain::services::designate_company_permission_manager(
        &f.client.pool,
        "admin",
        "mgr-insight-hu3",
    )
    .await
    .unwrap();
    let mgr = admin_user();
    sipibrain::insight_memory::grant_human_project_permission(
        &f.client.pool,
        &mgr,
        "one",
        "insight",
        "client-a",
        "project-other",
    )
    .await
    .unwrap();
    let other_proj_human = f.client.get(&human_url).await;
    assert_eq!(other_proj_human.status, 404);
    assert_eq!(other_proj_human.body, missing_human.body);

    // Grant exact (insight, client-a, project-a) permission -> opens citation
    sipibrain::insight_memory::grant_human_project_permission(
        &f.client.pool,
        &mgr,
        "one",
        "insight",
        "client-a",
        "project-a",
    )
    .await
    .unwrap();
    let opened = f.client.get(&human_url).await;
    assert_eq!(opened.status, 200);
    assert_eq!(opened.body["record_id"], record_id);
    assert_eq!(opened.body["sources"][0]["source_id"], "source-a");

    // Revoke permission -> immediate 404 on next request
    sipibrain::insight_memory::revoke_human_project_permission(
        &f.client.pool,
        &mgr,
        "one",
        "insight",
        "client-a",
        "project-a",
    )
    .await
    .unwrap();
    let after_revoke = f.client.get(&human_url).await;
    assert_eq!(after_revoke.status, 404);
    assert_eq!(after_revoke.body, missing_human.body);
}

#[tokio::test]
async fn hu4_revisions_disputes_and_pending_questions_preserve_history_and_scope() {
    let mut f = Fixture::new().await;
    sqlx::raw_sql(
        "UPDATE insight_grants SET can_read = true WHERE agent_id = 'insight';
         INSERT INTO insight_grants (agent_id,client_id,project_id,can_read) VALUES ('insight','client-a','project-other',true);
         INSERT INTO original_sources (id,wiki_id,body,content_hash,origin_kind,origin_ref,project_id,contributor_id,received_at)
         VALUES ('source-a2','insight','Updated decision evidence A2','hash-a2','fixture','fixture-a2','project-a','one','2026-11-22');",
    )
    .execute(&f.client.pool)
    .await
    .unwrap();

    let saved = f.post(Fixture::payload(), verified).await;
    assert_eq!(saved.status, 201);
    let record_id = saved.body["record_id"].as_str().unwrap().to_owned();
    let v1_id = saved.body["revision_id"].as_str().unwrap().to_owned();
    let rev_path = format!("/api/agent-memory/v1/records/{record_id}/revisions");

    let before_invalid = f.client.business_snapshot().await;
    // Unauthorized source (source-other) -> rejected without altering data or creating dispute
    let bad_src = f
        .send(
            "POST",
            &rev_path,
            Some(json!({
                "client_id": "client-a",
                "project_id": "project-a",
                "task_id": "synthetic-rfd-a",
                "submission_id": "11111111-1111-4111-8111-111111111111",
                "base_revision_id": v1_id,
                "epistemic_kind": "decision",
                "body_markdown": "Should fail",
                "source_ids": ["source-other"],
                "explicit_substitution": false,
                "change_note": "Out of scope source"
            })),
            verified,
        )
        .await;
    assert_eq!(bad_src.status, 400);

    // Stale base revision -> rejected without altering data or creating dispute
    let stale = f
        .send(
            "POST",
            &rev_path,
            Some(json!({
                "client_id": "client-a",
                "project_id": "project-a",
                "task_id": "synthetic-rfd-a",
                "submission_id": "22222222-2222-4222-8222-222222222222",
                "base_revision_id": "stale-rev-id",
                "epistemic_kind": "decision",
                "body_markdown": "Should fail stale",
                "source_ids": ["source-a2"],
                "explicit_substitution": true,
                "change_note": "Stale base"
            })),
            verified,
        )
        .await;
    assert_eq!(stale.status, 409);
    assert_eq!(stale.body["code"], "conflict_changed");
    assert_eq!(f.client.business_snapshot().await, before_invalid);

    // Authorized contradiction without explicit substitution -> dispute_recorded, head unchanged
    let dispute_payload = json!({
        "client_id": "client-a",
        "project_id": "project-a",
        "task_id": "synthetic-rfd-a",
        "submission_id": "33333333-3333-4333-8333-333333333333",
        "base_revision_id": v1_id,
        "epistemic_kind": "decision",
        "body_markdown": "Contradicting evidence A2",
        "source_ids": ["source-a2"],
        "explicit_substitution": false,
        "change_note": "Source A2 contradicts decision A without declaring substitution"
    });
    let dispute = f
        .send("POST", &rev_path, Some(dispute_payload.clone()), verified)
        .await;
    assert_eq!(dispute.status, 201);
    assert_eq!(dispute.body["status"], "dispute_recorded");
    assert_eq!(dispute.body["disputed_revision_id"], v1_id);
    assert_eq!(dispute.body["original_source_ids"], json!(["source-a"]));
    assert_eq!(dispute.body["source_ids"], json!(["source-a2"]));

    // Idempotent replay + conflict detection on same submission_id
    let dispute_replay = f
        .send("POST", &rev_path, Some(dispute_payload.clone()), verified)
        .await;
    assert_eq!(dispute_replay.status, 201);
    assert_eq!(dispute_replay.body, dispute.body);

    let mut mutated_dispute = dispute_payload;
    mutated_dispute["change_note"] = json!("Different note");
    assert_eq!(
        f.send("POST", &rev_path, Some(mutated_dispute), verified)
            .await
            .status,
        409
    );

    // Persist pending question on (client-a, project-a)
    let pq_payload = json!({
        "client_id": "client-a",
        "project_id": "project-a",
        "task_id": "synthetic-rfd-a",
        "submission_id": "44444444-4444-4444-8444-444444444444",
        "question_text": "¿El SLA aplica también a reportes nocturnos?",
        "origin_ref": "rfd-sesion-01"
    });
    let pq = f
        .send(
            "POST",
            "/api/agent-memory/v1/pending-questions",
            Some(pq_payload.clone()),
            verified,
        )
        .await;
    assert_eq!(pq.status, 201);
    let pq_replay = f
        .send(
            "POST",
            "/api/agent-memory/v1/pending-questions",
            Some(pq_payload),
            verified,
        )
        .await;
    assert_eq!(pq_replay.status, 201);
    assert_eq!(pq_replay.body, pq.body);

    // Reopen SQLite and verify GET /context separates disputes & pending questions from confirmed antecedentes
    f.client.reopen().await;
    let ctx = f
        .send(
            "GET",
            "/api/agent-memory/v1/context?client_id=client-a&project_id=project-a",
            None,
            verified,
        )
        .await;
    assert_eq!(ctx.status, 200);
    assert_eq!(ctx.body["antecedentes"].as_array().unwrap().len(), 0);
    assert_eq!(ctx.body["disputas"].as_array().unwrap().len(), 1);
    assert_eq!(ctx.body["disputas"][0]["disputed_revision_id"], v1_id);
    assert_eq!(ctx.body["disputas"][0]["original_source_ids"], json!(["source-a"]));
    assert_eq!(ctx.body["disputas"][0]["contradicting_source_ids"], json!(["source-a2"]));
    assert_eq!(ctx.body["preguntas_pendientes"].as_array().unwrap().len(), 1);
    assert_eq!(
        ctx.body["preguntas_pendientes"][0]["question_text"],
        "¿El SLA aplica también a reportes nocturnos?"
    );

    // Other project never sees project-a's pending questions or disputes
    let other_ctx = f
        .send(
            "GET",
            "/api/agent-memory/v1/context?client_id=client-a&project_id=project-other",
            None,
            verified,
        )
        .await;
    assert_eq!(other_ctx.status, 200);
    assert_eq!(other_ctx.body["preguntas_pendientes"], json!([]));
    assert!(other_ctx.body.get("disputas").is_none());

    // Explicit substitution moves head to v2 while preserving v1 and both sources
    let subst = f
        .send(
            "POST",
            &rev_path,
            Some(json!({
                "client_id": "client-a",
                "project_id": "project-a",
                "task_id": "synthetic-rfd-a",
                "submission_id": "55555555-5555-4555-8555-555555555555",
                "base_revision_id": v1_id,
                "epistemic_kind": "decision",
                "body_markdown": "Replaced decision confirmed by source A2",
                "source_ids": ["source-a2"],
                "explicit_substitution": true,
                "change_note": "Source A2 explicitly supersedes decision A"
            })),
            verified,
        )
        .await;
    assert_eq!(subst.status, 201);
    assert_eq!(subst.body["status"], "revision_confirmed");
    let v2_id = subst.body["revision_id"].as_str().unwrap().to_owned();
    assert_ne!(v2_id, v1_id);

    f.client.reopen().await;
    let ctx_after = f
        .send(
            "GET",
            "/api/agent-memory/v1/context?client_id=client-a&project_id=project-a",
            None,
            verified,
        )
        .await;
    assert_eq!(ctx_after.status, 200);
    assert_eq!(ctx_after.body["antecedentes"].as_array().unwrap().len(), 1);
    assert_eq!(ctx_after.body["antecedentes"][0]["revision_id"], v2_id);
    assert!(ctx_after.body.get("disputas").is_none());

    let detail = f
        .send(
            "GET",
            &format!("/api/agent-memory/v1/records/{record_id}?client_id=client-a&project_id=project-a"),
            None,
            verified,
        )
        .await;
    assert_eq!(detail.status, 200);
    assert_eq!(detail.body["revisions"].as_array().unwrap().len(), 2);
    assert_eq!(detail.body["revisions"][0]["revision_id"], v1_id);
    assert_eq!(detail.body["revisions"][1]["revision_id"], v2_id);
    assert_eq!(detail.body["sources"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn hu5_task_usage_records_verified_models_nullable_tokens_and_enforces_human_scope() {
    let mut f = Fixture::new().await;
    sqlx::query("UPDATE insight_grants SET can_read = true WHERE agent_id = 'insight'")
        .execute(&f.client.pool)
        .await
        .unwrap();

    let usage_path = "/api/agent-memory/v1/tasks/synthetic-rfd-a/usage";
    // Unauthenticated rejected
    assert_eq!(
        f.send(
            "PUT",
            usage_path,
            Some(json!({
                "client_id": "client-a",
                "project_id": "project-a",
                "observed_models": ["qwen2.5-coder:1.5b"],
                "total_tokens": 120
            })),
            |_| {}
        )
        .await
        .status,
        401
    );

    // Negative total_tokens rejected with 400
    assert_eq!(
        f.send(
            "PUT",
            usage_path,
            Some(json!({
                "client_id": "client-a",
                "project_id": "project-a",
                "observed_models": ["qwen2.5-coder:1.5b"],
                "total_tokens": -5
            })),
            verified
        )
        .await
        .status,
        400
    );

    // Wrong task scope denied with 403
    assert_eq!(
        f.send(
            "PUT",
            "/api/agent-memory/v1/tasks/foreign-task/usage",
            Some(json!({
                "client_id": "client-a",
                "project_id": "project-a",
                "observed_models": ["qwen2.5-coder:1.5b"],
                "total_tokens": 10
            })),
            verified
        )
        .await
        .status,
        403
    );

    // Partial/unavailable total stays null (never coerced to 0)
    let nullable = f
        .send(
            "PUT",
            usage_path,
            Some(json!({
                "client_id": "client-a",
                "project_id": "project-a",
                "observed_models": ["qwen2.5-coder:1.5b"],
                "total_tokens": null
            })),
            verified,
        )
        .await;
    assert_eq!(nullable.status, 200);
    assert!(nullable.body["total_tokens"].is_null());

    // Observed complete zero is preserved distinctly as 0
    let zero = f
        .send(
            "PUT",
            usage_path,
            Some(json!({
                "client_id": "client-a",
                "project_id": "project-a",
                "observed_models": ["qwen2.5-coder:1.5b"],
                "total_tokens": 0
            })),
            verified,
        )
        .await;
    assert_eq!(zero.status, 200);
    assert_eq!(zero.body["total_tokens"], 0);

    // Complete usage deduplicates observed models and never leaks into GET /context
    let complete = f
        .send(
            "PUT",
            usage_path,
            Some(json!({
                "client_id": "client-a",
                "project_id": "project-a",
                "observed_models": ["qwen2.5-coder:1.5b", "gpt-5.4", "qwen2.5-coder:1.5b"],
                "total_tokens": 1840
            })),
            verified,
        )
        .await;
    assert_eq!(complete.status, 200);
    assert_eq!(
        complete.body["observed_models"],
        json!(["qwen2.5-coder:1.5b", "gpt-5.4"])
    );
    assert_eq!(complete.body["total_tokens"], 1840);

    let ctx = f
        .send(
            "GET",
            "/api/agent-memory/v1/context?client_id=client-a&project_id=project-a",
            None,
            verified,
        )
        .await;
    assert_eq!(ctx.status, 200);
    assert!(!ctx.body.to_string().contains("1840"));
    assert!(!ctx.body.to_string().contains("qwen2.5-coder"));

    // Human usage review endpoint enforces exact project permission and uniform 404
    f.client.session().await;
    f.client.login("one").await;
    let human_url = "/api/wikis/insight/insight-tasks/synthetic-rfd-a/usage";
    let missing_url = "/api/wikis/insight/insight-tasks/does-not-exist/usage";
    let no_perm = f.client.get(human_url).await;
    let missing = f.client.get(missing_url).await;
    assert_eq!(no_perm.status, 404);
    assert_eq!(no_perm.body, missing.body);

    sipibrain::services::designate_company_permission_manager(
        &f.client.pool,
        "admin",
        "mgr-insight-hu5",
    )
    .await
    .unwrap();
    let mgr = admin_user();
    sipibrain::insight_memory::grant_human_project_permission(
        &f.client.pool,
        &mgr,
        "one",
        "insight",
        "client-a",
        "project-other",
    )
    .await
    .unwrap();
    assert_eq!(f.client.get(human_url).await.status, 404);

    sipibrain::insight_memory::grant_human_project_permission(
        &f.client.pool,
        &mgr,
        "one",
        "insight",
        "client-a",
        "project-a",
    )
    .await
    .unwrap();
    let ok = f.client.get(human_url).await;
    assert_eq!(ok.status, 200);
    assert_eq!(ok.body["task_id"], "synthetic-rfd-a");
    assert_eq!(ok.body["client_id"], "client-a");
    assert_eq!(ok.body["project_id"], "project-a");
    assert_eq!(
        ok.body["observed_models"],
        json!(["qwen2.5-coder:1.5b", "gpt-5.4"])
    );
    assert_eq!(ok.body["total_tokens"], 1840);

    sipibrain::insight_memory::revoke_human_project_permission(
        &f.client.pool,
        &mgr,
        "one",
        "insight",
        "client-a",
        "project-a",
    )
    .await
    .unwrap();
    assert_eq!(f.client.get(human_url).await.status, 404);
}
