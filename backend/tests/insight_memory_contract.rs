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
    let activate = sqlx::query("UPDATE users SET active=1 WHERE id='insight-author'")
        .execute(&f.client.pool)
        .await;
    assert!(
        activate
            .unwrap_err()
            .to_string()
            .contains("technical author cannot sign in")
    );
    let active: i64 = sqlx::query_scalar("SELECT active FROM users WHERE id='insight-author'")
        .fetch_one(&f.client.pool)
        .await
        .unwrap();
    assert_eq!(active, 0);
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
    sqlx::query("UPDATE insight_grants SET can_write=0, can_read=1 WHERE agent_id='insight'")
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
    sqlx::query("UPDATE insight_grants SET can_write=0 WHERE agent_id='insight'")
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
    sqlx::query("UPDATE users SET active=0 WHERE id='two'")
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
    let promote = sqlx::query("UPDATE users SET insight_technical_author=1 WHERE id='two'")
        .execute(&f.client.pool)
        .await;
    assert!(promote.is_err(), "an existing account must not be retagged");
    let technical: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM users WHERE insight_technical_author=1 AND active=0",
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
    let lock = f.client.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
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
