mod common;

use axum::{body::Body, http::Request};
use common::{ORIGIN, TestClient};
use http_body_util::BodyExt;
use serde::Deserialize;
use serde_json::{Value, json};
use sipibrain::{
    semantic_index::{
        DEFAULT_MODEL_DIGEST, DEFAULT_PROFILE_ID, EmbedError, EmbedFuture, EmbedKind,
        LocalInferenceWorker, SemanticEmbedder, SemanticProfile, ensure_profile, index_all_pending,
    },
    semantic_search::SemanticRuntime,
};
use std::{
    sync::Arc,
    time::Instant,
};
use tower::ServiceExt;

struct FailingEmbedder;

impl SemanticEmbedder for FailingEmbedder {
    fn embed<'a>(&'a self, _kind: EmbedKind, _texts: &'a [String]) -> EmbedFuture<'a> {
        Box::pin(async { Err(EmbedError::new("inference_unavailable")) })
    }
}

#[derive(Deserialize)]
struct CorpusFixture {
    corpus_id: String,
    authorized_records: Vec<CorpusRecord>,
    unauthorized_distractors: Vec<DistractorRecord>,
    source_only_trap: CorpusRecord,
    queries: Vec<CorpusQuery>,
    source_only_probe_query: String,
}

#[derive(Deserialize)]
struct CorpusRecord {
    id: String,
    epistemic_kind: String,
    title: String,
    body_markdown: String,
    source_body: String,
}

#[derive(Deserialize)]
struct DistractorRecord {
    id: String,
    wiki_id: String,
    title: String,
    body_markdown: String,
    source_body: String,
}

#[derive(Deserialize)]
struct CorpusQuery {
    id: String,
    language: String,
    query: String,
    expected_record_id: String,
}

fn load_corpus() -> CorpusFixture {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/semantic-006/corpus.json");
    let raw = std::fs::read_to_string(path).expect("corpus fixture must exist");
    serde_json::from_str(&raw).expect("corpus fixture must parse")
}

async fn send_raw_post(
    router: &axum::Router,
    cookie: &str,
    csrf: &str,
    origin: Option<&str>,
    path: &str,
    body: Value,
) -> (u16, Option<String>, Value) {
    let mut builder = Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", "application/json");
    if !cookie.is_empty() {
        builder = builder.header("cookie", cookie);
    }
    if !csrf.is_empty() {
        builder = builder.header("X-CSRF-Token", csrf);
    }
    if let Some(o) = origin {
        builder = builder.header("origin", o);
    }
    let resp = router
        .clone()
        .oneshot(builder.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let cache_control = resp
        .headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .map(ToOwned::to_owned);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, cache_control, val)
}

