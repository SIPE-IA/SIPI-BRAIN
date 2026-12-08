mod common;
#[path = "common/vault.rs"]
mod vault;

use common::{ORIGIN, TestClient};
use serde_json::json;
use sipibrain::services;

#[tokio::test]
async fn sc010_global_depthwiki_exposes_only_approved_patterns_and_enforces_designated_approver() {
    let mut one = TestClient::knowledge().await;
    let mut two = one.fork("two").await;
    let mut admin = one.fork("admin").await;

    // Even if `admin` is also designated as a company permission manager, that MUST NOT grant global approver authority.
    services::designate_company_permission_manager(&one.pool, "admin", "mgr-not-global")
        .await
        .unwrap();

    // Designate ONLY `two` as global publication approver via server-side operator API/CLI.
    services::designate_global_publication_approver(&one.pool, "two", "sipecom-global-appr-01")
        .await
        .unwrap();

    // 1. CSRF / Origin protection applies on candidate creation.
    let no_csrf = one
        .request(
            "POST",
            "/api/global-patterns/candidates",
            json!({
                "title": "No CSRF",
                "generalized_body": "Should reject",
                "epistemic_kind": "verified_fact",
                "contains_private_or_company_info": false,
                "sanitization_note": "clean"
            }),
            Some(ORIGIN),
            false,
        )
        .await;
    assert_eq!(no_csrf.status, 403);

    // 2. Submit three candidates:
    //    (a) generalized clean candidate -> will be approved
    //    (b) generalized clean candidate -> left pending_approval
    //    (c) candidate flagged with private/company info -> must NEVER be approved or visible
    let cand_clean = one
        .post(
            "/api/global-patterns/candidates",
            json!({
                "title": "Atomic idempotency check",
                "generalized_body": "APPROVED_PATTERN_BODY: Validate submission_id inside BEGIN IMMEDIATE.",
                "epistemic_kind": "verified_fact",
                "contains_private_or_company_info": false,
                "sanitization_note": "Generalized across projects; zero client identifiers."
            }),
        )
        .await;
    assert_eq!(cand_clean.status, 201);
    let clean_id = cand_clean.body["id"].as_str().unwrap().to_owned();

    let cand_pending = one
        .post(
            "/api/global-patterns/candidates",
            json!({
                "title": "Pending draft pattern",
                "generalized_body": "PENDING_CANDIDATE_MUST_NOT_APPEAR",
                "epistemic_kind": "decision",
                "contains_private_or_company_info": false,
                "sanitization_note": "Awaiting review."
            }),
        )
        .await;
    assert_eq!(cand_pending.status, 201);

    let cand_private = one
        .post(
            "/api/global-patterns/candidates",
            json!({
                "title": "Leaked client pattern",
                "generalized_body": "PRIVATE_CANDIDATE_COMPANY_ALPHA_SECRET_DETAIL",
                "epistemic_kind": "assumption",
                "contains_private_or_company_info": true,
                "sanitization_note": "Contains company specific data."
            }),
        )
        .await;
    assert_eq!(cand_private.status, 201);
    let private_id = cand_private.body["id"].as_str().unwrap().to_owned();

    // 3. Non-designated accounts (`one` programmer AND `admin` who is also company manager) receive 403
    //    when listing candidates or deciding publication, with zero state mutation.
    for unauthorized in [&mut one, &mut admin] {
        let before = unauthorized.business_snapshot().await;
        let list = unauthorized.get("/api/global-patterns/candidates").await;
        assert_eq!(list.status, 403);
        let decide = unauthorized
            .post(
                &format!("/api/global-patterns/candidates/{clean_id}/decision"),
                json!({
                    "decision": "approved",
                    "confirmed_no_private_info": true,
                    "reason": "Unauthorized approval attempt"
                }),
            )
            .await;
        assert_eq!(decide.status, 403);
        assert_eq!(before, unauthorized.business_snapshot().await);
    }

    // 4. Designated approver (`two`) can list candidates.
    let listed = two.get("/api/global-patterns/candidates").await;
    assert_eq!(listed.status, 200);
    assert_eq!(listed.body["items"].as_array().unwrap().len(), 3);

    // 5. Approving a candidate flagged with private/company info MUST fail 400 without publishing.
    let bad_private = two
        .post(
            &format!("/api/global-patterns/candidates/{private_id}/decision"),
            json!({
                "decision": "approved",
                "confirmed_no_private_info": true,
                "reason": "Should fail because candidate flag is true"
            }),
        )
        .await;
    assert_eq!(bad_private.status, 400);

    // 6. Approving clean candidate WITHOUT confirmed_no_private_info=true MUST fail 400.
    let bad_confirm = two
        .post(
            &format!("/api/global-patterns/candidates/{clean_id}/decision"),
            json!({
                "decision": "approved",
                "confirmed_no_private_info": false,
                "reason": "Missing privacy confirmation"
            }),
        )
        .await;
    assert_eq!(bad_confirm.status, 400);

    // 7. Valid approval creates an independent GlobalPattern entry.
    let approved = two
        .post(
            &format!("/api/global-patterns/candidates/{clean_id}/decision"),
            json!({
                "decision": "approved",
                "confirmed_no_private_info": true,
                "reason": "Verified generalized and free of private or company data."
            }),
        )
        .await;
    assert_eq!(approved.status, 200);
    assert!(approved.body["pattern_id"].as_str().is_some());

    // 8. Querying DepthWiki global returns ONLY the approved pattern, with ZERO private/pending content
    //    and ZERO fields linking back to candidate, company, client, project, or private entries.
    let global = one.get("/api/global-patterns").await;
    assert_eq!(global.status, 200);
    let items = global.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item["title"], "Atomic idempotency check");
    assert_eq!(item["status"], "approved");
    let raw = global.body.to_string();
    assert!(raw.contains("APPROVED_PATTERN_BODY"));
    assert!(!raw.contains("PENDING_CANDIDATE_MUST_NOT_APPEAR"));
    assert!(!raw.contains("PRIVATE_CANDIDATE_COMPANY_ALPHA_SECRET_DETAIL"));
    assert!(!raw.contains(&clean_id));
    for forbidden_key in [
        "candidate_id",
        "company_id",
        "client_id",
        "project_id",
        "private_experience_id",
        "source_id",
        "submitted_by",
    ] {
        assert!(
            item.get(forbidden_key).is_none(),
            "global pattern must not expose field {forbidden_key}"
        );
    }

    // 9. Consulting DepthWiki global does NOT grant access to unassigned wikis.
    let foreign_wiki = one.get("/api/wikis/estimator/records").await;
    assert_eq!(foreign_wiki.status, 404);

    // 10. Revoking the approved candidate removes the published pattern from global queries.
    let revoked = two
        .post(
            &format!("/api/global-patterns/candidates/{clean_id}/decision"),
            json!({
                "decision": "revoked",
                "confirmed_no_private_info": true,
                "reason": "Superseded pattern"
            }),
        )
        .await;
    assert_eq!(revoked.status, 200);
    let after_revoke = one.get("/api/global-patterns").await;
    assert_eq!(after_revoke.status, 200);
    assert!(after_revoke.body["items"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn secret_decoy_never_appears_across_all_three_memory_layers() {
    use sipibrain::{
        models::{
            CompanyAction, CompanyCompartmentInput, CompanyPermissionInput, CompanyQuery, Role,
            SubjectKind, User,
        },
        windows_vault::VaultWrite,
    };
    use std::sync::Arc;
    use vault::{CANARY, Double};

    const NOW: i64 = 1_796_230_000;
    let mut one = TestClient::knowledge().await;
    let fake = Arc::new(Double::new(VaultWrite::Written, Some(true)));
    one.router =
        sipibrain::api::application_with_vault(one.pool.clone(), ORIGIN, &one.root, Some(fake))
            .await
            .unwrap();

    // Create a local fictitious secret via POST /api/secrets.
    let created = one
        .post(
            "/api/secrets",
            json!({"name": "us6-canary", "value": CANARY}),
        )
        .await;
    assert_eq!(created.status, 201);

    // Layer 1 (company compartments): zero canary appearances.
    let mgr = User {
        id: "two".into(),
        username: "two".into(),
        role: Role::Programmer,
    };
    services::designate_company_permission_manager(&one.pool, "two", "mgr-canary")
        .await
        .unwrap();
    services::create_company_compartment(
        &one.pool,
        &mgr,
        CompanyCompartmentInput {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            display_name: "Company A".into(),
        },
    )
    .await
    .unwrap();
    services::grant_company_permission(
        &one.pool,
        &mgr,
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
    let layer1 = services::query_company_records(
        &one.pool,
        SubjectKind::User,
        "one",
        CompanyQuery {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: None,
            q: Some(CANARY.into()),
        },
        NOW,
    )
    .await
    .unwrap();
    assert!(layer1.items.is_empty());

    // Layer 2 (DepthWiki privado): zero canary appearances.
    #[cfg(feature = "spec001-exchange-contract")]
    {
        use sipibrain::{integrations::VerifiedAgent, models::PrivateExperienceQuery};
        let insight = VerifiedAgent::from_authenticated_adapter("insight", "insight", "one");
        let layer2 = services::query_private_experiences(
            &one.pool,
            Some(&insight),
            PrivateExperienceQuery {
                task_company_id: None,
                task_project_id: None,
                q: Some(CANARY.into()),
                include_unscoped: true,
            },
            NOW,
        )
        .await
        .unwrap();
        assert!(layer2.items.is_empty());
    }

    // Layer 3 (DepthWiki global): zero canary appearances.
    let layer3 = one.get(&format!("/api/global-patterns?q={CANARY}")).await;
    assert_eq!((layer3.status, layer3.body), (200, json!({"items": []})));
}
