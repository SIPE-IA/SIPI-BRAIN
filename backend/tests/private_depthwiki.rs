#![cfg(feature = "spec001-exchange-contract")]
mod common;

use common::TestClient;
use serde_json::json;
use sipibrain::{
    integrations::{
        NexusExchangeDecisionInput, SyntheticKeyAuthority, VerifiedAgent, prepare_nexus_projection,
    },
    models::{
        CompanyAction, CompanyCompartmentInput, CompanyPermissionInput, EpistemicKind, ErrorCode,
        PrivateExperienceInput, PrivateExperienceQuery, PrivateExperienceState,
        PrivateReviewStatus, Role, SubjectKind, User,
    },
    services,
};

const NOW: i64 = 1_796_220_000;

fn manager() -> User {
    User {
        id: "two".into(),
        username: "two".into(),
        role: Role::Programmer,
    }
}

#[tokio::test]
async fn sc009_private_experience_survives_reopen_respects_owner_and_company_scope_and_blocks_nexus()
 {
    let mut c = TestClient::knowledge().await;
    let mgr = manager();
    services::designate_company_permission_manager(&c.pool, "two", "mgr-priv-test")
        .await
        .unwrap();

    // Create compartments A and B under insight wiki.
    for (cid, name) in [("company-a", "Company A"), ("company-b", "Company B")] {
        services::create_company_compartment(
            &c.pool,
            &mgr,
            CompanyCompartmentInput {
                wiki_id: "insight".into(),
                company_id: cid.into(),
                display_name: name.into(),
            },
        )
        .await
        .unwrap();
        // Grant insight read+write on both A and B, and export on A.
        for action in [CompanyAction::Read, CompanyAction::Write] {
            services::grant_company_permission(
                &c.pool,
                &mgr,
                CompanyPermissionInput {
                    subject_kind: SubjectKind::Agent,
                    subject_id: "insight".into(),
                    wiki_id: "insight".into(),
                    company_id: cid.into(),
                    project_id: None,
                    action,
                    purpose: None,
                    expires_at: Some(NOW + 3600),
                },
                NOW,
            )
            .await
            .unwrap();
        }
    }
    // Even if estimator has company-a permissions, estimator MUST NEVER see insight's private DepthWiki.
    services::grant_company_permission(
        &c.pool,
        &mgr,
        CompanyPermissionInput {
            subject_kind: SubjectKind::Agent,
            subject_id: "estimator".into(),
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
    services::grant_company_permission(
        &c.pool,
        &mgr,
        CompanyPermissionInput {
            subject_kind: SubjectKind::Agent,
            subject_id: "insight".into(),
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: None,
            action: CompanyAction::Export,
            purpose: Some("Attempt private leak".into()),
            expires_at: Some(NOW + 3600),
        },
        NOW,
    )
    .await
    .unwrap();
    services::grant_company_permission(
        &c.pool,
        &mgr,
        CompanyPermissionInput {
            subject_kind: SubjectKind::Agent,
            subject_id: "estimator".into(),
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: None,
            action: CompanyAction::Receive,
            purpose: Some("Attempt private leak".into()),
            expires_at: Some(NOW + 3600),
        },
        NOW,
    )
    .await
    .unwrap();

    // JSON payload attempting to inject owner_agent_id MUST be rejected by serde(deny_unknown_fields).
    let injected = serde_json::from_value::<PrivateExperienceInput>(json!({
        "owner_agent_id": "estimator",
        "company_id": "company-a",
        "project_id": null,
        "title": "Injected owner",
        "body_markdown": "Should not parse",
        "epistemic_kind": "decision",
        "origin_kind": "conversation",
        "origin_ref": "conv-1"
    }));
    assert!(injected.is_err());

    // Unauthenticated agent call is rejected.
    let unauth = services::record_private_experience(
        &c.pool,
        None,
        PrivateExperienceInput {
            company_id: Some("company-a".into()),
            project_id: None,
            title: "No principal".into(),
            body_markdown: "Must fail".into(),
            epistemic_kind: EpistemicKind::Assumption,
            origin_kind: "conversation".into(),
            origin_ref: "conv-0".into(),
        },
        NOW,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        unauth.0,
        ErrorCode::Unauthenticated | ErrorCode::Forbidden
    ));

    let insight_agent = VerifiedAgent::from_authenticated_adapter("insight", "insight", "one");
    let estimator_agent =
        VerifiedAgent::from_authenticated_adapter("estimator", "estimator", "one");

    // Record private learning linked to company-a and an unscoped private learning.
    let exp_a = services::record_private_experience(
        &c.pool,
        Some(&insight_agent),
        PrivateExperienceInput {
            company_id: Some("company-a".into()),
            project_id: None,
            title: "Company A estimation lesson".into(),
            body_markdown: "PRIVATE_LESSON_A_ONLY: Check legacy billing edge case.".into(),
            epistemic_kind: EpistemicKind::VerifiedFact,
            origin_kind: "task_reflection".into(),
            origin_ref: "conv-alpha-1".into(),
        },
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(exp_a.owner_agent_id, "insight");
    assert_eq!(exp_a.company_id.as_deref(), Some("company-a"));

    let exp_unscoped = services::record_private_experience(
        &c.pool,
        Some(&insight_agent),
        PrivateExperienceInput {
            company_id: None,
            project_id: None,
            title: "General personal checklist".into(),
            body_markdown: "PRIVATE_UNSCOPED_ONLY".into(),
            epistemic_kind: EpistemicKind::Decision,
            origin_kind: "task_reflection".into(),
            origin_ref: "conv-general-1".into(),
        },
        NOW,
    )
    .await
    .unwrap();
    assert!(exp_unscoped.company_id.is_none());

    // Reopen SQLite file to verify persistence across restart and fresh conversation without history.
    c.reopen().await;

    // 1. Owner recovers company-a private experience in an authorized task for company-a.
    let owner_a = services::query_private_experiences(
        &c.pool,
        Some(&insight_agent),
        PrivateExperienceQuery {
            task_company_id: Some("company-a".into()),
            task_project_id: None,
            q: Some("PRIVATE_LESSON_A_ONLY".into()),
            include_unscoped: false,
        },
        NOW + 10,
    )
    .await
    .unwrap();
    assert_eq!(owner_a.items.len(), 1);
    assert_eq!(owner_a.items[0].id, exp_a.id);

    // 2. Owner in a task for company-b gets ZERO results for company-a experience.
    let owner_b = services::query_private_experiences(
        &c.pool,
        Some(&insight_agent),
        PrivateExperienceQuery {
            task_company_id: Some("company-b".into()),
            task_project_id: None,
            q: None,
            include_unscoped: false,
        },
        NOW + 10,
    )
    .await
    .unwrap();
    assert!(owner_b.items.is_empty());

    // 3. Another agent (`estimator`) gets ZERO results even when querying company-a or unscoped.
    let other_agent = services::query_private_experiences(
        &c.pool,
        Some(&estimator_agent),
        PrivateExperienceQuery {
            task_company_id: None,
            task_project_id: None,
            q: None,
            include_unscoped: true,
        },
        NOW + 10,
    )
    .await
    .unwrap();
    assert!(other_agent.items.is_empty());

    // 4. Nexus connector MUST reject a PrivateExperience ID (private DepthWiki is never exportable via Nexus).
    let brain_signer = SyntheticKeyAuthority::new("sipi-brain", "brain-key");
    let nexus_attempt = prepare_nexus_projection(
        &c.pool,
        "estimator",
        &NexusExchangeDecisionInput {
            decision_id: "dec-priv-leak".into(),
            request_id: "req-priv-leak".into(),
            context_id: "ctx-priv-leak".into(),
            requester_agent_id: "estimator".into(),
            origin_wiki_id: "insight".into(),
            recipient_agent_id: "estimator".into(),
            company_id: "company-a".into(),
            project_id: None,
            purpose: "Attempt private leak".into(),
            allowed_fragment_ids: vec![exp_a.id.clone()],
            authority_ref: "auth-1".into(),
            decided_at: NOW,
            expires_at: NOW + 120,
            revoked_at: None,
        },
        &brain_signer,
        NOW + 10,
    )
    .await;
    assert!(nexus_attempt.is_err());

    // 5. Pilot wiki search MUST NOT return private experiences.
    let search = c
        .get("/api/wikis/insight/records?q=PRIVATE_LESSON_A_ONLY")
        .await;
    assert_eq!((search.status, search.body), (200, json!({"items": []})));

    // 6. Review & outdated state update works only for owner; outdated entries are excluded from active queries.
    assert!(
        services::review_private_experience(
            &c.pool,
            Some(&estimator_agent),
            &exp_a.id,
            PrivateReviewStatus::Outdated,
            Some(PrivateExperienceState::Outdated),
        )
        .await
        .is_err()
    );
    let reviewed = services::review_private_experience(
        &c.pool,
        Some(&insight_agent),
        &exp_a.id,
        PrivateReviewStatus::Outdated,
        Some(PrivateExperienceState::Outdated),
    )
    .await
    .unwrap();
    assert_eq!(reviewed.state, PrivateExperienceState::Outdated);
    let after_outdated = services::query_private_experiences(
        &c.pool,
        Some(&insight_agent),
        PrivateExperienceQuery {
            task_company_id: Some("company-a".into()),
            task_project_id: None,
            q: None,
            include_unscoped: false,
        },
        NOW + 20,
    )
    .await
    .unwrap();
    assert!(after_outdated.items.is_empty());
}