#[tokio::test]
async fn web_contract_validation_csrf_headers_authorization_and_company_scope() {
    let mut client = TestClient::new().await;
    client.seed_accounts().await;
    let profile = SemanticProfile::default_candidate();
    ensure_profile(&client.pool, &profile).await.unwrap();

    // 1. Default runtime keeps semantic search disabled (503) while standard listing remains 200.
    client.session().await;
    client.login("one").await;
    let disabled = client
        .post(
            "/api/wikis/insight/semantic-search",
            json!({"query": "authentication", "limit": 5}),
        )
        .await;
    assert_eq!(disabled.status, 503);
    assert_eq!(disabled.body["code"], "service_unavailable");
    assert_eq!(client.get("/api/wikis/insight/records").await.status, 200);

    // 2. Mount isolated eval runtime to test validation, CSRF, headers, and authorization.
    let worker = Arc::new(LocalInferenceWorker::from_repo_root());
    let eval_runtime = SemanticRuntime {
        embedder: worker.clone(),
        expected_profile_id: DEFAULT_PROFILE_ID.into(),
        expected_model_digest: DEFAULT_MODEL_DIGEST.into(),
        deployed_artifact_digest: DEFAULT_MODEL_DIGEST.into(),
        isolated_eval_mode: true,
    };
    client.router = sipibrain::api::application_with_semantic(
        client.pool.clone(),
        ORIGIN,
        &client.root,
        eval_runtime.clone(),
    )
    .await
    .unwrap();

    // Unauthenticated call with pre-login session + valid CSRF -> 401.
    let mut anon = TestClient {
        root: client.root.clone(),
        db: client.db.clone(),
        pool: client.pool.clone(),
        router: client.router.clone(),
        cookie: String::new(),
        csrf: String::new(),
    };
    anon.session().await;
    let unauth_reply = anon
        .post(
            "/api/wikis/insight/semantic-search",
            json!({"query": "authentication"}),
        )
        .await;
    assert_eq!(unauth_reply.status, 401);

    // Bad Origin -> 403.
    let (bad_origin_status, _, bad_origin_body) = send_raw_post(
        &client.router,
        &client.cookie,
        &client.csrf,
        Some("http://evil.example"),
        "/api/wikis/insight/semantic-search",
        json!({"query": "authentication"}),
    )
    .await;
    assert_eq!(bad_origin_status, 403);
    assert_eq!(bad_origin_body["code"], "invalid_request_origin");

    // Missing CSRF -> 403.
    let (no_csrf_status, _, _) = send_raw_post(
        &client.router,
        &client.cookie,
        "",
        Some(ORIGIN),
        "/api/wikis/insight/semantic-search",
        json!({"query": "authentication"}),
    )
    .await;
    assert_eq!(no_csrf_status, 403);

    // Invalid queries and limits -> 400 (no silent truncation, strict integer limits, deny unknown fields).
    let too_long = "a".repeat(513);
    for invalid in [
        json!({"query": ""}),
        json!({"query": "   \t\n  "}),
        json!({"query": too_long}),
        json!({"query": "valid", "limit": 0}),
        json!({"query": "valid", "limit": 21}),
        json!({"query": "valid", "limit": 3.5}),
        json!({"query": "valid", "limit": "5"}),
        json!({"query": "valid", "wiki_id": "estimator"}),
    ] {
        let reply = client
            .post("/api/wikis/insight/semantic-search", invalid)
            .await;
        assert_eq!(reply.status, 400);
    }

    // Unassigned programmer (`two`) AND unassigned admin (`admin`) get indistinguishable 404.
    for username in ["two", "admin"] {
        let mut other = client.fork(username).await;
        other.router = sipibrain::api::application_with_semantic(
            other.pool.clone(),
            ORIGIN,
            &other.root,
            eval_runtime.clone(),
        )
        .await
        .unwrap();
        let unauth_wiki = other
            .post(
                "/api/wikis/insight/semantic-search",
                json!({"query": "authentication", "limit": 5}),
            )
            .await;
        let missing_wiki = other
            .post(
                "/api/wikis/nonexistent-wiki/semantic-search",
                json!({"query": "authentication", "limit": 5}),
            )
            .await;
        assert_eq!(unauth_wiki.status, 404);
        assert_eq!(missing_wiki.status, 404);
        assert_eq!(unauth_wiki.body, missing_wiki.body);
    }

    // Company-scoped record isolation & immediate revocation.
    sqlx::raw_sql(
        "INSERT INTO company_permission_managers(user_id, designated_at, designation_ref, active)
             VALUES ('admin', '2026-12-01T00:00:00Z', 'ref-admin-1', true);
         INSERT INTO company_compartments(id, wiki_id, company_id, display_name, created_at)
             VALUES ('cc-1', 'insight', 'comp-secret', 'Secret Corp', '2026-12-01T00:00:00Z');
         INSERT INTO original_sources(id, wiki_id, body, content_hash, origin_kind, origin_ref, contributor_id, received_at)
             VALUES ('src-comp', 'insight', 'Company confidential source', 'hash-comp', 'fixture', 'comp', 'one', '2026-12-01T00:00:00Z'),
                    ('src-pub', 'insight', 'Public wiki source', 'hash-pub', 'fixture', 'pub', 'one', '2026-12-01T00:00:00Z');
         INSERT INTO records(id, wiki_id, title, kind, head_revision_id, generation, state, company_id)
             VALUES ('rec-comp', 'insight', 'Secret company billing policy', 'decision', 'rev-comp', 1, 'active', 'comp-secret'),
                    ('rec-pub', 'insight', 'General workspace billing notes', 'note', 'rev-pub', 1, 'active', NULL);
         INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
             VALUES ('rev-comp', 'rec-comp', NULL, 'Secret company invoice and IVA tax rules.', 'one', '2026-12-01T00:00:00Z', 'decision'),
                    ('rev-pub', 'rec-pub', NULL, 'General billing terminology notes.', 'one', '2026-12-01T00:00:00Z', 'verified_fact');
         INSERT INTO source_references(revision_id, source_id)
             VALUES ('rev-comp', 'src-comp'), ('rev-pub', 'src-pub');",
    )
    .execute(&client.pool)
    .await
    .unwrap();
    index_all_pending(&client.pool, worker.as_ref(), DEFAULT_PROFILE_ID, 100)
        .await
        .unwrap();

    // Without company can_read, `rec-comp` MUST NOT appear; check Cache-Control and response shape too.
    let (status_no_comp, cache_hdr, body_no_comp) = send_raw_post(
        &client.router,
        &client.cookie,
        &client.csrf,
        Some(ORIGIN),
        "/api/wikis/insight/semantic-search",
        json!({"query": "invoice and IVA tax rules", "limit": 5}),
    )
    .await;
    assert_eq!(status_no_comp, 200);
    assert_eq!(cache_hdr.as_deref(), Some("no-store"));
    let results = body_no_comp["results"].as_array().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["record_id"], "rec-pub");
    // Verify exact minimal JSON keys (no score/distance/total).
    let keys: Vec<&String> = results[0].as_object().unwrap().keys().collect();
    assert_eq!(keys.len(), 4);
    assert!(results[0].get("score").is_none());
    assert!(results[0].get("distance").is_none());
    assert!(body_no_comp.get("total").is_none());

    // Grant company read permission -> `rec-comp` becomes visible immediately.
    sqlx::query(
        "INSERT INTO company_permissions(id, subject_kind, subject_id, wiki_id, company_id, action, granted_by, granted_at)
         VALUES ('cp-1', 'user', 'one', 'insight', 'comp-secret', 'read', 'admin', 1796083200)",
    )
    .execute(&client.pool)
    .await
    .unwrap();
    let with_comp = client
        .post(
            "/api/wikis/insight/semantic-search",
            json!({"query": "invoice and IVA tax rules", "limit": 5}),
        )
        .await;
    assert_eq!(with_comp.status, 200);
    let ids: Vec<&str> = with_comp.body["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["record_id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&"rec-comp"));

    // Revoke company read permission -> `rec-comp` disappears immediately.
    sqlx::query("UPDATE company_permissions SET revoked_at = 1796169600 WHERE id = 'cp-1'")
        .execute(&client.pool)
        .await
        .unwrap();
    let after_comp_revoke = client
        .post(
            "/api/wikis/insight/semantic-search",
            json!({"query": "invoice and IVA tax rules", "limit": 5}),
        )
        .await;
    assert_eq!(after_comp_revoke.status, 200);
    let ids_after: Vec<&str> = after_comp_revoke.body["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["record_id"].as_str().unwrap())
        .collect();
    assert!(!ids_after.contains(&"rec-comp"));

    // Revoke wiki assignment -> immediate 404 on next call.
    sqlx::query("DELETE FROM wiki_assignments WHERE user_id = 'one' AND wiki_id = 'insight'")
        .execute(&client.pool)
        .await
        .unwrap();
    let revoked = client
        .post(
            "/api/wikis/insight/semantic-search",
            json!({"query": "invoice", "limit": 5}),
        )
        .await;
    assert_eq!(revoked.status, 404);

    // Restore assignment, swap to FailingEmbedder -> 503 while GET /records still works.
    sqlx::query("INSERT INTO wiki_assignments(user_id,wiki_id,assigned_by,assigned_at) VALUES('one','insight','admin','2026-12-01')")
        .execute(&client.pool)
        .await
        .unwrap();
    client.router = sipibrain::api::application_with_semantic(
        client.pool.clone(),
        ORIGIN,
        &client.root,
        SemanticRuntime {
            embedder: Arc::new(FailingEmbedder),
            ..eval_runtime
        },
    )
    .await
    .unwrap();
    let failed_inf = client
        .post(
            "/api/wikis/insight/semantic-search",
            json!({"query": "invoice", "limit": 5}),
        )
        .await;
    assert_eq!(failed_inf.status, 503);
    assert_eq!(client.get("/api/wikis/insight/records").await.status, 200);
}

