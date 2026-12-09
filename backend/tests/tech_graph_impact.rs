mod common;

use common::TestClient;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
struct GraphCorpus {
    entities: Vec<CorpusEntity>,
    edges: Vec<CorpusEdge>,
    records: Vec<CorpusRecord>,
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

fn load_graph_corpus() -> GraphCorpus {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/graph-009/corpus.json");
    let raw = std::fs::read_to_string(path).expect("graph-009 corpus must exist");
    serde_json::from_str(&raw).expect("graph-009 corpus must parse")
}

#[tokio::test]
async fn impact_analysis_traverses_1_to_3_hops_handles_cycles_and_filters_superseded_retired_and_revoked() {
    let mut client = TestClient::new().await;
    client.seed_accounts().await;
    client.session().await;
    client.login("one").await;

    let corpus = load_graph_corpus();
    assert_eq!(corpus.entities.len(), 20);
    assert_eq!(corpus.edges.len(), 20);

    // Seed graph-009 corpus inside a single transaction (records/revisions deferred FK).
    let mut tx = client.pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO original_sources(id,wiki_id,body,content_hash,origin_kind,origin_ref,contributor_id,received_at)
         VALUES ('src-g009','insight','Graph 009 architecture baseline','hash-g009','fixture','graph-009','one','2026-12-09T00:00:00Z')",
    )
    .execute(&mut *tx)
    .await
    .unwrap();

    for e in &corpus.entities {
        sqlx::query(
            "INSERT INTO tech_entities
             (id, wiki_id, entity_type, canonical_key, name, description,
              client_id, project_id, company_id, epistemic_kind, state,
              author_id, created_at, updated_at)
             VALUES ($1,'insight',$2,$3,$4,$5,NULL,NULL,NULL,'verified_fact','active','one','2026-12-09T00:00:00Z','2026-12-09T00:00:00Z')",
        )
        .bind(&e.id)
        .bind(&e.entity_type)
        .bind(&e.canonical_key)
        .bind(&e.name)
        .bind(&e.description)
        .execute(&mut *tx)
        .await
        .unwrap();

        sqlx::query("INSERT INTO tech_entity_sources(entity_id, source_id) VALUES ($1, 'src-g009')")
            .bind(&e.id)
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

        sqlx::query("INSERT INTO tech_dependency_edge_sources(edge_id, source_id) VALUES ($1, 'src-g009')")
            .bind(&ed.id)
            .execute(&mut *tx)
            .await
            .unwrap();
    }

    for rec in &corpus.records {
        let rev_id = format!("rev-{}", rec.id);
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
             VALUES ($1, $2, NULL, $3, 'one', '2026-12-09T00:00:00Z', 'verified_fact')",
        )
        .bind(&rev_id)
        .bind(&rec.id)
        .bind(&rec.body_markdown)
        .execute(&mut *tx)
        .await
        .unwrap();

        sqlx::query("INSERT INTO source_references(revision_id, source_id) VALUES ($1, 'src-g009')")
            .bind(&rev_id)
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
    tx.commit().await.unwrap();

