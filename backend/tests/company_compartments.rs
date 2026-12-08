mod common;

use common::TestClient;
use sipibrain::{
    models::{
        CompanyAction, CompanyCompartmentInput, CompanyFragmentInput, CompanyPermissionInput,
        CompanyQuery, ErrorCode, Role, SubjectKind, User,
    },
    services,
};

const NOW: i64 = 1_796_200_000;

fn user(id: &str, role: Role) -> User {
    User {
        id: id.into(),
        username: id.into(),
        role,
    }
}

#[tokio::test]
async fn only_designated_manager_can_create_compartments_and_adding_d_never_widens_permissions() {
    let mut c = TestClient::knowledge().await;
    let admin = user("admin", Role::Admin);
    let one = user("one", Role::Programmer);
    let two = user("two", Role::Programmer);

    // Neither plain admin nor assigned programmer can manage compartments without explicit server designation.
    for actor in [&admin, &one] {
        let before = c.business_snapshot().await;
        let err = services::create_company_compartment(
            &c.pool,
            actor,
            CompanyCompartmentInput {
                wiki_id: "insight".into(),
                company_id: "company-a".into(),
                display_name: "Company A".into(),
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err.0, ErrorCode::Forbidden));
        assert_eq!(before, c.business_snapshot().await);
    }

    // Designate `two` exclusively via server-side manager designation (not admin role).
    services::designate_company_permission_manager(&c.pool, "two", "sipecom-mgr-01")
        .await
        .unwrap();

    for (cid, name) in [
        ("company-a", "Company A"),
        ("company-b", "Company B"),
        ("company-c", "Company C"),
    ] {
        let comp = services::create_company_compartment(
            &c.pool,
            &two,
            CompanyCompartmentInput {
                wiki_id: "insight".into(),
                company_id: cid.into(),
                display_name: name.into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(comp.wiki_id, "insight");
        assert_eq!(comp.company_id, cid);
    }

    // Grant `one` read+write ONLY on company-a.
    services::grant_company_permission(
        &c.pool,
        &two,
        CompanyPermissionInput {
            subject_kind: SubjectKind::User,
            subject_id: "one".into(),
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: None,
            action: CompanyAction::Write,
            purpose: None,
            expires_at: Some(NOW + 3600),
        },
        NOW,
    )
    .await
    .unwrap();
    services::grant_company_permission(
        &c.pool,
        &two,
        CompanyPermissionInput {
            subject_kind: SubjectKind::User,
            subject_id: "one".into(),
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: None,
            action: CompanyAction::Read,
            purpose: None,
            expires_at: Some(NOW + 3600),
        },
        NOW,
    )
    .await
    .unwrap();

    // Seed a source and record in insight wiki and register fragment in company-a.
    let src = c.source("Raw source for Company A").await;
    let rec = c
        .record(
            "Record body for A",
            vec![src["id"].as_str().unwrap().into()],
        )
        .await;
    let frag_a = services::register_company_fragment(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyFragmentInput {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: None,
            record_id: rec["id"].as_str().unwrap().into(),
            revision_id: rec["head_revision_id"].as_str().unwrap().into(),
            projected_text: "Approved fragment A1".into(),
        },
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(frag_a.classification, "enterprise_llmwiki");
    assert_eq!(frag_a.projection_hash.len(), 64);

    // Adding a fourth compartment D must NOT create or widen permissions for `one`.
    services::create_company_compartment(
        &c.pool,
        &two,
        CompanyCompartmentInput {
            wiki_id: "insight".into(),
            company_id: "company-d".into(),
            display_name: "Company D".into(),
        },
    )
    .await
    .unwrap();

    // `one` can read company-a, but is denied on B, C, and newly added D.
    let res_a = services::query_company_records(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyQuery {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: None,
            q: None,
        },
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(res_a.items.len(), 1);
    assert_eq!(res_a.items[0].id, frag_a.id);

    for forbidden_company in ["company-b", "company-c", "company-d"] {
        let err = services::query_company_records(
            &c.pool,
            SubjectKind::User,
            "one",
            CompanyQuery {
                wiki_id: "insight".into(),
                company_id: forbidden_company.into(),
                project_id: None,
                q: None,
            },
            NOW,
        )
        .await
        .unwrap_err();
        assert!(matches!(err.0, ErrorCode::NotFound | ErrorCode::Forbidden));
    }
}

#[tokio::test]
async fn actions_are_independent_expiry_and_revocation_apply_and_client_name_never_maps_company() {
    let mut c = TestClient::knowledge().await;
    let manager = user("two", Role::Programmer);
    services::designate_company_permission_manager(&c.pool, "two", "sipecom-mgr-02")
        .await
        .unwrap();

    services::create_company_compartment(
        &c.pool,
        &manager,
        CompanyCompartmentInput {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            display_name: "Client Alfa".into(),
        },
    )
    .await
    .unwrap();

    // Create pilot client with the SAME display name ("Client Alfa") and project:
    // client_id must NOT be inferred as company_id by display name similarity.
    sqlx::query("INSERT INTO clients(id, display_name) VALUES('client-alfa', 'Client Alfa')")
        .execute(&c.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO projects(id, name, client_id) VALUES('proj-a1', 'Alfa 1', 'client-alfa')",
    )
    .execute(&c.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO projects(id, name, client_id) VALUES('proj-a2', 'Alfa 2', 'client-alfa')",
    )
    .execute(&c.pool)
    .await
    .unwrap();

    // Grant ONLY `read` to `one` on company-a / proj-a1.
    let perm = services::grant_company_permission(
        &c.pool,
        &manager,
        CompanyPermissionInput {
            subject_kind: SubjectKind::User,
            subject_id: "one".into(),
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: Some("proj-a1".into()),
            action: CompanyAction::Read,
            purpose: None,
            expires_at: Some(NOW + 60),
        },
        NOW,
    )
    .await
    .unwrap();

    // `export` and `receive` without purpose must be rejected.
    let bad_export = services::grant_company_permission(
        &c.pool,
        &manager,
        CompanyPermissionInput {
            subject_kind: SubjectKind::Agent,
            subject_id: "insight".into(),
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: Some("proj-a1".into()),
            action: CompanyAction::Export,
            purpose: Some("   ".into()),
            expires_at: Some(NOW + 60),
        },
        NOW,
    )
    .await
    .unwrap_err();
    assert!(matches!(bad_export.0, ErrorCode::InvalidInput));

    // `read` does NOT grant `write`.
    let src = c.source("Source for A").await;
    let rec = c
        .record("Record body", vec![src["id"].as_str().unwrap().into()])
        .await;
    let write_denied = services::register_company_fragment(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyFragmentInput {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: Some("proj-a1".into()),
            record_id: rec["id"].as_str().unwrap().into(),
            revision_id: rec["head_revision_id"].as_str().unwrap().into(),
            projected_text: "Should fail without write".into(),
        },
        NOW,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        write_denied.0,
        ErrorCode::Forbidden | ErrorCode::NotFound
    ));

    // Plain `admin` (without CompanyPermission) is denied querying company-a.
    let admin_denied = services::query_company_records(
        &c.pool,
        SubjectKind::User,
        "admin",
        CompanyQuery {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: Some("proj-a1".into()),
            q: None,
        },
        NOW,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        admin_denied.0,
        ErrorCode::Forbidden | ErrorCode::NotFound
    ));

    // Querying by client_id name instead of explicit company_id is denied.
    let by_client_name = services::query_company_records(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyQuery {
            wiki_id: "insight".into(),
            company_id: "client-alfa".into(),
            project_id: Some("proj-a1".into()),
            q: None,
        },
        NOW,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        by_client_name.0,
        ErrorCode::Forbidden | ErrorCode::NotFound
    ));

    // Project scope isolation: proj-a1 permission does NOT grant proj-a2.
    let wrong_project = services::query_company_records(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyQuery {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: Some("proj-a2".into()),
            q: None,
        },
        NOW,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        wrong_project.0,
        ErrorCode::Forbidden | ErrorCode::NotFound
    ));

    // Valid read within expiry succeeds (empty list because no fragments registered yet).
    let ok = services::query_company_records(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyQuery {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: Some("proj-a1".into()),
            q: None,
        },
        NOW,
    )
    .await
    .unwrap();
    assert!(ok.items.is_empty());

    // At or after expires_at, read is denied immediately.
    let expired = services::query_company_records(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyQuery {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: Some("proj-a1".into()),
            q: None,
        },
        NOW + 60,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        expired.0,
        ErrorCode::Forbidden | ErrorCode::NotFound
    ));

    // Revocation cuts access immediately even before expires_at.
    services::revoke_company_permission(&c.pool, &manager, &perm.id, NOW + 10)
        .await
        .unwrap();
    let revoked = services::query_company_records(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyQuery {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: Some("proj-a1".into()),
            q: None,
        },
        NOW + 11,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        revoked.0,
        ErrorCode::Forbidden | ErrorCode::NotFound
    ));
}
