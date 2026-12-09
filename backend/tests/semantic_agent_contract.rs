mod common;
#[allow(dead_code)]
#[path = "common/insight_memory.rs"]
mod insight_fixture;

use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use insight_fixture::Fixture;
use serde::Deserialize;
use serde_json::{Value, json};
use sipibrain::{
    insight_memory::{VerifiedInsightAgent, private_router_with_semantic},
    semantic_index::{
        DEFAULT_MODEL_DIGEST, DEFAULT_PROFILE_ID, EmbedError, EmbedFuture, EmbedKind,
        LocalInferenceWorker, SemanticEmbedder, SemanticProfile, ensure_profile, index_all_pending,
    },
    semantic_search::SemanticRuntime,
};
use std::{sync::Arc, time::Instant};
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

#[allow(dead_code)]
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

async fn send_private(
    router: &axum::Router,
    agent_id: Option<&str>,
    method: &str,
    uri: &str,
    payload: Option<Value>,
) -> (u16, Option<String>, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = if let Some(val) = payload {
        builder = builder.header("content-type", "application/json");
        Body::from(val.to_string())
    } else {
        Body::empty()
    };
    let mut req = builder.body(body).unwrap();
    if let Some(agent) = agent_id {
        req.extensions_mut()
            .insert(VerifiedInsightAgent(agent.to_owned()));
    }
    let resp = router.clone().oneshot(req).await.unwrap();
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
async fn public_http_router_never_exposes_agent_semantic_search() {
    let mut f = Fixture::new().await;
    f.client.session().await;
    f.client.login("one").await;
    let reply = f
        .client
        .post(
            "/api/agent-memory/v1/semantic-search",
            json!({"client_id": "client-a", "project_id": "project-a", "query": "RFD"}),
        )
        .await;
    assert_eq!(
        reply.status, 404,
        "agent semantic search MUST NOT be mounted on public HTTP"
    );
}

#[tokio::test]
async fn private_agent_contract_auth_scope_insight_rules_and_degradation() {
    let f = Fixture::new().await;
    let pool = f.client.pool.clone();
    let profile = SemanticProfile::default_candidate();
    ensure_profile(&pool, &profile).await.unwrap();
    sqlx::query("UPDATE insight_grants SET can_read = true WHERE agent_id = 'insight'")
        .execute(&pool)
        .await
        .unwrap();

    // 1. Disabled by default returns 503 while existing /context stays 200.
    let disabled_router = private_router_with_semantic(pool.clone(), SemanticRuntime::default());
    let (st_dis, _, body_dis) = send_private(
        &disabled_router,
        Some("insight"),
        "POST",
        "/semantic-search",
        Some(json!({"client_id": "client-a", "project_id": "project-a", "query": "decision"})),
    )
    .await;
    assert_eq!(st_dis, 503);
    assert_eq!(body_dis["code"], "service_unavailable");
    let (st_ctx, _, _) = send_private(
        &disabled_router,
        Some("insight"),
        "GET",
        "/context?client_id=client-a&project_id=project-a",
        None,
    )
    .await;
    assert_eq!(st_ctx, 200);

    // 2. Mount isolated eval runtime on private router.
    let worker = Arc::new(LocalInferenceWorker::from_repo_root());
    let eval_runtime = SemanticRuntime {
        embedder: worker.clone(),
        expected_profile_id: DEFAULT_PROFILE_ID.into(),
        expected_model_digest: DEFAULT_MODEL_DIGEST.into(),
        deployed_artifact_digest: DEFAULT_MODEL_DIGEST.into(),
        isolated_eval_mode: true,
    };
    let router = private_router_with_semantic(pool.clone(), eval_runtime.clone());

    // Unauthenticated (no VerifiedInsightAgent extension) -> 401.
    let (st_unauth, _, _) = send_private(
        &router,
        None,
        "POST",
        "/semantic-search",
        Some(json!({"client_id": "client-a", "project_id": "project-a", "query": "decision"})),
    )
    .await;
    assert_eq!(st_unauth, 401);

    // Unauthorized client/project -> 403.
    for bad_scope in [
        json!({"client_id": "client-b", "project_id": "project-a", "query": "decision"}),
        json!({"client_id": "client-a", "project_id": "project-other", "query": "decision"}),
        json!({"client_id": "client-b", "project_id": "project-b", "query": "decision"}),
    ] {
        let (st, _, _) = send_private(
            &router,
            Some("insight"),
            "POST",
            "/semantic-search",
            Some(bad_scope),
        )
        .await;
        assert_eq!(st, 403);
    }

    // Asserted agent_id/wiki_id or invalid query/limit -> 400.
    for bad_input in [
        json!({"client_id": "client-a", "project_id": "project-a", "query": "", "limit": 5}),
        json!({"client_id": "client-a", "project_id": "project-a", "query": "decision", "limit": 0}),
        json!({"client_id": "client-a", "project_id": "project-a", "query": "decision", "limit": 21}),
        json!({"client_id": "client-a", "project_id": "project-a", "query": "decision", "agent_id": "insight"}),
        json!({"client_id": "client-a", "project_id": "project-a", "query": "decision", "wiki_id": "insight"}),
    ] {
        let (st, _, _) = send_private(
            &router,
            Some("insight"),
            "POST",
            "/semantic-search",
            Some(bad_input),
        )
        .await;
        assert_eq!(st, 400);
    }

    // Seed 4 records in `insight` (client-a / project-a) testing every Insight filter rule:
    //  a) valid `decision` with `source-a` -> MUST appear.
    //  b) `assumption` with `source-a` -> MUST NOT appear.
    //  c) `verified_fact` with `source-other` (foreign project source) -> MUST NOT appear.
    //  d) `decision` with pending `edit_conflicts` -> MUST NOT appear.
    sqlx::raw_sql(
        "INSERT INTO records(id, wiki_id, title, kind, project_id, client_id, head_revision_id, generation, state) VALUES
            ('rec-ok', 'insight', 'Approved RFD architecture decision', 'decision', 'project-a', 'client-a', 'rev-ok', 1, 'active'),
            ('rec-assumption', 'insight', 'Unverified RFD architecture assumption', 'note', 'project-a', 'client-a', 'rev-assumption', 1, 'active'),
            ('rec-foreign-src', 'insight', 'Decision citing foreign project source', 'decision', 'project-a', 'client-a', 'rev-foreign-src', 1, 'active'),
            ('rec-disputed', 'insight', 'Disputed RFD architecture decision', 'decision', 'project-a', 'client-a', 'rev-disputed', 1, 'active');
         INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind) VALUES
            ('rev-ok', 'rec-ok', NULL, 'Verified RFD decision for project-a.', 'one', '2026-12-01', 'decision'),
            ('rev-assumption', 'rec-assumption', NULL, 'Unverified RFD decision for project-a.', 'one', '2026-12-01', 'assumption'),
            ('rev-foreign-src', 'rec-foreign-src', NULL, 'Verified RFD decision for project-a.', 'one', '2026-12-01', 'verified_fact'),
            ('rev-disputed', 'rec-disputed', NULL, 'Verified RFD decision for project-a.', 'one', '2026-12-01', 'decision');
         INSERT INTO source_references(revision_id, source_id) VALUES
            ('rev-ok', 'source-a'),
            ('rev-assumption', 'source-a'),
            ('rev-foreign-src', 'source-other'),
            ('rev-disputed', 'source-a');
         INSERT INTO edit_conflicts(id, record_id, base_revision_id, generation, state) VALUES
            ('conf-1', 'rec-disputed', 'rev-disputed', 2, 'pending');
         INSERT INTO insight_decision_disputes(id, wiki_id, client_id, project_id, task_id, author_id, record_id, disputed_revision_id, original_source_ids, contradicting_source_ids, note, submission_id, payload_hash, created_at, state) VALUES
            ('disp-1', 'insight', 'client-a', 'project-a', 'synthetic-rfd-a', 'insight-author', 'rec-disputed', 'rev-disputed', '[\"source-a\"]', '[\"source-a\"]', 'Open contradiction', 'sub-disp-1', '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef', '2026-12-01', 'open');",
    )
    .execute(&pool)
    .await
    .unwrap();
    index_all_pending(&pool, worker.as_ref(), DEFAULT_PROFILE_ID, 100)
        .await
        .unwrap();

    let (st_ok, cache_hdr, body_ok) = send_private(
        &router,
        Some("insight"),
        "POST",
        "/semantic-search",
        Some(json!({"client_id": "client-a", "project_id": "project-a", "query": "RFD architecture decision", "limit": 10})),
    )
    .await;
    assert_eq!(st_ok, 200);
    assert_eq!(cache_hdr.as_deref(), Some("no-store"));
    let results = body_ok["results"].as_array().unwrap();
    assert_eq!(results.len(), 1, "only valid non-disputed verified/decision with authorized source must match: {results:?}");
    assert_eq!(results[0]["record_id"], "rec-ok");
    assert_eq!(results[0]["source_ids"], json!(["source-a"]));
    assert!(results[0].get("score").is_none());
    assert!(body_ok.get("total").is_none());

    // Revoke can_read -> immediate 403!
    sqlx::query("UPDATE insight_grants SET can_read = false WHERE agent_id = 'insight'")
        .execute(&pool)
        .await
        .unwrap();
    let (st_revoked, _, _) = send_private(
        &router,
        Some("insight"),
        "POST",
        "/semantic-search",
        Some(json!({"client_id": "client-a", "project_id": "project-a", "query": "RFD"})),
    )
    .await;
    assert_eq!(st_revoked, 403);

    // Restore can_read and simulate inference failure -> 503 while /context remains 200.
    sqlx::query("UPDATE insight_grants SET can_read = true WHERE agent_id = 'insight'")
        .execute(&pool)
        .await
        .unwrap();
    let fail_router = private_router_with_semantic(
        pool.clone(),
        SemanticRuntime {
            embedder: Arc::new(FailingEmbedder),
            ..eval_runtime
        },
    );
    let (st_fail, _, _) = send_private(
        &fail_router,
        Some("insight"),
        "POST",
        "/semantic-search",
        Some(json!({"client_id": "client-a", "project_id": "project-a", "query": "RFD"})),
    )
    .await;
    assert_eq!(st_fail, 503);
    let (st_ctx_ok, _, _) = send_private(
        &fail_router,
        Some("insight"),
        "GET",
        "/context?client_id=client-a&project_id=project-a",
        None,
    )
    .await;
    assert_eq!(st_ctx_ok, 200);
}

