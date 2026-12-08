#![cfg(feature = "spec001-exchange-contract")]
mod common;

use common::TestClient;
use serde_json::json;
use sipibrain::{
    integrations::{
        ConversationBinding, EstimatorDestination, NexusExchangeDecisionInput, ProjectedFragment,
        ReadySignal, SyntheticKeyAuthority, confirm_nexus_delivery, get_nexus_delivery,
        mark_nexus_awaiting_receipt, mark_nexus_indeterminate, prepare_nexus_projection,
    },
    models::{
        CompanyAction, CompanyCompartmentInput, CompanyFragmentInput, CompanyPermissionInput,
        ErrorCode, NexusDeliveryState, Role, SubjectKind, User,
    },
    services,
};

const NOW: i64 = 1_796_210_000;
const PURPOSE: &str = "Estimate project Alfa via Nexus";

fn manager() -> User {
    User {
        id: "two".into(),
        username: "two".into(),
        role: Role::Programmer,
    }
}

async fn setup_compartments_and_fragments(
    c: &mut TestClient,
) -> (String, String, String, String, String) {
    let mgr = manager();
    services::designate_company_permission_manager(&c.pool, "two", "mgr-nexus-test")
        .await
        .unwrap();
    for (cid, name) in [
        ("company-a", "Company A"),
        ("company-b", "Company B"),
        ("company-c", "Company C"),
    ] {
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
        services::grant_company_permission(
            &c.pool,
            &mgr,
            CompanyPermissionInput {
                subject_kind: SubjectKind::User,
                subject_id: "one".into(),
                wiki_id: "insight".into(),
                company_id: cid.into(),
                project_id: None,
                action: CompanyAction::Write,
                purpose: None,
                expires_at: Some(NOW + 3600),
            },
            NOW,
        )
        .await
        .unwrap();
    }

    // Export on insight + receive on estimator ONLY for company-a and PURPOSE.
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
            purpose: Some(PURPOSE.into()),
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
            purpose: Some(PURPOSE.into()),
            expires_at: Some(NOW + 3600),
        },
        NOW,
    )
    .await
    .unwrap();

    let src = c
        .source("Original source with unapproved private details")
        .await;
    let src_id = src["id"].as_str().unwrap().to_owned();

    let rec_a1 = c.record("Full record A1 body", vec![src_id.clone()]).await;
    let rec_a2 = c.record("Full record A2 body", vec![src_id.clone()]).await;
    let rec_b1 = c.record("Full record B1 body", vec![src_id.clone()]).await;
    let rec_c1 = c.record("Full record C1 body", vec![src_id]).await;

    let a1 = services::register_company_fragment(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyFragmentInput {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: None,
            record_id: rec_a1["id"].as_str().unwrap().into(),
            revision_id: rec_a1["head_revision_id"].as_str().unwrap().into(),
            projected_text: "PROJECTION_A1_ONLY".into(),
        },
        NOW,
    )
    .await
    .unwrap();
    let a2 = services::register_company_fragment(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyFragmentInput {
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: None,
            record_id: rec_a2["id"].as_str().unwrap().into(),
            revision_id: rec_a2["head_revision_id"].as_str().unwrap().into(),
            projected_text: "PROJECTION_A2_FORBIDDEN".into(),
        },
        NOW,
    )
    .await
    .unwrap();
    let b1 = services::register_company_fragment(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyFragmentInput {
            wiki_id: "insight".into(),
            company_id: "company-b".into(),
            project_id: None,
            record_id: rec_b1["id"].as_str().unwrap().into(),
            revision_id: rec_b1["head_revision_id"].as_str().unwrap().into(),
            projected_text: "PROJECTION_B1_FORBIDDEN".into(),
        },
        NOW,
    )
    .await
    .unwrap();
    let c1 = services::register_company_fragment(
        &c.pool,
        SubjectKind::User,
        "one",
        CompanyFragmentInput {
            wiki_id: "insight".into(),
            company_id: "company-c".into(),
            project_id: None,
            record_id: rec_c1["id"].as_str().unwrap().into(),
            revision_id: rec_c1["head_revision_id"].as_str().unwrap().into(),
            projected_text: "PROJECTION_C1_FORBIDDEN".into(),
        },
        NOW,
    )
    .await
    .unwrap();

    (
        a1.id,
        a2.id,
        b1.id,
        c1.id,
        rec_a1["id"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test]
async fn sc008_only_authorized_a1_travels_signal_has_no_body_and_only_valid_receipt_confirms() {
    let mut c = TestClient::knowledge().await;
    let (a1_id, a2_id, b1_id, c1_id, _rec_a1_id) = setup_compartments_and_fragments(&mut c).await;

    let brain_signer = SyntheticKeyAuthority::new("sipi-brain", "brain-synthetic-key-v1");
    let estimator_signer =
        SyntheticKeyAuthority::new("sipi-estimator-runtime", "estimator-synthetic-key-v1");
    let foreign_signer = SyntheticKeyAuthority::new("foreign-runtime", "foreign-key");

    let decision = NexusExchangeDecisionInput {
        decision_id: "dec-sc008-1".into(),
        request_id: "req-sc008-1".into(),
        context_id: "ctx-original-1".into(),
        requester_agent_id: "estimator".into(),
        origin_wiki_id: "insight".into(),
        recipient_agent_id: "estimator".into(),
        company_id: "company-a".into(),
        project_id: None,
        purpose: PURPOSE.into(),
        allowed_fragment_ids: vec![a1_id.clone()],
        authority_ref: "sipecom-authority-v1".into(),
        decided_at: NOW - 5,
        expires_at: NOW + 120,
        revoked_at: None,
    };

    let (bundle, delivery) =
        prepare_nexus_projection(&c.pool, "estimator", &decision, &brain_signer, NOW)
            .await
            .unwrap();

    // Only A1 projection travels; zero A2/B1/C1, zero global patterns, zero private fields.
    assert_eq!(delivery.state, NexusDeliveryState::Pending);
    assert_eq!(bundle.company_context.len(), 1);
    assert_eq!(bundle.company_context[0].fragment_id, a1_id);
    assert_eq!(
        bundle.company_context[0].projected_text,
        "PROJECTION_A1_ONLY"
    );
    assert!(bundle.global_patterns.is_empty());
    assert!(bundle.private_fields.is_empty());
    assert!(
        !bundle.company_context.iter().any(|f| {
            f.fragment_id == a2_id || f.fragment_id == b1_id || f.fragment_id == c1_id
        })
    );

    // Ready signal carries ONLY correlation IDs and resolves to original conversation binding.
    let mut dest = EstimatorDestination::new(estimator_signer.clone(), "sipi-brain");
    dest.bind_conversation(ConversationBinding {
        request_id: "req-sc008-1".into(),
        context_id: "ctx-original-1".into(),
        recipient_agent_id: "estimator".into(),
        company_id: "company-a".into(),
        project_id: None,
        conversation_ref: "conv-opaque-orig-1".into(),
        open: true,
    });
    let signal = ReadySignal {
        request_id: "req-sc008-1".into(),
        context_id: "ctx-original-1".into(),
    };
    let bound = dest.handle_ready_signal(&signal).unwrap();
    assert_eq!(bound.conversation_ref, "conv-opaque-orig-1");

    // Nexus `2xx`/`delivered` ONLY advances Brain to `awaiting_receipt`, NEVER `confirmed`.
    let awaiting = mark_nexus_awaiting_receipt(&c.pool, "req-sc008-1", NOW + 1)
        .await
        .unwrap();
    assert_eq!(awaiting.state, NexusDeliveryState::AwaitingReceipt);
    assert!(awaiting.confirmed_at.is_none());

    // Mixed response containing global_patterns or private_fields MUST be rejected by Estimator with zero incorporation.
    let mut mixed_global = bundle.clone();
    mixed_global
        .global_patterns
        .push("Leaked global pattern".into());
    assert!(
        dest.validate_and_incorporate(&mixed_global, &brain_signer, "sipi-brain", NOW + 2)
            .is_err()
    );
    assert!(dest.incorporated.is_empty());

    let mut mixed_private = bundle.clone();
    mixed_private
        .private_fields
        .push("Leaked private note".into());
    assert!(
        dest.validate_and_incorporate(&mixed_private, &brain_signer, "sipi-brain", NOW + 2)
            .is_err()
    );
    assert!(dest.incorporated.is_empty());

    // Tampered fragment body fails manifest hash verification.
    let mut tampered = bundle.clone();
    tampered.company_context[0].projected_text = "TAMPERED_TEXT".into();
    assert!(
        dest.validate_and_incorporate(&tampered, &brain_signer, "sipi-brain", NOW + 2)
            .is_err()
    );

    // Extra out-of-manifest fragment is rejected.
    let mut extra = bundle.clone();
    extra.company_context.push(ProjectedFragment {
        fragment_id: a2_id.clone(),
        projected_text: "PROJECTION_A2_FORBIDDEN".into(),
    });
    assert!(
        dest.validate_and_incorporate(&extra, &brain_signer, "sipi-brain", NOW + 2)
            .is_err()
    );

    // Valid incorporation happens once and produces verifiable signed RecipientReceipt.
    let inc = dest
        .validate_and_incorporate(&bundle, &brain_signer, "sipi-brain", NOW + 3)
        .unwrap();
    assert_eq!(inc.fragments.len(), 1);
    assert_eq!(inc.receipt.manifest_hash, bundle.manifest.manifest_hash);
    assert_eq!(inc.receipt.conversation_ref, "conv-opaque-orig-1");

    // Second incorporation attempt for the same (request_id, context_id) is deduplicated without double-incorporating.
    let inc_again = dest
        .validate_and_incorporate(&bundle, &brain_signer, "sipi-brain", NOW + 4)
        .unwrap();
    assert_eq!(
        inc_again.receipt.incorporation_event_id,
        inc.receipt.incorporation_event_id
    );

    // Forged / foreign receipt MUST NOT confirm delivery in Brain.
    let mut forged = inc.receipt.clone();
    forged.signature = foreign_signer.sign("forged");
    assert!(
        confirm_nexus_delivery(&c.pool, &forged, &estimator_signer, "sipi-brain", NOW + 5)
            .await
            .is_err()
    );
    let still_awaiting = get_nexus_delivery(&c.pool, "req-sc008-1").await.unwrap();
    assert_eq!(still_awaiting.state, NexusDeliveryState::AwaitingReceipt);

    // Valid receipt confirms delivery.
    let confirmed = confirm_nexus_delivery(
        &c.pool,
        &inc.receipt,
        &estimator_signer,
        "sipi-brain",
        NOW + 6,
    )
    .await
    .unwrap();
    assert_eq!(confirmed.state, NexusDeliveryState::Confirmed);
    assert_eq!(
        confirmed.receipt_event_id.as_deref(),
        Some(inc.receipt.incorporation_event_id.as_str())
    );

    // Re-submitting exact same receipt is idempotent.
    let idempotent = confirm_nexus_delivery(
        &c.pool,
        &inc.receipt,
        &estimator_signer,
        "sipi-brain",
        NOW + 7,
    )
    .await
    .unwrap();
    assert_eq!(idempotent.state, NexusDeliveryState::Confirmed);
    assert_eq!(idempotent.receipt_event_id, confirmed.receipt_event_id);

    // Submitting a DIFFERENT valid-looking receipt for the same request_id fails 409 without replacing the first.
    let mut conflicting = inc.receipt.clone();
    conflicting.incorporation_event_id = "evt-conflicting-999".into();
    conflicting.signature = estimator_signer.sign(&format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}",
        conflicting.version,
        conflicting.issuer,
        conflicting.audience,
        conflicting.request_id,
        conflicting.context_id,
        conflicting.conversation_ref,
        conflicting.manifest_hash,
        conflicting.incorporation_event_id,
        conflicting.confirmed_at
    ));
    let conflict_err = confirm_nexus_delivery(
        &c.pool,
        &conflicting,
        &estimator_signer,
        "sipi-brain",
        NOW + 8,
    )
    .await
    .unwrap_err();
    assert!(matches!(conflict_err.0, ErrorCode::IdempotencyConflict));
    let persisted = get_nexus_delivery(&c.pool, "req-sc008-1").await.unwrap();
    assert_eq!(persisted.receipt_event_id, confirmed.receipt_event_id);
}

