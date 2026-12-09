mod common;
#[allow(dead_code)]
#[path = "common/insight_memory.rs"]
mod insight_fixture;

use axum::{body::Body, http::Request};
use common::{ORIGIN, TestClient};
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
use std::{collections::HashSet, sync::Arc, time::Instant};
use tower::ServiceExt;

struct FailingEmbedder;

impl SemanticEmbedder for FailingEmbedder {
    fn embed<'a>(&'a self, _kind: EmbedKind, _texts: &'a [String]) -> EmbedFuture<'a> {
        Box::pin(async { Err(EmbedError::new("inference_unavailable")) })
    }
}

#[derive(Deserialize)]
struct GraphCorpus {
    entities: Vec<CorpusEntity>,
    edges: Vec<CorpusEdge>,
    records: Vec<CorpusRecord>,
    hybrid_queries: Vec<HybridQuery>,
}

#[derive(Deserialize)]
struct CorpusEntity {
    id: String,
    entity_type: String,
    canonical_key: String,
    name: String,
    description: String,
}

#[derive(Deserialize)]
struct CorpusEdge {
    id: String,
    source: String,
    target: String,
    relation_type: String,
    rationale: String,
}

#[derive(Deserialize)]
struct CorpusRecord {
    id: String,
    title: String,
    body_markdown: String,
    entity_id: String,
}

#[derive(Deserialize)]
struct HybridQuery {
    id: String,
    query: String,
    expected_record_id: String,
    expected_neighbor_entity_id: String,
    expected_2hop_entity_id: String,
}

