mod common;
#[allow(dead_code)]
#[path = "common/insight_memory.rs"]
mod insight_fixture;

use axum::{body::Body, http::Request};
use common::TestClient;
use http_body_util::BodyExt;
use insight_fixture::Fixture;
use serde_json::{Value, json};
use sipibrain::{
    insight_memory::{VerifiedInsightAgent, private_router_with_semantic},
    semantic_search::SemanticRuntime,
};
use tower::ServiceExt;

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
async fn web_graph_crud_idempotency_transitions_disputes_and_isolation() {
    let mut client = TestClient::new().await;
    client.seed_accounts().await;
    client.session().await;
    client.login("one").await;

    // Seed original sources + a record in insight wiki and a foreign source in estimator wiki.
    let src1 = client.source("Billing service architecture spec").await;
    let src2 = client.source("SAP FI BAPI integration contract").await;
    let src3 = client.source("Contradicting audit report on SAP endpoint").await;
    let src4 = client.source("Approved architecture replacement decision").await;
    let src1_id = src1["id"].as_str().unwrap().to_owned();
    let src2_id = src2["id"].as_str().unwrap().to_owned();
    let src3_id = src3["id"].as_str().unwrap().to_owned();
    let src4_id = src4["id"].as_str().unwrap().to_owned();

    let rec = client
        .record("Billing IVA calculation rules", vec![src1_id.clone()])
        .await;
    let rec_id = rec["id"].as_str().unwrap().to_owned();

    // Foreign source in estimator wiki (must be rejected in insight wiki).
    sqlx::query(
        "INSERT INTO original_sources(id,wiki_id,body,content_hash,origin_kind,origin_ref,contributor_id,received_at)
         VALUES ('src-est-foreign','estimator','Foreign body','hash-est-f','fixture','ref','two','2026-12-01T00:00:00Z')",
    )
    .execute(&client.pool)
    .await
    .unwrap();

    // 1. Create entities across all 5 canonical types with idempotency check.
    let sub_ent = uuid::Uuid::new_v4().to_string();
    let create_svc_payload = json!({
        "submission_id": sub_ent,
        "entity_type": "service",
        "canonical_key": "svc/billing-api",
        "name": "Electronic Billing API",
        "description": "Issues IVA electronic invoices",
        "client_id": null,
        "project_id": null,
        "company_id": null,
        "epistemic_kind": "verified_fact",
        "source_ids": [src1_id]
    });
    let created = client
        .post("/api/wikis/insight/graph/entities", create_svc_payload.clone())
        .await;
    assert_eq!(created.status, 201);
    let svc_id = created.body["entity"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created.body["entity"]["entity_type"], "service");
    assert_eq!(created.body["entity"]["state"], "active");

    // Identical replay -> idempotent 201 returning same entity ID.
    let replay = client
        .post("/api/wikis/insight/graph/entities", create_svc_payload)
        .await;
    assert_eq!(replay.status, 201);
    assert_eq!(replay.body["entity"]["id"], svc_id);

    // Same submission_id with mutated payload -> 409 idempotency_conflict.
    let conflict = client
        .post(
            "/api/wikis/insight/graph/entities",
            json!({
                "submission_id": sub_ent,
                "entity_type": "service",
                "canonical_key": "svc/billing-api",
                "name": "Mutated Billing API",
                "description": "",
                "client_id": null,
                "project_id": null,
                "company_id": null,
                "epistemic_kind": "verified_fact",
                "source_ids": [src1_id]
            }),
        )
        .await;
    assert_eq!(conflict.status, 409);
    assert_eq!(conflict.body["code"], "idempotency_conflict");

    // Cross-wiki source reference MUST be rejected (400).
    let cross_src = client
        .post(
            "/api/wikis/insight/graph/entities",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "entity_type": "service",
                "canonical_key": "svc/bad-src",
                "name": "Bad Source Service",
                "description": "",
                "client_id": null,
                "project_id": null,
                "company_id": null,
                "epistemic_kind": "verified_fact",
                "source_ids": ["src-est-foreign"]
            }),
        )
        .await;
    assert_eq!(cross_src.status, 400);

    // Unknown field (`author_id`) MUST be rejected by deny_unknown_fields (400).
    let bad_field = client
        .post(
            "/api/wikis/insight/graph/entities",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "entity_type": "service",
                "canonical_key": "svc/spoof",
                "name": "Spoof",
                "description": "",
                "client_id": null,
                "project_id": null,
                "company_id": null,
                "epistemic_kind": "verified_fact",
                "source_ids": [src1_id],
                "author_id": "admin"
            }),
        )
        .await;
    assert_eq!(bad_field.status, 400);

    // Create remaining 4 entity types: sap_integration, repository, team, client.
    let mut created_ids = std::collections::HashMap::new();
    for (etype, key, name) in [
        ("sap_integration", "sap/fi-bapi-v1", "SAP FI BAPI v1"),
        ("sap_integration", "sap/fi-odata-v2", "SAP FI OData v2"),
        ("repository", "repo/sipe-billing", "sipe-billing-service"),
        ("team", "team/fiscal-core", "Equipo Fiscal Core"),
        ("client", "client/alfa", "Cliente Alfa"),
    ] {
        let r = client
            .post(
                "/api/wikis/insight/graph/entities",
                json!({
                    "submission_id": uuid::Uuid::new_v4().to_string(),
                    "entity_type": etype,
                    "canonical_key": key,
                    "name": name,
                    "description": "Synthetic entity",
                    "client_id": null,
                    "project_id": null,
                    "company_id": null,
                    "epistemic_kind": "verified_fact",
                    "source_ids": [src2_id]
                }),
            )
            .await;
        assert_eq!(r.status, 201, "entity {key} must be created");
        created_ids.insert(key.to_owned(), r.body["entity"]["id"].as_str().unwrap().to_owned());
    }
    let sap_v1_id = created_ids["sap/fi-bapi-v1"].clone();
    let sap_v2_id = created_ids["sap/fi-odata-v2"].clone();
    let repo_id = created_ids["repo/sipe-billing"].clone();

    // List entities filtered by entity_type.
    let sap_list = client
        .get("/api/wikis/insight/graph/entities?entity_type=sap_integration")
        .await;
    assert_eq!(sap_list.status, 200);
    assert_eq!(sap_list.body["items"].as_array().unwrap().len(), 2);

    // 2. Create directed edge + link knowledge record.
    let edge_res = client
        .post(
            "/api/wikis/insight/graph/edges",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "source_entity_id": svc_id,
                "target_entity_id": sap_v1_id,
                "relation_type": "integrates_with",
                "rationale": "Billing posts accounting entries to SAP FI v1",
                "epistemic_kind": "decision",
                "source_ids": [src2_id]
            }),
        )
        .await;
    assert_eq!(edge_res.status, 201);
    let edge_id = edge_res.body["id"].as_str().unwrap().to_owned();

    // Self-loop MUST be rejected (400).
    let self_loop = client
        .post(
            "/api/wikis/insight/graph/edges",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "source_entity_id": svc_id,
                "target_entity_id": svc_id,
                "relation_type": "depends_on",
                "rationale": "Invalid self loop",
                "epistemic_kind": "verified_fact",
                "source_ids": [src1_id]
            }),
        )
        .await;
    assert_eq!(self_loop.status, 400);

    // Link knowledge record to entity.
    let link_res = client
        .post(
            "/api/wikis/insight/graph/links",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "entity_id": svc_id,
                "record_id": rec_id,
                "link_kind": "documents"
            }),
        )
        .await;
    assert_eq!(link_res.status, 201);
    assert_eq!(link_res.body["record_id"], rec_id);

    // 3. Dispute edge WITHOUT explicit_substitution -> keeps edge active & records open dispute with both source lists.
    let dispute_res = client
        .post(
            &format!("/api/wikis/insight/graph/edges/{edge_id}/transitions"),
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "explicit_substitution": false,
                "new_target_entity_id": sap_v2_id,
                "rationale": "Audit indicates SAP FI migrated to OData v2",
                "epistemic_kind": "decision",
                "source_ids": [src3_id]
            }),
        )
        .await;
    assert_eq!(dispute_res.status, 201);
    assert_eq!(dispute_res.body["status"], "dispute_recorded");
    assert_eq!(dispute_res.body["dispute"]["state"], "open");
    assert_eq!(dispute_res.body["dispute"]["original_source_ids"], json!([src2_id]));
    assert_eq!(
        dispute_res.body["dispute"]["contradicting_source_ids"],
        json!([src3_id])
    );

    // Detail view shows both active edge and open dispute.
    let detail_disputed = client
        .get(&format!("/api/wikis/insight/graph/entities/{svc_id}"))
        .await;
    assert_eq!(detail_disputed.status, 200);
    assert_eq!(detail_disputed.body["outgoing_edges"].as_array().unwrap().len(), 1);
    assert_eq!(detail_disputed.body["disputes"].as_array().unwrap().len(), 1);
    assert_eq!(detail_disputed.body["linked_records"].as_array().unwrap().len(), 1);

    // 4. Explicit substitution -> marks old edge superseded, creates active replacement, resolves open dispute.
    let replace_res = client
        .post(
            &format!("/api/wikis/insight/graph/edges/{edge_id}/transitions"),
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "explicit_substitution": true,
                "new_target_entity_id": sap_v2_id,
                "rationale": "Confirmed cutover to SAP FI OData v2",
                "epistemic_kind": "verified_fact",
                "source_ids": [src4_id]
            }),
        )
        .await;
    assert_eq!(replace_res.status, 201);
    assert_eq!(replace_res.body["status"], "edge_superseded");
    let new_edge_id = replace_res.body["new_edge"]["id"].as_str().unwrap().to_owned();
    assert_eq!(replace_res.body["new_edge"]["target_entity_id"], sap_v2_id);
    assert_eq!(replace_res.body["new_edge"]["state"], "active");

    let old_state: (String, Option<String>) = sqlx::query_as(
        "SELECT state, superseded_by_edge_id FROM tech_dependency_edges WHERE id = $1",
    )
    .bind(&edge_id)
    .fetch_one(&client.pool)
    .await
    .unwrap();
    assert_eq!(old_state.0, "superseded");
    assert_eq!(old_state.1.as_deref(), Some(new_edge_id.as_str()));

    let open_disputes_after: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM tech_dependency_disputes WHERE edge_id = $1 AND state = 'open'",
    )
    .bind(&edge_id)
    .fetch_one(&client.pool)
    .await
    .unwrap();
    assert_eq!(open_disputes_after, 0);

    // 5. Retire an entity -> excluded from default listing, included when include_retired=true.
    let retire_res = client
        .post(
            &format!("/api/wikis/insight/graph/entities/{repo_id}/retire"),
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "reason": "Repository archived after monorepo migration"
            }),
        )
        .await;
    assert_eq!(retire_res.status, 200);
    assert_eq!(retire_res.body["entity"]["state"], "retired");
    let active_list = client.get("/api/wikis/insight/graph/entities").await;
    assert!(
        !active_list.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["id"] == repo_id)
    );
    let with_retired = client
        .get("/api/wikis/insight/graph/entities?include_retired=true")
        .await;
    assert!(
        with_retired.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["id"] == repo_id && e["state"] == "retired")
    );

    // 6. Unassigned programmer (`two`) AND unassigned admin (`admin`) get indistinguishable 404.
    for username in ["two", "admin"] {
        let mut other = client.fork(username).await;
        let existing_wiki = other.get("/api/wikis/insight/graph/entities").await;
        let missing_wiki = other.get("/api/wikis/nonexistent-wiki/graph/entities").await;
        assert_eq!(existing_wiki.status, 404);
        assert_eq!(missing_wiki.status, 404);
        assert_eq!(existing_wiki.body, missing_wiki.body);
    }

    // 7. Company compartment isolation & immediate revocation on entities.
    sqlx::raw_sql(
        "INSERT INTO company_permission_managers(user_id, designated_at, designation_ref, active)
             VALUES ('admin', '2026-12-01T00:00:00Z', 'ref-admin', true);
         INSERT INTO company_compartments(id, wiki_id, company_id, display_name, created_at)
             VALUES ('cc-g1', 'insight', 'comp-alfa', 'Compania Alfa', '2026-12-01T00:00:00Z');
         INSERT INTO company_permissions(id, subject_kind, subject_id, wiki_id, company_id, action, granted_by, granted_at)
             VALUES ('cp-w1', 'user', 'one', 'insight', 'comp-alfa', 'write', 'admin', 1796083200),
                    ('cp-r1', 'user', 'one', 'insight', 'comp-alfa', 'read', 'admin', 1796083200);",
    )
    .execute(&client.pool)
    .await
    .unwrap();

    let comp_ent = client
        .post(
            "/api/wikis/insight/graph/entities",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "entity_type": "service",
                "canonical_key": "svc/comp-secret",
                "name": "Company Secret ERP",
                "description": "Restricted to comp-alfa",
                "client_id": null,
                "project_id": null,
                "company_id": "comp-alfa",
                "epistemic_kind": "verified_fact",
                "source_ids": [src1_id]
            }),
        )
        .await;
    assert_eq!(comp_ent.status, 201);
    let comp_ent_id = comp_ent.body["entity"]["id"].as_str().unwrap().to_owned();

    // Revoke read permission -> immediate 404 on detail, absent from list, AND omitted from /events!
    let events_with_perm = client.get("/api/wikis/insight/events").await;
    assert_eq!(events_with_perm.status, 200);
    let ev_items = events_with_perm.body["items"].as_array().unwrap();
    assert!(
        ev_items
            .iter()
            .any(|ev| ev["action"] == "graph_entity_created" && ev["reference_id"] == comp_ent_id),
        "authorized user should see comp-alfa entity creation event"
    );
    for expected_action in [
        "graph_entity_created",
        "graph_entity_retired",
        "graph_edge_created",
        "graph_edge_disputed",
        "graph_edge_superseded",
        "graph_link_created",
    ] {
        assert!(
            ev_items.iter().any(|ev| ev["action"] == expected_action),
            "expected chronological wiki_event {expected_action}"
        );
    }

    // T022: PATCH entity metadata in-place (preserves id, canonical_key, and existing sources; idempotent).
    let patch_sub = uuid::Uuid::new_v4().to_string();
    let patch_payload = json!({
        "submission_id": patch_sub,
        "name": "Electronic Billing API v2",
        "description": "Updated IVA billing gateway description",
        "epistemic_kind": "decision",
        "add_source_ids": [src4_id]
    });
    let patched = client
        .patch(
            &format!("/api/wikis/insight/graph/entities/{svc_id}"),
            patch_payload.clone(),
        )
        .await;
    assert_eq!(patched.status, 200);
    assert_eq!(patched.body["entity"]["id"], svc_id);
    assert_eq!(patched.body["entity"]["canonical_key"], "svc/billing-api");
    assert_eq!(patched.body["entity"]["name"], "Electronic Billing API v2");
    assert_eq!(patched.body["entity"]["epistemic_kind"], "decision");
    let patched_sources: Vec<&str> = patched.body["entity"]["source_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    assert!(patched_sources.contains(&src1_id.as_str()), "original source must be preserved");
    assert!(patched_sources.contains(&src4_id.as_str()), "new source must be appended");

    // Idempotent replay of PATCH succeeds; mutated payload with same submission_id -> 409.
    let patch_replay = client
        .patch(
            &format!("/api/wikis/insight/graph/entities/{svc_id}"),
            patch_payload,
        )
        .await;
    assert_eq!(patch_replay.status, 200);
    let patch_conflict = client
        .patch(
            &format!("/api/wikis/insight/graph/entities/{svc_id}"),
            json!({"submission_id": patch_sub, "name": "Different Name"}),
        )
        .await;
    assert_eq!(patch_conflict.status, 409);
    assert_eq!(patch_conflict.body["code"], "idempotency_conflict");

    // Empty PATCH and PATCH on retired entity must fail cleanly.
    let empty_patch = client
        .patch(
            &format!("/api/wikis/insight/graph/entities/{svc_id}"),
            json!({"submission_id": uuid::Uuid::new_v4().to_string()}),
        )
        .await;
    assert_eq!(empty_patch.status, 400);
    let retired_patch = client
        .patch(
            &format!("/api/wikis/insight/graph/entities/{repo_id}"),
            json!({"submission_id": uuid::Uuid::new_v4().to_string(), "name": "Cannot update retired"}),
        )
        .await;
    assert_eq!(retired_patch.status, 409);

    let events_after_patch = client.get("/api/wikis/insight/events").await;
    assert!(
        events_after_patch.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|ev| ev["action"] == "graph_entity_updated" && ev["reference_id"] == svc_id)
    );

    // T023: Shared (company_id = null) <-> company (comp-alfa) edge SUCCEEDS,
    // while company-A (comp-alfa) <-> company-B (comp-beta) and cross-client edges FAIL CLOSED.
    let team_id = created_ids["team/fiscal-core"].clone();
    let shared_to_comp = client
        .post(
            "/api/wikis/insight/graph/edges",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "source_entity_id": comp_ent_id,
                "target_entity_id": team_id,
                "relation_type": "owned_by",
                "rationale": "Shared team owns comp-alfa ERP service",
                "epistemic_kind": "verified_fact",
                "source_ids": [src1_id]
            }),
        )
        .await;
    assert_eq!(shared_to_comp.status, 201);
    let shared_comp_edge_id = shared_to_comp.body["id"].as_str().unwrap().to_owned();

    // Seed second company compartment `comp-beta` with write/read grants for user `one` + two clients.
    sqlx::raw_sql(
        "INSERT INTO company_compartments(id, wiki_id, company_id, display_name, created_at)
             VALUES ('cc-g2', 'insight', 'comp-beta', 'Compania Beta', '2026-12-01T00:00:00Z');
         INSERT INTO company_permissions(id, subject_kind, subject_id, wiki_id, company_id, action, granted_by, granted_at)
             VALUES ('cp-w2', 'user', 'one', 'insight', 'comp-beta', 'write', 'admin', 1796083200),
                    ('cp-r2', 'user', 'one', 'insight', 'comp-beta', 'read', 'admin', 1796083200);
         INSERT INTO clients(id, display_name) VALUES ('cli-1', 'Client One'), ('cli-2', 'Client Two');",
    )
    .execute(&client.pool)
    .await
    .unwrap();

    let comp_beta = client
        .post(
            "/api/wikis/insight/graph/entities",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "entity_type": "service",
                "canonical_key": "svc/comp-beta",
                "name": "Beta ERP",
                "description": "Restricted to comp-beta",
                "client_id": null,
                "project_id": null,
                "company_id": "comp-beta",
                "epistemic_kind": "verified_fact",
                "source_ids": [src1_id]
            }),
        )
        .await;
    assert_eq!(comp_beta.status, 201);
    let comp_beta_id = comp_beta.body["entity"]["id"].as_str().unwrap().to_owned();

    // Cross-company edge MUST be rejected (400) even when user holds write on both compartments.
    let cross_company_edge = client
        .post(
            "/api/wikis/insight/graph/edges",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "source_entity_id": comp_ent_id,
                "target_entity_id": comp_beta_id,
                "relation_type": "depends_on",
                "rationale": "Forbidden cross-company edge",
                "epistemic_kind": "verified_fact",
                "source_ids": [src1_id]
            }),
        )
        .await;
    assert_eq!(cross_company_edge.status, 400);

    // Direct SQL insert across comp-alfa <-> comp-beta MUST also be blocked by DB trigger (23514).
    let raw_trigger_err = sqlx::query(
        "INSERT INTO tech_dependency_edges
         (id, wiki_id, source_entity_id, target_entity_id, relation_type, rationale,
          epistemic_kind, state, superseded_by_edge_id, author_id, created_at, updated_at)
         VALUES ('edge-bad-trigger','insight',$1,$2,'depends_on','Trigger check','verified_fact','active',NULL,'one','2026-12-09','2026-12-09')",
    )
    .bind(&comp_ent_id)
    .bind(&comp_beta_id)
    .execute(&client.pool)
    .await
    .unwrap_err();
    assert!(raw_trigger_err.to_string().contains("different company compartments"));

    // Cross-client edge MUST also be rejected (400).
    let cli1_ent = client
        .post(
            "/api/wikis/insight/graph/entities",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "entity_type": "service",
                "canonical_key": "svc/cli-1",
                "name": "Client 1 Service",
                "description": "",
                "client_id": "cli-1",
                "project_id": null,
                "company_id": null,
                "epistemic_kind": "verified_fact",
                "source_ids": [src1_id]
            }),
        )
        .await;
    assert_eq!(cli1_ent.status, 201);
    let cli2_ent = client
        .post(
            "/api/wikis/insight/graph/entities",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "entity_type": "service",
                "canonical_key": "svc/cli-2",
                "name": "Client 2 Service",
                "description": "",
                "client_id": "cli-2",
                "project_id": null,
                "company_id": null,
                "epistemic_kind": "verified_fact",
                "source_ids": [src1_id]
            }),
        )
        .await;
    assert_eq!(cli2_ent.status, 201);
    let cross_client_edge = client
        .post(
            "/api/wikis/insight/graph/edges",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "source_entity_id": cli1_ent.body["entity"]["id"],
                "target_entity_id": cli2_ent.body["entity"]["id"],
                "relation_type": "depends_on",
                "rationale": "Forbidden cross-client edge",
                "epistemic_kind": "verified_fact",
                "source_ids": [src1_id]
            }),
        )
        .await;
    assert_eq!(cross_client_edge.status, 400);

    // Revoke comp-alfa read permission -> immediate 404 on detail, absent from list,
    // AND comp-alfa entity + edge events disappear immediately from /events!
    sqlx::query("UPDATE company_permissions SET revoked_at = 1796169600 WHERE id = 'cp-r1'")
        .execute(&client.pool)
        .await
        .unwrap();
    let denied_detail = client
        .get(&format!("/api/wikis/insight/graph/entities/{comp_ent_id}"))
        .await;
    assert_eq!(denied_detail.status, 404);
    let list_after_revoke = client.get("/api/wikis/insight/graph/entities").await;
    assert!(
        !list_after_revoke.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["id"] == comp_ent_id)
    );
    let events_after_revoke = client.get("/api/wikis/insight/events").await;
    assert_eq!(events_after_revoke.status, 200);
    let ev_after = events_after_revoke.body["items"].as_array().unwrap();
    assert!(
        !ev_after
            .iter()
            .any(|ev| ev["reference_id"] == comp_ent_id || ev["reference_id"] == shared_comp_edge_id),
        "revoked company compartment graph events must not leak in /events"
    );
}