#[tokio::test]
async fn sc008_rejects_changed_revision_revoked_auth_wrong_credential_closed_or_second_conversation()
 {
    let mut c = TestClient::knowledge().await;
    let (a1_id, _a2_id, b1_id, _c1_id, rec_a1_id) = setup_compartments_and_fragments(&mut c).await;

    let brain_signer = SyntheticKeyAuthority::new("sipi-brain", "brain-synthetic-key-v1");
    let estimator_signer =
        SyntheticKeyAuthority::new("sipi-estimator-runtime", "estimator-synthetic-key-v1");

    // 1. Foreign authenticated requester cannot collect on behalf of estimator.
    let base_decision = NexusExchangeDecisionInput {
        decision_id: "dec-sc008-neg".into(),
        request_id: "req-sc008-neg".into(),
        context_id: "ctx-neg-1".into(),
        requester_agent_id: "estimator".into(),
        origin_wiki_id: "insight".into(),
        recipient_agent_id: "estimator".into(),
        company_id: "company-a".into(),
        project_id: None,
        purpose: PURPOSE.into(),
        allowed_fragment_ids: vec![a1_id.clone()],
        authority_ref: "sipecom-authority-v1".into(),
        decided_at: NOW - 5,
        expires_at: NOW + 120,
        revoked_at: None,
    };
    assert!(
        prepare_nexus_projection(&c.pool, "insight", &base_decision, &brain_signer, NOW)
            .await
            .is_err()
    );

    // 2. Revoked decision yields zero delivery.
    let mut revoked_dec = base_decision.clone();
    revoked_dec.revoked_at = Some(NOW - 1);
    assert!(
        prepare_nexus_projection(&c.pool, "estimator", &revoked_dec, &brain_signer, NOW)
            .await
            .is_err()
    );

    // 3. Cross-compartment fragment reference (B1 requested under company-a) is rejected.
    let mut cross_comp = base_decision.clone();
    cross_comp.allowed_fragment_ids = vec![b1_id];
    assert!(
        prepare_nexus_projection(&c.pool, "estimator", &cross_comp, &brain_signer, NOW)
            .await
            .is_err()
    );

    // 4. Valid projection, then test closed conversation, second conversation, and indeterminate state.
    let (bundle, _) =
        prepare_nexus_projection(&c.pool, "estimator", &base_decision, &brain_signer, NOW)
            .await
            .unwrap();
    mark_nexus_awaiting_receipt(&c.pool, "req-sc008-neg", NOW + 1)
        .await
        .unwrap();

    // Second conversation (`ctx-second-2`) receives ZERO context.
    let mut dest = EstimatorDestination::new(estimator_signer, "sipi-brain");
    dest.bind_conversation(ConversationBinding {
        request_id: "req-sc008-neg".into(),
        context_id: "ctx-second-2".into(),
        recipient_agent_id: "estimator".into(),
        company_id: "company-a".into(),
        project_id: None,
        conversation_ref: "conv-second".into(),
        open: true,
    });
    assert!(
        dest.validate_and_incorporate(&bundle, &brain_signer, "sipi-brain", NOW + 2)
            .is_err()
    );
    assert!(dest.incorporated.is_empty());

    // Closed original conversation also rejects incorporation.
    dest.bind_conversation(ConversationBinding {
        request_id: "req-sc008-neg".into(),
        context_id: "ctx-neg-1".into(),
        recipient_agent_id: "estimator".into(),
        company_id: "company-a".into(),
        project_id: None,
        conversation_ref: "conv-orig-closed".into(),
        open: true,
    });
    dest.close_conversation("req-sc008-neg", "ctx-neg-1");
    assert!(
        dest.validate_and_incorporate(&bundle, &brain_signer, "sipi-brain", NOW + 3)
            .is_err()
    );

    // Marking indeterminate leaves delivery indeterminate without confirming.
    let ind = mark_nexus_indeterminate(&c.pool, "req-sc008-neg", NOW + 4)
        .await
        .unwrap();
    assert_eq!(ind.state, NexusDeliveryState::Indeterminate);

    // 5. Changing the record's revision invalidates the old fragment approval.
    let rec_detail = c
        .get(&format!("/api/wikis/insight/records/{rec_a1_id}"))
        .await;
    let base_rev = rec_detail.body["head_revision_id"].as_str().unwrap();
    let prop = c
        .post(
            &format!("/api/wikis/insight/records/{rec_a1_id}/proposals"),
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "base_revision_id": base_rev,
                "body_markdown": "Updated record A1 body after approval",
                "epistemic_kind": "verified_fact",
                "source_ids": []
            }),
        )
        .await;
    assert_eq!(prop.status, 201);

    let mut post_rev_decision = base_decision.clone();
    post_rev_decision.decision_id = "dec-sc008-post-rev".into();
    post_rev_decision.request_id = "req-sc008-post-rev".into();
    assert!(
        prepare_nexus_projection(
            &c.pool,
            "estimator",
            &post_rev_decision,
            &brain_signer,
            NOW + 5
        )
        .await
        .is_err()
    );
}