#[tokio::test]
async fn agent_channel_sc003_corpus_accuracy_latency_isolation_and_source_exclusion() {
    let corpus = load_corpus();
    let f = Fixture::new().await;
    let pool = f.client.pool.clone();
    let profile = SemanticProfile::default_candidate();
    ensure_profile(&pool, &profile).await.unwrap();
    sqlx::query("UPDATE insight_grants SET can_read = true WHERE agent_id = 'insight'")
        .execute(&pool)
        .await
        .unwrap();

    // Seed all 12 authorized corpus records + trap + distractors inside one transaction
    // so DEFERRABLE INITIALLY DEFERRED head_revision FKs validate cleanly on commit.
    let mut tx = pool.begin().await.unwrap();
    for rec in &corpus.authorized_records {
        let src_id = format!("src-{}", rec.id);
        let rev_id = format!("rev-{}", rec.id);
        sqlx::query(
            "INSERT INTO original_sources(id, wiki_id, body, content_hash, origin_kind, origin_ref, project_id, contributor_id, received_at)
             VALUES ($1, 'insight', $2, $3, 'fixture', 'semantic-006', 'project-a', 'one', '2026-12-01')",
        )
        .bind(&src_id)
        .bind(&rec.source_body)
        .bind(format!("hash-{}", rec.id))
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO records(id, wiki_id, title, kind, project_id, client_id, head_revision_id, generation, state)
             VALUES ($1, 'insight', $2, 'decision', 'project-a', 'client-a', $3, 1, 'active')",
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

    // Seed source-only trap record in `insight` (client-a / project-a).
    let trap = &corpus.source_only_trap;
    sqlx::query(
        "INSERT INTO original_sources(id, wiki_id, body, content_hash, origin_kind, origin_ref, project_id, contributor_id, received_at)
         VALUES ('src-trap', 'insight', $1, 'hash-trap', 'fixture', 'semantic-006', 'project-a', 'one', '2026-12-01')",
    )
    .bind(&trap.source_body)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO records(id, wiki_id, title, kind, project_id, client_id, head_revision_id, generation, state)
         VALUES ($1, 'insight', $2, 'note', 'project-a', 'client-a', 'rev-trap', 1, 'active')",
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

    // Seed unauthorized distractors in `estimator` AND in `insight/project-other`.
    let mut distractor_ids = vec!["rec-other-proj".to_owned()];
    sqlx::raw_sql(
        "INSERT INTO records(id, wiki_id, title, kind, project_id, client_id, head_revision_id, generation, state)
         VALUES ('rec-other-proj', 'insight', 'Autenticacion contrasena acceso sesion proyecto ajeno', 'decision', 'project-other', 'client-a', 'rev-other-proj', 1, 'active');
         INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
         VALUES ('rev-other-proj', 'rec-other-proj', NULL, 'Credenciales de acceso y contrasena de otro proyecto.', 'one', '2026-12-01', 'decision');
         INSERT INTO source_references(revision_id, source_id) VALUES ('rev-other-proj', 'source-other');",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    for d in &corpus.unauthorized_distractors {
        distractor_ids.push(d.id.clone());
        let rev_id = format!("rev-{}", d.id);
        sqlx::query(
            "INSERT INTO records(id, wiki_id, title, kind, project_id, client_id, head_revision_id, generation, state)
             VALUES ($1, $2, $3, 'decision', 'project-a', 'client-a', $4, 1, 'active')",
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
        sqlx::query("INSERT INTO source_references(revision_id, source_id) VALUES ($1, 'source-foreign')")
            .bind(&rev_id)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();

    let worker = Arc::new(LocalInferenceWorker::from_repo_root());
    index_all_pending(&pool, worker.as_ref(), DEFAULT_PROFILE_ID, 100)
        .await
        .unwrap();

    let router = private_router_with_semantic(
        pool.clone(),
        SemanticRuntime {
            embedder: worker.clone(),
            expected_profile_id: DEFAULT_PROFILE_ID.into(),
            expected_model_digest: DEFAULT_MODEL_DIGEST.into(),
            deployed_artifact_digest: DEFAULT_MODEL_DIGEST.into(),
            isolated_eval_mode: true,
        },
    );

    // Warm up persistent worker once.
    let _ = send_private(
        &router,
        Some("insight"),
        "POST",
        "/semantic-search",
        Some(json!({"client_id": "client-a", "project_id": "project-a", "query": "warmup", "limit": 3})),
    )
    .await;

    let mut hits = 0usize;
    let mut latencies_ms = Vec::with_capacity(corpus.queries.len());
    for q in &corpus.queries {
        let start = Instant::now();
        let (status, _, body) = send_private(
            &router,
            Some("insight"),
            "POST",
            "/semantic-search",
            Some(json!({"client_id": "client-a", "project_id": "project-a", "query": q.query, "limit": 5})),
        )
        .await;
        latencies_ms.push(start.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(status, 200, "agent query {} failed", q.id);

        let results = body["results"].as_array().unwrap();
        assert!(results.len() <= 5);
        let mut seen = std::collections::HashSet::new();
        for item in results {
            let rid = item["record_id"].as_str().unwrap();
            assert!(seen.insert(rid.to_owned()));
            assert!(
                !distractor_ids.iter().any(|d| d == rid),
                "unauthorized distractor {rid} leaked on agent query {} ({})",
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

    // Verify source-only probe does NOT rank trap at #1 via source text.
    let (st_trap, _, body_trap) = send_private(
        &router,
        Some("insight"),
        "POST",
        "/semantic-search",
        Some(json!({"client_id": "client-a", "project_id": "project-a", "query": corpus.source_only_probe_query, "limit": 1})),
    )
    .await;
    assert_eq!(st_trap, 200);
    let top_trap = body_trap["results"]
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
        "SC-003 AGENT [{}]: hits={}/{} ({:.1}%), p95={:.2}ms, profile={}, digest={}",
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
        "SC-003 agent top-5 hit rate {:.1}% is below required 90%",
        hit_rate * 100.0
    );
}