fn load_graph_corpus() -> GraphCorpus {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/graph-009/corpus.json");
    let raw = std::fs::read_to_string(path).expect("graph-009 corpus must exist");
    serde_json::from_str(&raw).expect("graph-009 corpus must parse")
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

async fn seed_corpus_for_project(
    pool: &sqlx::PgPool,
    corpus: &GraphCorpus,
    client_id: Option<&str>,
    project_id: Option<&str>,
    source_id: &str,
) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO original_sources(id,wiki_id,body,content_hash,origin_kind,origin_ref,project_id,contributor_id,received_at)
         VALUES ($1,'insight','Synthetic hybrid graph baseline','hash-hyb-009','fixture','graph-009',$2,'one','2026-12-09T00:00:00Z')
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(source_id)
    .bind(project_id)
    .execute(&mut *tx)
    .await
    .unwrap();

    for e in &corpus.entities {
        sqlx::query(
            "INSERT INTO tech_entities
             (id, wiki_id, entity_type, canonical_key, name, description,
              client_id, project_id, company_id, epistemic_kind, state,
              author_id, created_at, updated_at)
             VALUES ($1,'insight',$2,$3,$4,$5,$6,$7,NULL,'verified_fact','active','one','2026-12-09T00:00:00Z','2026-12-09T00:00:00Z')",
        )
        .bind(&e.id)
        .bind(&e.entity_type)
        .bind(&e.canonical_key)
        .bind(&e.name)
        .bind(&e.description)
        .bind(client_id)
        .bind(project_id)
        .execute(&mut *tx)
        .await
        .unwrap();

        sqlx::query("INSERT INTO tech_entity_sources(entity_id, source_id) VALUES ($1, $2)")
            .bind(&e.id)
            .bind(source_id)
            .execute(&mut *tx)
            .await
            .unwrap();
    }

    for ed in &corpus.edges {
        sqlx::query(
            "INSERT INTO tech_dependency_edges
             (id, wiki_id, source_entity_id, target_entity_id, relation_type,
              rationale, epistemic_kind, state, superseded_by_edge_id,
              author_id, created_at, updated_at)
             VALUES ($1,'insight',$2,$3,$4,$5,'verified_fact','active',NULL,'one','2026-12-09T00:00:00Z','2026-12-09T00:00:00Z')",
        )
        .bind(&ed.id)
        .bind(&ed.source)
        .bind(&ed.target)
        .bind(&ed.relation_type)
        .bind(&ed.rationale)
        .execute(&mut *tx)
        .await
        .unwrap();

        sqlx::query("INSERT INTO tech_dependency_edge_sources(edge_id, source_id) VALUES ($1, $2)")
            .bind(&ed.id)
            .bind(source_id)
            .execute(&mut *tx)
            .await
            .unwrap();
    }

    for rec in &corpus.records {
        let rev_id = format!("rev-{}", rec.id);
        sqlx::query(
            "INSERT INTO records(id, wiki_id, title, kind, client_id, project_id, head_revision_id, generation, state)
             VALUES ($1, 'insight', $2, 'decision', $3, $4, $5, 1, 'active')",
        )
        .bind(&rec.id)
        .bind(&rec.title)
        .bind(client_id)
        .bind(project_id)
        .bind(&rev_id)
        .execute(&mut *tx)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
             VALUES ($1, $2, NULL, $3, 'one', '2026-12-09T00:00:00Z', 'verified_fact')",
        )
        .bind(&rev_id)
        .bind(&rec.id)
        .bind(&rec.body_markdown)
        .execute(&mut *tx)
        .await
        .unwrap();

        sqlx::query("INSERT INTO source_references(revision_id, source_id) VALUES ($1, $2)")
            .bind(&rev_id)
            .bind(source_id)
            .execute(&mut *tx)
            .await
            .unwrap();

        sqlx::query(
            "INSERT INTO tech_entity_knowledge_links(wiki_id, entity_id, record_id, link_kind, author_id, created_at)
             VALUES ('insight', $1, $2, 'documents', 'one', '2026-12-09T00:00:00Z')",
        )
        .bind(&rec.entity_id)
        .bind(&rec.id)
        .execute(&mut *tx)
        .await
        .unwrap();
    }

    // Source-only trap: unique marker ONLY in original_sources.body, never in title/body_markdown.
    sqlx::query(
        "INSERT INTO original_sources(id,wiki_id,body,content_hash,origin_kind,origin_ref,project_id,contributor_id,received_at)
         VALUES ('src-trap-009','insight','ZXQ-UNINDEXED-SOURCE-ONLY-SENTINEL-991','hash-trap-009','fixture','trap',$1,'one','2026-12-09T00:00:00Z')",
    )
    .bind(project_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO records(id, wiki_id, title, kind, client_id, project_id, head_revision_id, generation, state)
         VALUES ('rec-trap-009', 'insight', 'Generic operational note', 'note', $1, $2, 'rev-trap-009', 1, 'active')",
    )
    .bind(client_id)
    .bind(project_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
         VALUES ('rev-trap-009', 'rec-trap-009', NULL, 'Routine maintenance log entry without special markers.', 'one', '2026-12-09T00:00:00Z', 'verified_fact')",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO source_references(revision_id, source_id) VALUES ('rev-trap-009', 'src-trap-009')")
        .execute(&mut *tx)
        .await
        .unwrap();

    // Foreign distractor in `estimator` wiki (must never leak to `insight`).
    sqlx::query(
        "INSERT INTO original_sources(id,wiki_id,body,content_hash,origin_kind,origin_ref,project_id,contributor_id,received_at)
         VALUES ('src-est-dist','estimator','Estimator billing secret','hash-est-dist','fixture','dist',$1,'two','2026-12-09T00:00:00Z')",
    )
    .bind(project_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO records(id, wiki_id, title, kind, client_id, project_id, head_revision_id, generation, state)
         VALUES ('rec-est-dist', 'estimator', 'Electronic invoice tax calculation SRI estimator secret', 'decision', $1, $2, 'rev-est-dist', 1, 'active')",
    )
    .bind(client_id)
    .bind(project_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
         VALUES ('rev-est-dist', 'rec-est-dist', NULL, 'Electronic billing IVA SRI estimator private copy.', 'two', '2026-12-09T00:00:00Z', 'verified_fact')",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO source_references(revision_id, source_id) VALUES ('rev-est-dist', 'src-est-dist')")
        .execute(&mut *tx)
        .await
        .unwrap();

    tx.commit().await.unwrap();
}

