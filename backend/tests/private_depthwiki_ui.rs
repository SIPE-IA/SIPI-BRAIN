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
async fn private_depthwiki_ui_stores_agent_logic_without_company_and_isolates_agents_and_scoped_entries() {
    let mut one = TestClient::knowledge().await;
    let mut two = one.fork("two").await;
    let mut admin = one.fork("admin").await;

    // Assign `two` to `estimator` as well so we can verify Agent A vs Agent B isolation.
    sqlx::query(
        "INSERT INTO wiki_assignments(user_id, wiki_id, assigned_by, assigned_at)
         VALUES('two', 'estimator', 'admin', '2026-12-08T00:00:00Z')",
    )
    .execute(&one.pool)
    .await
    .unwrap();

    // 1. Assigned user `one` records agent operational logic in `insight` WITHOUT company.
    let created = one
        .post(
            "/api/wikis/insight/private-experiences",
            json!({
                "title": "Flujo operativo de levantamiento",
                "body_markdown": "Validar actores y limites antes de redactar RFDs.",
                "epistemic_kind": "decision",
                "origin_ref": "manual-agente-insight"
            }),
        )
        .await;
    assert_eq!(created.status, 201);
    assert_eq!(created.body["owner_agent_id"], "insight");
    assert!(created.body["company_id"].is_null());
    assert_eq!(created.body["origin_kind"], "ui_contribution");
    assert_eq!(created.body["state"], "active");
    assert_eq!(created.body["review_status"], "unreviewed");

    // 2. Insert a legacy company-scoped private experience on `agent-insight` for `empresa-b`
    //    and confirm `one` (without Empresa B permission) NEVER sees it, while `two` (with read) does.
    services::designate_company_permission_manager(&one.pool, "admin", "mgr-priv-01")
        .await
        .unwrap();
    let mgr = admin_user();
    services::create_company_compartment(
        &one.pool,
        &mgr,
        CompanyCompartmentInput {
            wiki_id: "insight".into(),
            company_id: "empresa-b".into(),
            display_name: "Empresa B".into(),
        },
    )
    .await
    .unwrap();
    services::grant_company_permission(
        &one.pool,
        &mgr,
        CompanyPermissionInput {
            subject_kind: SubjectKind::User,
            subject_id: "two".into(),
            wiki_id: "insight".into(),
            company_id: "empresa-b".into(),
            project_id: None,
            action: CompanyAction::Read,
            purpose: None,
            expires_at: None,
        },
        time::OffsetDateTime::now_utc().unix_timestamp(),
    )
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO private_experiences
         (id, owner_agent_id, company_id, project_id, title, body_markdown, epistemic_kind,
          origin_kind, origin_ref, author_id, created_at, state, review_status)
         VALUES('pe-scoped-b', 'insight', 'empresa-b', NULL, 'Experiencia privada B',
                'DETALLE_RESTRINGIDO_B', 'verified_fact', 'agent_session', 'sess-b', 'two',
                '2026-12-08T00:05:00Z', 'active', 'unreviewed')",
    )
    .execute(&one.pool)
    .await
    .unwrap();

    let one_list = one.get("/api/wikis/insight/private-experiences").await;
    assert_eq!(one_list.status, 200);
    let one_items = one_list.body["items"].as_array().unwrap();
    assert_eq!(one_items.len(), 1);
    assert_eq!(one_items[0]["title"], "Flujo operativo de levantamiento");
    assert!(!one_list.body.to_string().contains("DETALLE_RESTRINGIDO_B"));

    let two_list = two.get("/api/wikis/insight/private-experiences").await;
    assert_eq!(two_list.status, 200);
    assert_eq!(two_list.body["items"].as_array().unwrap().len(), 2);

    // 3. Agent B (`estimator`) NEVER receives Agent A's (`insight`) private experiences.
    let estimator_list = two.get("/api/wikis/estimator/private-experiences").await;
    assert_eq!(estimator_list.status, 200);
    assert_eq!(estimator_list.body["items"].as_array().unwrap().len(), 0);

    // 4. Unassigned user (`one` on `estimator`) receives 404 without leaking existence.
    let unassigned_get = one.get("/api/wikis/estimator/private-experiences").await;
    assert_eq!(unassigned_get.status, 404);
    let unassigned_post = one
        .post(
            "/api/wikis/estimator/private-experiences",
            json!({
                "title": "No permitido",
                "body_markdown": "Debe fallar 404",
                "epistemic_kind": "assumption",
                "origin_ref": "test"
            }),
        )
        .await;
    assert_eq!(unassigned_post.status, 404);

    // 5. Undesignated admin still receives 403 on global candidate review queue.
    let admin_candidates = admin.get("/api/global-patterns/candidates").await;
    assert_eq!(admin_candidates.status, 403);
}
