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
async fn company_records_enforce_compartment_isolation_idempotency_conflicts_and_hardened_reads() {
    let mut one = TestClient::knowledge().await;
    let mut two = one.fork("two").await;

    services::designate_company_permission_manager(&one.pool, "admin", "mgr-comp-01")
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

    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    // `one`: read + write on Empresa A only.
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
    // `two`: read + write on Empresa A (for conflict test) AND Empresa B.
    for company_id in ["empresa-a", "empresa-b"] {
        for action in [CompanyAction::Read, CompanyAction::Write] {
            services::grant_company_permission(
                &one.pool,
                &mgr,
                CompanyPermissionInput {
                    subject_kind: SubjectKind::User,
                    subject_id: "two".into(),
                    wiki_id: "insight".into(),
                    company_id: company_id.into(),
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
    }

    let src_a = one.source("Fuente privada de Empresa A").await;
    let src_a_id = src_a["id"].as_str().unwrap().to_owned();
    let src_b = two.source("Fuente privada de Empresa B").await;
    let src_b_id = src_b["id"].as_str().unwrap().to_owned();

    // 1. Create record in Empresa A with idempotency check.
    let sub_id = uuid::Uuid::new_v4().to_string();
    let payload_a = json!({
        "submission_id": sub_id,
        "kind": "decision",
        "title": "Regla privada Empresa A",
        "body_markdown": "Logica exclusiva de Empresa A.",
        "project_id": null,
        "client_id": null,
        "epistemic_kind": "decision",
        "source_ids": [src_a_id]
    });
    let created_a = one
        .post("/api/wikis/insight/companies/empresa-a/records", payload_a.clone())
        .await;
    assert_eq!(created_a.status, 201);
    assert_eq!(created_a.body["company_id"], "empresa-a");
    let rec_a_id = created_a.body["id"].as_str().unwrap().to_owned();
    let rev_a_id = created_a.body["head_revision_id"].as_str().unwrap().to_owned();

    // Exact replay is idempotent.
    let replay_a = one
        .post("/api/wikis/insight/companies/empresa-a/records", payload_a)
        .await;
    assert_eq!(replay_a.status, 201);
    assert_eq!(replay_a.body["id"], rec_a_id);

    // 2. Create record in Empresa B by `two`.
    let created_b = two
        .post(
            "/api/wikis/insight/companies/empresa-b/records",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "kind": "note",
                "title": "Regla privada Empresa B",
                "body_markdown": "CONFIDENCIAL_EMPRESA_B_NO_FILTRAR",
                "project_id": null,
                "client_id": null,
                "epistemic_kind": "verified_fact",
                "source_ids": [src_b_id]
            }),
        )
        .await;
    assert_eq!(created_b.status, 201);
    let rec_b_id = created_b.body["id"].as_str().unwrap().to_owned();

    // 3. `one` CANNOT list or write in Empresa B -> 403 forbidden without leaks.
    let denied_list_b = one
        .get("/api/wikis/insight/companies/empresa-b/records")
        .await;
    assert_eq!(denied_list_b.status, 403);
    assert!(!denied_list_b.body.to_string().contains("Empresa B"));

    let denied_write_b = one
        .post(
            "/api/wikis/insight/companies/empresa-b/records",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "kind": "note",
                "title": "Intento no autorizado",
                "body_markdown": "Debe fallar",
                "project_id": null,
                "client_id": null,
                "epistemic_kind": "assumption",
                "source_ids": []
            }),
        )
        .await;
    assert_eq!(denied_write_b.status, 403);

    // 4. Hardened existing routes: `one` has wiki assignment on `insight`, yet MUST NOT see
    //    Empresa B's record in GET /api/wikis/insight/records or GET /api/wikis/insight/records/{id}.
    let general_list = one.get("/api/wikis/insight/records").await;
    assert_eq!(general_list.status, 200);
    let general_items = general_list.body["items"].as_array().unwrap();
    assert!(general_items.iter().any(|r| r["id"] == rec_a_id));
    assert!(!general_items.iter().any(|r| r["id"] == rec_b_id));

    let direct_b = one
        .get(&format!("/api/wikis/insight/records/{rec_b_id}"))
        .await;
    assert_eq!(direct_b.status, 403);
    assert!(
        !direct_b
            .body
            .to_string()
            .contains("CONFIDENCIAL_EMPRESA_B_NO_FILTRAR")
    );

    // 5. Concurrent edits on Empresa A's record preserve `conflicted` state in company listing.
    let p1 = one
        .post(
            &format!("/api/wikis/insight/records/{rec_a_id}/proposals"),
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "base_revision_id": rev_a_id,
                "body_markdown": "Propuesta 1 de Empresa A",
                "epistemic_kind": "decision",
                "source_ids": []
            }),
        )
        .await;
    assert_eq!(p1.status, 201);
    let p2 = two
        .post(
            &format!("/api/wikis/insight/records/{rec_a_id}/proposals"),
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "base_revision_id": rev_a_id,
                "body_markdown": "Propuesta 2 concurrente de Empresa A",
                "epistemic_kind": "decision",
                "source_ids": []
            }),
        )
        .await;
    assert_eq!(p2.status, 202);

    let list_a = one
        .get("/api/wikis/insight/companies/empresa-a/records")
        .await;
    assert_eq!(list_a.status, 200);
    let items_a = list_a.body["items"].as_array().unwrap();
    assert_eq!(items_a.len(), 1);
    assert_eq!(items_a[0]["id"], rec_a_id);
    assert_eq!(items_a[0]["state"], "conflicted");

    // 6. Unassigned wiki returns 404.
    let unassigned = one
        .get("/api/wikis/estimator/companies/empresa-a/records")
        .await;
    assert_eq!(unassigned.status, 404);
}