#[tokio::test]
async fn sc003_and_sc004_web_hybrid_context_coverage_latency_and_graceful_degradation() {
    let mut client = TestClient::new().await;
    client.seed_accounts().await;
    let corpus = load_graph_corpus();
    seed_corpus_for_project(&client.pool, &corpus, None, None, "src-g009-web").await;

    let profile = SemanticProfile::default_candidate();
    ensure_profile(&client.pool, &profile).await.unwrap();

    // SC-004 part 1: With default runtime (semantic disabled), query-only hybrid -> 503,
    // anchor-based hybrid -> 200 with semantic_status: "unavailable" + full structural expansion,
    // and /graph/entities + /impact + /records stay 200 OK.
    client.session().await;
    client.login("one").await;
    let q_only_disabled = client
        .post(
            "/api/wikis/insight/hybrid-context",
            json!({"query": "factura electronica SRI", "max_hops": 2, "limit": 10}),
        )
        .await;
    assert_eq!(q_only_disabled.status, 503);
    assert_eq!(q_only_disabled.body["code"], "service_unavailable");

    let anchor_degraded = client
        .post(
            "/api/wikis/insight/hybrid-context",
            json!({
                "query": "factura electronica SRI",
                "anchor_entity_ids": ["ent-svc-billing"],
                "max_hops": 2,
                "limit": 10
            }),
        )
        .await;
    assert_eq!(anchor_degraded.status, 200);
    assert_eq!(anchor_degraded.body["semantic_status"], "unavailable");
    let degraded_entities: HashSet<&str> = anchor_degraded.body["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["entity_id"].as_str().unwrap())
        .collect();
    assert!(degraded_entities.contains("ent-svc-billing"));
    assert!(degraded_entities.contains("ent-team-fiscal"));
    assert!(degraded_entities.contains("ent-sap-fi"));
    assert_eq!(client.get("/api/wikis/insight/graph/entities").await.status, 200);
    assert_eq!(
        client
            .get("/api/wikis/insight/graph/entities/ent-svc-billing/impact")
            .await
            .status,
        200
    );
    assert_eq!(client.get("/api/wikis/insight/records").await.status, 200);

    // Index corpus with pinned local multilingual-e5-small worker (zero network downloads).
    let worker = Arc::new(LocalInferenceWorker::from_repo_root());
    index_all_pending(&client.pool, worker.as_ref(), DEFAULT_PROFILE_ID, 200)
        .await
        .unwrap();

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

    // Warm up persistent worker once (matching semantic_web_contract.rs).
    let _ = client
        .post(
            "/api/wikis/insight/hybrid-context",
            json!({"query": "warmup", "max_hops": 1, "limit": 3}),
        )
        .await;

    // SC-003: Evaluate all 10 cross-component hybrid queries on Web channel,
    // plus a second timed pass (20 total samples) so p95 is a genuine 95th percentile (not p100 max).
    let mut passed = 0usize;
    let mut latencies_ms = Vec::with_capacity(corpus.hybrid_queries.len() * 2);
    for pass in 0..2 {
        for hq in &corpus.hybrid_queries {
            if pass == 0 {
                // Semantic-only baseline has 0 structural entities.
                let sem_only = client
                    .post(
                        "/api/wikis/insight/semantic-search",
                        json!({"query": hq.query, "limit": 5}),
                    )
                    .await;
                assert_eq!(sem_only.status, 200);
                assert!(sem_only.body.get("entities").is_none());
            }

            let t0 = Instant::now();
            let hyb = client
                .post(
                    "/api/wikis/insight/hybrid-context",
                    json!({"query": hq.query, "max_hops": 2, "limit": 10}),
                )
                .await;
            latencies_ms.push(t0.elapsed().as_millis());
            assert_eq!(hyb.status, 200, "query {} failed", hq.id);
            assert_eq!(hyb.body["semantic_status"], "enabled");
            assert!(hyb.body.get("total").is_none());

            if pass == 0 {
                let rec_ids: Vec<&str> = hyb.body["records"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|r| {
                        assert!(r.get("score").is_none(), "no raw score allowed");
                        assert!(r.get("distance").is_none(), "no raw distance allowed");
                        r["record_id"].as_str().unwrap()
                    })
                    .collect();
                // Zero leaks from estimator wiki and zero duplicate record_ids.
                assert!(!rec_ids.contains(&"rec-est-dist"));
                assert_eq!(rec_ids.len(), rec_ids.iter().collect::<HashSet<_>>().len());

                let ent_ids: HashSet<&str> = hyb.body["entities"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| e["entity_id"].as_str().unwrap())
                    .collect();

                if rec_ids.contains(&hq.expected_record_id.as_str())
                    && ent_ids.contains(hq.expected_neighbor_entity_id.as_str())
                    && ent_ids.contains(hq.expected_2hop_entity_id.as_str())
                {
                    passed += 1;
                }
            }
        }
    }

    latencies_ms.sort_unstable();
    let p95 = latencies_ms[((latencies_ms.len() as f64 * 0.95).ceil() as usize).saturating_sub(1)];
    eprintln!(
        "SC-003 Web Hybrid Context: passed={}/{} ({:.1}%), p95={}ms, max={}ms",
        passed,
        corpus.hybrid_queries.len(),
        (passed as f64 / corpus.hybrid_queries.len() as f64) * 100.0,
        p95,
        latencies_ms.last().copied().unwrap_or(0)
    );
    assert!(
        passed >= 9,
        "SC-003 requires >= 90% cross-component hybrid coverage, got {passed}/10"
    );
    assert!(
        p95 < 250,
        "SC-003 requires p95 < 250ms on synthetic corpus, got {p95}ms"
    );

    // T024: Verify 70 % semantic / 30 % graph-expansion mixed quota & redistribution (FR-009):
    // - limit = 5 -> graph_quota = max(1, floor(5 * 30 / 100)) = 1, semantic_quota = 4
    // - limit = 2 -> graph_quota = 0, semantic_quota = 2
    let quota_5 = client
        .post(
            "/api/wikis/insight/hybrid-context",
            json!({
                "query": "factura electronica impuestos SRI comprobante tributario",
                "max_hops": 2,
                "limit": 5
            }),
        )
        .await;
    assert_eq!(quota_5.status, 200);
    let q5_recs = quota_5.body["records"].as_array().unwrap();
    assert_eq!(q5_recs.len(), 5);
    let q5_sem_count = q5_recs.iter().filter(|r| r["origin"] == "semantic").count();
    let q5_graph_count = q5_recs
        .iter()
        .filter(|r| r["origin"] == "graph_expansion")
        .count();
    assert_eq!(
        q5_sem_count, 4,
        "limit=5 with distinct graph neighbor records must allocate 4 semantic slots"
    );
    assert_eq!(
        q5_graph_count, 1,
        "limit=5 must reserve 1 graph_expansion slot (30% floor, min 1)"
    );
    // Semantic hits must precede graph_expansion hits, with 0 duplicates.
    assert_eq!(q5_recs[4]["origin"], "graph_expansion");
    let q5_ids: HashSet<&str> = q5_recs
        .iter()
        .map(|r| r["record_id"].as_str().unwrap())
        .collect();
    assert_eq!(q5_ids.len(), 5);

    let quota_2 = client
        .post(
            "/api/wikis/insight/hybrid-context",
            json!({
                "query": "factura electronica impuestos SRI comprobante tributario",
                "max_hops": 2,
                "limit": 2
            }),
        )
        .await;
    assert_eq!(quota_2.status, 200);
    let q2_recs = quota_2.body["records"].as_array().unwrap();
    assert_eq!(q2_recs.len(), 2);
    assert!(
        q2_recs.iter().all(|r| r["origin"] == "semantic"),
        "limit < 3 must prioritize semantic hits (graph_quota = 0)"
    );

    // Source-only trap MUST NEVER rank first for unindexed sentinel marker.
    let trap = client
        .post(
            "/api/wikis/insight/hybrid-context",
            json!({"query": "ZXQ-UNINDEXED-SOURCE-ONLY-SENTINEL-991", "max_hops": 1, "limit": 3}),
        )
        .await;
    assert_eq!(trap.status, 200);
    assert_ne!(
        trap.body["records"][0]["record_id"].as_str(),
        Some("rec-trap-009"),
        "original_sources.body must never be indexed"
    );

    // SC-004 part 2: FailingEmbedder degrades cleanly to 503 (query-only) or 200 unavailable (with anchor).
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
    let fail_q = client
        .post(
            "/api/wikis/insight/hybrid-context",
            json!({"query": "factura electronica"}),
        )
        .await;
    assert_eq!(fail_q.status, 503);
    let fail_anchor = client
        .post(
            "/api/wikis/insight/hybrid-context",
            json!({"query": "factura electronica", "anchor_entity_ids": ["ent-sap-fi"]}),
        )
        .await;
    assert_eq!(fail_anchor.status, 200);
    assert_eq!(fail_anchor.body["semantic_status"], "unavailable");
    assert!(!fail_anchor.body["entities"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn sc003_and_sc004_agent_private_hybrid_context_coverage_isolation_and_disputes() {
    let f = Fixture::new().await;
    let corpus = load_graph_corpus();
    seed_corpus_for_project(
        &f.client.pool,
        &corpus,
        Some("client-a"),
        Some("project-a"),
        "source-a",
    )
    .await;

    // Add a foreign-project entity + record in same wiki (`project-other`) that MUST NEVER leak.
    let mut tx = f.client.pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO tech_entities
         (id, wiki_id, entity_type, canonical_key, name, description,
          client_id, project_id, company_id, epistemic_kind, state,
          author_id, created_at, updated_at)
         VALUES ('ent-other-proj','insight','service','svc/other-proj','Other Project Billing','Foreign project','client-a','project-other',NULL,'verified_fact','active','one','2026-12-09T00:00:00Z','2026-12-09T00:00:00Z')",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO tech_entity_sources(entity_id, source_id) VALUES ('ent-other-proj', 'source-other')")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO records(id, wiki_id, title, kind, client_id, project_id, head_revision_id, generation, state)
         VALUES ('rec-other-proj', 'insight', 'Electronic invoice tax calculation SRI project-other', 'decision', 'client-a', 'project-other', 'rev-other-proj', 1, 'active')",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
         VALUES ('rev-other-proj', 'rec-other-proj', NULL, 'Electronic billing IVA SRI for project-other.', 'one', '2026-12-09T00:00:00Z', 'verified_fact')",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO source_references(revision_id, source_id) VALUES ('rev-other-proj', 'source-other')")
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let profile = SemanticProfile::default_candidate();
    ensure_profile(&f.client.pool, &profile).await.unwrap();
    sqlx::query("UPDATE insight_grants SET can_read = true WHERE agent_id = 'insight'")
        .execute(&f.client.pool)
        .await
        .unwrap();
    let worker = Arc::new(LocalInferenceWorker::from_repo_root());
    index_all_pending(&f.client.pool, worker.as_ref(), DEFAULT_PROFILE_ID, 200)
        .await
        .unwrap();

    let eval_runtime = SemanticRuntime {
        embedder: worker.clone(),
        expected_profile_id: DEFAULT_PROFILE_ID.into(),
        expected_model_digest: DEFAULT_MODEL_DIGEST.into(),
        deployed_artifact_digest: DEFAULT_MODEL_DIGEST.into(),
        isolated_eval_mode: true,
    };
    let private_router = private_router_with_semantic(f.client.pool.clone(), eval_runtime);

    // Warm up persistent worker once (matching semantic_agent_contract.rs).
    let _ = send_private(
        &private_router,
        Some("insight"),
        "POST",
        "/hybrid-context",
        Some(json!({
            "client_id": "client-a",
            "project_id": "project-a",
            "query": "warmup",
            "max_hops": 1,
            "limit": 3
        })),
    )
    .await;

    // Evaluate all 10 hybrid queries on the private agent channel across 2 timed passes (20 samples)
    // so p95 is a genuine 95th percentile rather than p100 max.
    let mut passed = 0usize;
    let mut latencies_ms = Vec::with_capacity(corpus.hybrid_queries.len() * 2);
    for pass in 0..2 {
        for hq in &corpus.hybrid_queries {
            let t0 = Instant::now();
            let (status, cache_hdr, body) = send_private(
                &private_router,
                Some("insight"),
                "POST",
                "/hybrid-context",
                Some(json!({
                    "client_id": "client-a",
                    "project_id": "project-a",
                    "query": hq.query,
                    "max_hops": 2,
                    "limit": 10
                })),
            )
            .await;
            latencies_ms.push(t0.elapsed().as_millis());
            assert_eq!(status, 200);
            assert_eq!(cache_hdr.as_deref(), Some("no-store"));
            assert_eq!(body["semantic_status"], "enabled");

            if pass == 0 {
                let rec_ids: HashSet<&str> = body["records"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|r| r["record_id"].as_str().unwrap())
                    .collect();
                let ent_ids: HashSet<&str> = body["entities"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| e["entity_id"].as_str().unwrap())
                    .collect();
                assert!(!rec_ids.contains("rec-other-proj"));
                assert!(!rec_ids.contains("rec-est-dist"));
                assert!(!ent_ids.contains("ent-other-proj"));

                if rec_ids.contains(hq.expected_record_id.as_str())
                    && ent_ids.contains(hq.expected_neighbor_entity_id.as_str())
                    && ent_ids.contains(hq.expected_2hop_entity_id.as_str())
                {
                    passed += 1;
                }
            }
        }
    }

    latencies_ms.sort_unstable();
    let p95 = latencies_ms[((latencies_ms.len() as f64 * 0.95).ceil() as usize).saturating_sub(1)];
    eprintln!(
        "SC-003 Agent Hybrid Context: passed={}/{} ({:.1}%), p95={}ms, max={}ms",
        passed,
        corpus.hybrid_queries.len(),
        (passed as f64 / corpus.hybrid_queries.len() as f64) * 100.0,
        p95,
        latencies_ms.last().copied().unwrap_or(0)
    );
    assert!(
        passed >= 9,
        "SC-003 Agent requires >= 90% cross-component hybrid coverage, got {passed}/10"
    );
    assert!(p95 < 250, "SC-003 Agent requires p95 < 250ms, got {p95}ms");

    // Open dispute on edge-07 (billing -> team-fiscal): agent channel MUST exclude disputed edge
    // from active edges AND surface the dispute separately in `disputes`!
    sqlx::query(
        "INSERT INTO tech_dependency_disputes
         (id, wiki_id, edge_id, proposed_target_entity_id, note,
          original_source_ids, contradicting_source_ids, author_id, created_at, state)
         VALUES ('disp-agent-1', 'insight', 'edge-07', 'ent-team-platform',
                 'Ownership dispute between Fiscal Core and Platform',
                 '[\"source-a\"]', '[\"source-a\"]', 'one', '2026-12-09T00:00:00Z', 'open')",
    )
    .execute(&f.client.pool)
    .await
    .unwrap();

    let (status_disp, _, body_disp) = send_private(
        &private_router,
        Some("insight"),
        "POST",
        "/hybrid-context",
        Some(json!({
            "client_id": "client-a",
            "project_id": "project-a",
            "anchor_entity_ids": ["ent-svc-billing"],
            "max_hops": 1,
            "limit": 10
        })),
    )
    .await;
    assert_eq!(status_disp, 200);
    assert!(
        !body_disp["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["edge_id"] == "edge-07"),
        "disputed edge must not appear as active fact on agent channel"
    );
    assert!(
        body_disp["disputes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["dispute_id"] == "disp-agent-1"),
        "open dispute must be surfaced separately in disputes"
    );
}