#[tokio::test]
async fn agent_private_graph_routes_are_isolated_from_public_http_and_enforce_scope() {
    let mut f = Fixture::new().await;
    f.client.session().await;
    f.client.login("one").await;

    // 1. Public HTTP router MUST NEVER expose /api/agent-memory/v1/graph/* or /hybrid-context (404).
    for (method, path, body) in [
        ("POST", "/api/agent-memory/v1/graph/entities", json!({})),
        ("POST", "/api/agent-memory/v1/graph/edges", json!({})),
        ("POST", "/api/agent-memory/v1/graph/links", json!({})),
        ("POST", "/api/agent-memory/v1/hybrid-context", json!({})),
    ] {
        let reply = if method == "POST" {
            f.client.post(path, body).await
        } else {
            f.client.get(path).await
        };
        assert_eq!(reply.status, 404, "{path} must return 404 on public HTTP");
    }
    let get_impact = f
        .client
        .get("/api/agent-memory/v1/graph/entities/ent-1/impact?client_id=client-a&project_id=project-a")
        .await;
    assert_eq!(get_impact.status, 404);

    // 2. Private mTLS -> stdio router enforces VerifiedInsightAgent (401), can_write vs can_read (403),
    //    epistemic_kind != assumption (400), and project-scoped sources.
    let private_router =
        private_router_with_semantic(f.client.pool.clone(), SemanticRuntime::default());

    let (unauth_status, _, _) = send_private(
        &private_router,
        None,
        "POST",
        "/graph/entities",
        Some(json!({
            "client_id": "client-a",
            "project_id": "project-a",
            "task_id": "synthetic-rfd-a",
            "submission_id": uuid::Uuid::new_v4().to_string(),
            "entity_type": "service",
            "canonical_key": "svc/unauth",
            "name": "Unauth",
            "epistemic_kind": "verified_fact",
            "source_ids": ["source-a"]
        })),
    )
    .await;
    assert_eq!(unauth_status, 401);

    // Reject assumption on agent write (400).
    let (assumption_status, _, _) = send_private(
        &private_router,
        Some("insight"),
        "POST",
        "/graph/entities",
        Some(json!({
            "client_id": "client-a",
            "project_id": "project-a",
            "task_id": "synthetic-rfd-a",
            "submission_id": uuid::Uuid::new_v4().to_string(),
            "entity_type": "service",
            "canonical_key": "svc/assumption",
            "name": "Assumption Svc",
            "epistemic_kind": "assumption",
            "source_ids": ["source-a"]
        })),
    )
    .await;
    assert_eq!(assumption_status, 400);

    // Reject source from another project (`source-other`) (400).
    let (foreign_src_status, _, _) = send_private(
        &private_router,
        Some("insight"),
        "POST",
        "/graph/entities",
        Some(json!({
            "client_id": "client-a",
            "project_id": "project-a",
            "task_id": "synthetic-rfd-a",
            "submission_id": uuid::Uuid::new_v4().to_string(),
            "entity_type": "service",
            "canonical_key": "svc/bad-proj",
            "name": "Bad Proj",
            "epistemic_kind": "verified_fact",
            "source_ids": ["source-other"]
        })),
    )
    .await;
    assert_eq!(foreign_src_status, 400);

    // Authorized agent creates two entities + edge + impact read.
    let (s1, cache1, e1) = send_private(
        &private_router,
        Some("insight"),
        "POST",
        "/graph/entities",
        Some(json!({
            "client_id": "client-a",
            "project_id": "project-a",
            "task_id": "synthetic-rfd-a",
            "submission_id": uuid::Uuid::new_v4().to_string(),
            "entity_type": "service",
            "canonical_key": "svc/agent-api",
            "name": "Agent API",
            "epistemic_kind": "verified_fact",
            "source_ids": ["source-a"]
        })),
    )
    .await;
    assert_eq!(s1, 201);
    assert_eq!(cache1.as_deref(), Some("no-store"));
    let e1_id = e1["entity"]["id"].as_str().unwrap().to_owned();

    let (s2, _, e2) = send_private(
        &private_router,
        Some("insight"),
        "POST",
        "/graph/entities",
        Some(json!({
            "client_id": "client-a",
            "project_id": "project-a",
            "task_id": "synthetic-rfd-a",
            "submission_id": uuid::Uuid::new_v4().to_string(),
            "entity_type": "sap_integration",
            "canonical_key": "sap/agent-bapi",
            "name": "Agent SAP BAPI",
            "epistemic_kind": "decision",
            "source_ids": ["source-a"]
        })),
    )
    .await;
    assert_eq!(s2, 201);
    let e2_id = e2["entity"]["id"].as_str().unwrap().to_owned();

    let (se, _, _) = send_private(
        &private_router,
        Some("insight"),
        "POST",
        "/graph/edges",
        Some(json!({
            "client_id": "client-a",
            "project_id": "project-a",
            "task_id": "synthetic-rfd-a",
            "submission_id": uuid::Uuid::new_v4().to_string(),
            "source_entity_id": e1_id,
            "target_entity_id": e2_id,
            "relation_type": "integrates_with",
            "rationale": "Agent API posts to SAP BAPI",
            "epistemic_kind": "verified_fact",
            "source_ids": ["source-a"]
        })),
    )
    .await;
    assert_eq!(se, 201);

    // Before can_read is granted, read impact returns 403 even though can_write = true.
    let (si_before, _, _) = send_private(
        &private_router,
        Some("insight"),
        "GET",
        &format!("/graph/entities/{e1_id}/impact?client_id=client-a&project_id=project-a&direction=downstream&max_hops=2"),
        None,
    )
    .await;
    assert_eq!(si_before, 403);

    // Grant can_read -> impact read succeeds with 200.
    sqlx::query("UPDATE insight_grants SET can_read = true WHERE agent_id = 'insight' AND client_id = 'client-a' AND project_id = 'project-a'")
        .execute(&f.client.pool)
        .await
        .unwrap();
    let (si, cache_i, impact) = send_private(
        &private_router,
        Some("insight"),
        "GET",
        &format!("/graph/entities/{e1_id}/impact?client_id=client-a&project_id=project-a&direction=downstream&max_hops=2"),
        None,
    )
    .await;
    assert_eq!(si, 200);
    assert_eq!(cache_i.as_deref(), Some("no-store"));
    assert_eq!(impact["entities"].as_array().unwrap().len(), 1);
    assert_eq!(impact["entities"][0]["entity_id"], e2_id);

    // Revoke can_read -> immediate 403 on impact read while can_write stays separate.
    sqlx::query("UPDATE insight_grants SET can_read = false WHERE agent_id = 'insight' AND client_id = 'client-a' AND project_id = 'project-a'")
        .execute(&f.client.pool)
        .await
        .unwrap();
    let (si_denied, _, _) = send_private(
        &private_router,
        Some("insight"),
        "GET",
        &format!("/graph/entities/{e1_id}/impact?client_id=client-a&project_id=project-a"),
        None,
    )
    .await;
    assert_eq!(si_denied, 403);

    // Foreign agent (`estimator`) gets 403 even for same client_id/project_id.
    let (est_denied, _, _) = send_private(
        &private_router,
        Some("estimator"),
        "GET",
        &format!("/graph/entities/{e1_id}/impact?client_id=client-a&project_id=project-a"),
        None,
    )
    .await;
    assert_eq!(est_denied, 403);
}