    // 1. Downstream 1 hop from ent-svc-portal: billing, sap-sd, auth, cli-alfa, repo-portal (5).
    let d1 = client
        .get("/api/wikis/insight/graph/entities/ent-svc-portal/impact?direction=downstream&max_hops=1&limit=50")
        .await;
    assert_eq!(d1.status, 200);
    let d1_ids: HashSet<String> = d1.body["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["entity_id"].as_str().unwrap().to_owned())
        .collect();
    let expected_d1: HashSet<String> = [
        "ent-svc-billing",
        "ent-sap-sd",
        "ent-svc-auth",
        "ent-cli-alfa",
        "ent-repo-portal",
    ]
    .into_iter()
    .map(ToOwned::to_owned)
    .collect();
    assert_eq!(d1_ids, expected_d1);

    // 2. Downstream 3 hops from ent-svc-portal: reaches ent-sap-fi (3 hops), ent-svc-audit (3 hops),
    //    ent-team-erp (3 hops via sap-sd->sap-mm->team-erp), with 0 duplicates!
    let d3 = client
        .get("/api/wikis/insight/graph/entities/ent-svc-portal/impact?direction=downstream&max_hops=3&limit=50")
        .await;
    assert_eq!(d3.status, 200);
    let d3_vec: Vec<String> = d3.body["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["entity_id"].as_str().unwrap().to_owned())
        .collect();
    let d3_set: HashSet<String> = d3_vec.iter().cloned().collect();
    assert_eq!(d3_vec.len(), d3_set.len(), "no duplicate entities allowed");
    for must_reach in [
        "ent-svc-billing",
        "ent-svc-ledger",
        "ent-sap-fi",
        "ent-svc-audit",
        "ent-sap-sd",
        "ent-sap-mm",
        "ent-team-erp",
        "ent-team-fiscal",
        "ent-team-platform",
    ] {
        assert!(
            d3_set.contains(must_reach),
            "expected {must_reach} within 3 downstream hops from portal"
        );
    }

    // 3. Explicit cycle test: ent-svc-billing -> ent-svc-ledger -> ent-svc-audit -> ent-svc-billing!
    //    Terminates deterministically, never duplicates entities, never returns root in neighbor list.
    let cycle = client
        .get("/api/wikis/insight/graph/entities/ent-svc-billing/impact?direction=downstream&max_hops=3&limit=50")
        .await;
    assert_eq!(cycle.status, 200);
    let cycle_ids: Vec<&str> = cycle.body["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["entity_id"].as_str().unwrap())
        .collect();
    assert!(!cycle_ids.contains(&"ent-svc-billing"));
    assert!(cycle_ids.contains(&"ent-svc-ledger"));
    assert!(cycle_ids.contains(&"ent-svc-audit"));
    assert!(cycle_ids.contains(&"ent-sap-fi"));
    assert_eq!(
        cycle_ids.len(),
        cycle_ids.iter().collect::<HashSet<_>>().len(),
        "cycle traversal must not duplicate entities"
    );

    // 4. Upstream 3 hops from ent-sap-fi: ledger (1), billing (2), audit (3), portal (3).
    let u3 = client
        .get("/api/wikis/insight/graph/entities/ent-sap-fi/impact?direction=upstream&max_hops=3&limit=50")
        .await;
    assert_eq!(u3.status, 200);
    let u3_set: HashSet<&str> = u3.body["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["entity_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        u3_set,
        HashSet::from(["ent-svc-ledger", "ent-svc-billing", "ent-svc-audit", "ent-svc-portal"])
    );

    // 5. Validation bounds: max_hops=4 or 0 or non-int MUST return 400.
    for bad in [
        "/api/wikis/insight/graph/entities/ent-sap-fi/impact?max_hops=0",
        "/api/wikis/insight/graph/entities/ent-sap-fi/impact?max_hops=4",
        "/api/wikis/insight/graph/entities/ent-sap-fi/impact?max_hops=abc",
        "/api/wikis/insight/graph/entities/ent-sap-fi/impact?direction=sideways",
        "/api/wikis/insight/graph/entities/ent-sap-fi/impact?limit=51",
    ] {
        let r = client.get(bad).await;
        assert_eq!(r.status, 400, "invalid query {bad} must be rejected");
    }

    // 6. Superseded edge and retired entity are immediately excluded from traversal.
    sqlx::query("UPDATE tech_dependency_edges SET state = 'superseded' WHERE id = 'edge-03'")
        .execute(&client.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE tech_entities SET state = 'retired' WHERE id = 'ent-sap-mm'")
        .execute(&client.pool)
        .await
        .unwrap();
    let after_mutation = client
        .get("/api/wikis/insight/graph/entities/ent-svc-portal/impact?direction=downstream&max_hops=3&limit=50")
        .await;
    assert_eq!(after_mutation.status, 200);
    let after_set: HashSet<&str> = after_mutation.body["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["entity_id"].as_str().unwrap())
        .collect();
    assert!(!after_set.contains("ent-sap-fi"), "superseded edge-03 must stop traversal to sap-fi");
    assert!(!after_set.contains("ent-sap-mm"), "retired entity must be excluded");
    assert!(!after_set.contains("ent-team-erp"), "nodes only reachable through retired/superseded paths must be excluded");

    // 7. Company compartment revocation immediately hides downstream entity from traversal.
    sqlx::raw_sql(
        "INSERT INTO company_compartments(id, wiki_id, company_id, display_name, created_at)
             VALUES ('cc-imp', 'insight', 'comp-restricted', 'Restricted', '2026-12-09T00:00:00Z');
         UPDATE tech_entities SET company_id = 'comp-restricted' WHERE id = 'ent-svc-notify';",
    )
    .execute(&client.pool)
    .await
    .unwrap();
    let without_perm = client
        .get("/api/wikis/insight/graph/entities/ent-svc-billing/impact?direction=downstream&max_hops=1")
        .await;
    assert_eq!(without_perm.status, 200);
    assert!(
        !without_perm.body["entities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["entity_id"] == "ent-svc-notify"),
        "restricted company entity must not leak in traversal"
    );
}