#[tokio::test]
async fn web_channel_sc003_corpus_accuracy_latency_isolation_and_source_exclusion() {
    let corpus = load_corpus();
    let mut client = TestClient::knowledge().await;
    let profile = SemanticProfile::default_candidate();
    ensure_profile(&client.pool, &profile).await.unwrap();

    // Seed all authorized records + source-only trap + multichunk + distractors in one transaction
    // so DEFERRABLE INITIALLY DEFERRED head_revision FKs validate cleanly on commit.
    let mut tx = client.pool.begin().await.unwrap();
    for rec in &corpus.authorized_records {
        let src_id = format!("src-{}", rec.id);
        let rev_id = format!("rev-{}", rec.id);
        sqlx::query(
            "INSERT INTO original_sources(id, wiki_id, body, content_hash, origin_kind, origin_ref, contributor_id, received_at)
             VALUES ($1, 'insight', $2, $3, 'fixture', 'semantic-006', 'one', '2026-12-01')",
        )
        .bind(&src_id)
        .bind(&rec.source_body)
        .bind(format!("hash-{}", rec.id))
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO records(id, wiki_id, title, kind, head_revision_id, generation, state)
             VALUES ($1, 'insight', $2, 'decision', $3, 1, 'active')",
        )
        .bind(&rec.id)
        .bind(&rec.title)
        .bind(&rev_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
             VALUES ($1, $2, NULL, $3, 'one', '2026-12-01', $4)",
        )
        .bind(&rev_id)
        .bind(&rec.id)
        .bind(&rec.body_markdown)
        .bind(&rec.epistemic_kind)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query("INSERT INTO source_references(revision_id, source_id) VALUES ($1, $2)")
            .bind(&rev_id)
            .bind(&src_id)
            .execute(&mut *tx)
            .await
            .unwrap();
    }

    // Seed source-only trap record in `insight`.
    let trap = &corpus.source_only_trap;
    sqlx::query(
        "INSERT INTO original_sources(id, wiki_id, body, content_hash, origin_kind, origin_ref, contributor_id, received_at)
         VALUES ('src-trap', 'insight', $1, 'hash-trap', 'fixture', 'semantic-006', 'one', '2026-12-01')",
    )
    .bind(&trap.source_body)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO records(id, wiki_id, title, kind, head_revision_id, generation, state)
         VALUES ($1, 'insight', $2, 'note', 'rev-trap', 1, 'active')",
    )
    .bind(&trap.id)
    .bind(&trap.title)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
         VALUES ('rev-trap', $1, NULL, $2, 'one', '2026-12-01', $3)",
    )
    .bind(&trap.id)
    .bind(&trap.body_markdown)
    .bind(&trap.epistemic_kind)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO source_references(revision_id, source_id) VALUES ('rev-trap', 'src-trap')")
        .execute(&mut *tx)
        .await
        .unwrap();

    // Seed multi-chunk record in `insight` to verify deduplication before LIMIT.
    let long_body = (0..320)
        .map(|i| format!("observability audit latency metric token{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    sqlx::query(
        "INSERT INTO records(id, wiki_id, title, kind, head_revision_id, generation, state)
         VALUES ('rec-multichunk', 'insight', 'Long telemetry handbook', 'note', 'rev-multichunk', 1, 'active')",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
         VALUES ('rev-multichunk', 'rec-multichunk', NULL, $1, 'one', '2026-12-01', 'verified_fact')",
    )
    .bind(&long_body)
    .execute(&mut *tx)
    .await
    .unwrap();

    // Seed unauthorized distractors in `estimator`.
    let mut distractor_ids = Vec::new();
    for d in &corpus.unauthorized_distractors {
        distractor_ids.push(d.id.clone());
        let rev_id = format!("rev-{}", d.id);
        let src_id = format!("src-{}", d.id);
        sqlx::query(
            "INSERT INTO original_sources(id, wiki_id, body, content_hash, origin_kind, origin_ref, contributor_id, received_at)
             VALUES ($1, $2, $3, $4, 'fixture', 'semantic-006', 'one', '2026-12-01')",
        )
        .bind(&src_id)
        .bind(&d.wiki_id)
        .bind(&d.source_body)
        .bind(format!("hash-{}", d.id))
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO records(id, wiki_id, title, kind, head_revision_id, generation, state)
             VALUES ($1, $2, $3, 'decision', $4, 1, 'active')",
        )
        .bind(&d.id)
        .bind(&d.wiki_id)
        .bind(&d.title)
        .bind(&rev_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
             VALUES ($1, $2, NULL, $3, 'one', '2026-12-01', 'decision')",
        )
        .bind(&rev_id)
        .bind(&d.id)
        .bind(&d.body_markdown)
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();

    let worker = Arc::new(LocalInferenceWorker::from_repo_root());
    index_all_pending(&client.pool, worker.as_ref(), DEFAULT_PROFILE_ID, 100)
        .await
        .unwrap();

    client.router = sipibrain::api::application_with_semantic(
        client.pool.clone(),
        ORIGIN,
        &client.root,
        SemanticRuntime {
            embedder: worker.clone(),
            expected_profile_id: DEFAULT_PROFILE_ID.into(),
            expected_model_digest: DEFAULT_MODEL_DIGEST.into(),
            deployed_artifact_digest: DEFAULT_MODEL_DIGEST.into(),
            isolated_eval_mode: true,
        },
    )
    .await
    .unwrap();

    // Warm up persistent worker once.
    let _ = client
        .post(
            "/api/wikis/insight/semantic-search",
            json!({"query": "warmup", "limit": 3}),
        )
        .await;

    let mut hits = 0usize;
    let mut latencies_ms = Vec::with_capacity(corpus.queries.len());
    for q in &corpus.queries {
        let start = Instant::now();
        let reply = client
            .post(
                "/api/wikis/insight/semantic-search",
                json!({"query": q.query, "limit": 5}),
            )
            .await;
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        latencies_ms.push(elapsed_ms);
        assert_eq!(reply.status, 200, "query {} failed", q.id);

        let results = reply.body["results"].as_array().unwrap();
        assert!(results.len() <= 5);
        let mut seen = std::collections::HashSet::new();
        for item in results {
            let rid = item["record_id"].as_str().unwrap();
            assert!(
                seen.insert(rid.to_owned()),
                "duplicate record_id {rid} returned before LIMIT"
            );
            assert!(
                !distractor_ids.iter().any(|d| d == rid),
                "unauthorized cross-wiki distractor {rid} leaked on query {} ({})",
                q.id,
                q.language
            );
        }
        if seen.contains(&q.expected_record_id) {
            hits += 1;
        }
    }

    latencies_ms.sort_by(|a, b| a.total_cmp(b));
    let p95_idx = ((latencies_ms.len() as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(latencies_ms.len() - 1);
    let p95_ms = latencies_ms[p95_idx];
    let hit_rate = (hits as f64) / (corpus.queries.len() as f64);

    // Verify source-only probe does NOT rank the trap record at #1 due to source text.
    let trap_probe = client
        .post(
            "/api/wikis/insight/semantic-search",
            json!({"query": corpus.source_only_probe_query, "limit": 1}),
        )
        .await;
    assert_eq!(trap_probe.status, 200);
    let top_trap = trap_probe.body["results"]
        .as_array()
        .unwrap()
        .first()
        .map(|v| v["record_id"].as_str().unwrap());
    assert_ne!(
        top_trap,
        Some(trap.id.as_str()),
        "source_only_trap must never match via original_sources.body"
    );

    println!(
        "SC-003 WEB [{}]: hits={}/{} ({:.1}%), p95={:.2}ms, profile={}, digest={}",
        corpus.corpus_id,
        hits,
        corpus.queries.len(),
        hit_rate * 100.0,
        p95_ms,
        DEFAULT_PROFILE_ID,
        DEFAULT_MODEL_DIGEST
    );
    assert!(
        hit_rate >= 0.90,
        "SC-003 web top-5 hit rate {:.1}% is below required 90%",
        hit_rate * 100.0
    );
}
