mod common;

use common::TestClient;
use serde_json::json;
use sipibrain::{
    models::{CompanyAction, CompanyCompartmentInput, CompanyPermissionInput, Role, SubjectKind, User},
    services,
};

fn admin_user() -> User {
    User {
        id: "admin".into(),
        username: "admin".into(),
        role: Role::Admin,
    }
}

#[tokio::test]
async fn memory_map_enforces_strict_authorization_n_agents_ports_and_zero_secret_leaks() {
    let mut one = TestClient::knowledge().await;
    let mut admin = one.fork("admin").await;
    let mut two = one.fork("two").await;

    // Register 4 agents total: `insight` (already exists -> set port 8101),
    // `estimator` (already exists -> leave port NULL), plus two new agents C (8103) and D (8104).
    sqlx::query("UPDATE agents SET port = 8101 WHERE id = 'insight'")
        .execute(&one.pool)
        .await
        .unwrap();
    for (agent_id, agent_name, port, wiki_id, wiki_name) in [
        ("agent-c", "SIPI Auditor", Some(8103_i32), "auditor", "SIPI Auditor"),
        ("agent-d", "SIPI Hidden", Some(8104_i32), "hidden", "SIPI Hidden"),
    ] {
        sqlx::query("INSERT INTO agents(id, name, active, port) VALUES($1, $2, true, $3)")
            .bind(agent_id)
            .bind(agent_name)
            .bind(port)
            .execute(&one.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO wikis(id, agent_id, name) VALUES($1, $2, $3)")
            .bind(wiki_id)
            .bind(agent_id)
            .bind(wiki_name)
            .execute(&one.pool)
            .await
            .unwrap();
    }

    // Assign `one` to 3 agents: insight (already assigned), estimator, auditor. Leave `hidden` unassigned.
    for wiki_id in ["estimator", "auditor"] {
        sqlx::query(
            "INSERT INTO wiki_assignments(user_id, wiki_id, assigned_by, assigned_at)
             VALUES('one', $1, 'admin', '2026-12-08T00:00:00Z')",
        )
        .bind(wiki_id)
        .execute(&one.pool)
        .await
        .unwrap();
    }

    // Designate admin as company manager and create Empresa A + Empresa B in `insight`.
    services::designate_company_permission_manager(&one.pool, "admin", "mgr-map-01")
        .await
        .unwrap();
    let mgr = admin_user();
    for (company_id, display_name) in [("empresa-a", "Empresa A"), ("empresa-b", "Empresa B")] {
        services::create_company_compartment(
            &one.pool,
            &mgr,
            CompanyCompartmentInput {
                wiki_id: "insight".into(),
                company_id: company_id.into(),
                display_name: display_name.into(),
            },
        )
        .await
        .unwrap();
    }
    // Grant `one` read + write on Empresa A only (NO permission on Empresa B).
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    for action in [CompanyAction::Read, CompanyAction::Write] {
        services::grant_company_permission(
            &one.pool,
            &mgr,
            CompanyPermissionInput {
                subject_kind: SubjectKind::User,
                subject_id: "one".into(),
                wiki_id: "insight".into(),
                company_id: "empresa-a".into(),
                project_id: None,
                action,
                purpose: None,
                expires_at: None,
            },
            now,
        )
        .await
        .unwrap();
    }

    // Designate ONLY `two` as global publication approver and submit a pending candidate.
    services::designate_global_publication_approver(&one.pool, "two", "global-appr-map-01")
        .await
        .unwrap();
    let pending = one
        .post(
            "/api/global-patterns/candidates",
            json!({
                "title": "Pending secret-free candidate",
                "generalized_body": "Must not leak count or body to non-approvers",
                "epistemic_kind": "verified_fact",
                "contains_private_or_company_info": false,
                "sanitization_note": "Clean"
            }),
        )
        .await;
    assert_eq!(pending.status, 201);

    // Seed a secret reservation decoy to confirm zero leaks in /api/memory-map.
    sqlx::query(
        "INSERT INTO secret_reservations(creator_id, name, target, state)
         VALUES('one', 'BETA_DEMO_KEY', 'vault-target-decoy-999', 'created')",
    )
    .execute(&one.pool)
    .await
    .unwrap();

    // 1. Programmer `one` sees exactly the 3 assigned agents, never `hidden`, and only `empresa-a`.
    let reply = one.get("/api/memory-map").await;
    assert_eq!(reply.status, 200);
    let body_text = reply.body.to_string();
    assert!(!body_text.contains("SIPI Hidden"));
    assert!(!body_text.contains("agent-d"));
    assert!(!body_text.contains("empresa-b"));
    assert!(!body_text.contains("Empresa B"));
    assert!(!body_text.contains("BETA_DEMO_KEY"));
    assert!(!body_text.contains("vault-target-decoy-999"));

    let agents = reply.body["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 3);
    let insight = agents
        .iter()
        .find(|a| a["wiki_id"] == "insight")
        .expect("insight column must exist");
    assert_eq!(insight["port"], json!(8101));
    let companies = insight["companies"].as_array().unwrap();
    assert_eq!(companies.len(), 1);
    assert_eq!(companies[0]["company_id"], "empresa-a");
    assert_eq!(companies[0]["can_write"], true);

    let estimator = agents
        .iter()
        .find(|a| a["wiki_id"] == "estimator")
        .expect("estimator column must exist");
    assert!(estimator["port"].is_null());

    // 3 seeded layer governance rules in deterministic order.
    let rules = reply.body["layer_rules"].as_array().unwrap();
    assert_eq!(rules.len(), 3);
    assert_eq!(rules[0]["layer_key"], "llmwiki_company");
    assert_eq!(rules[1]["layer_key"], "depthwiki_private");
    assert_eq!(rules[2]["layer_key"], "depthwiki_global");

    // Non-approver gets can_review_candidates=false and zero pending count fields.
    assert_eq!(reply.body["global_summary"]["approved_count"], 0);
    assert_eq!(reply.body["global_summary"]["can_review_candidates"], false);
    assert!(reply.body["global_summary"].get("pending_count").is_none());
    assert_eq!(
        reply.body["nexus_boundary"]["mediation_mode"],
        "manual_pilot_approval"
    );
    assert_eq!(
        reply.body["nexus_boundary"]["live_integration_enabled"],
        false
    );

    // 2. Admin WITHOUT wiki assignments sees zero agents (strict authorized visibility for all roles).
    let admin_map = admin.get("/api/memory-map").await;
    assert_eq!(admin_map.status, 200);
    assert_eq!(admin_map.body["agents"].as_array().unwrap().len(), 0);
    assert_eq!(
        admin_map.body["global_summary"]["can_review_candidates"],
        false
    );

    // 3. Designated global approver `two` gets can_review_candidates=true.
    let two_map = two.get("/api/memory-map").await;
    assert_eq!(two_map.status, 200);
    assert_eq!(two_map.body["global_summary"]["can_review_candidates"], true);
}
