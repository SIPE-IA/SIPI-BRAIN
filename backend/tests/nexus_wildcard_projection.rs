#![cfg(feature = "spec001-exchange-contract")]
//! `allowed_fragment_ids: ["*"]` delivers every current fragment of one project.
mod common;

use common::TestClient;
use sipibrain::{
    integrations::{NexusExchangeDecisionInput, SyntheticKeyAuthority, prepare_nexus_projection},
    models::{CompanyAction, CompanyPermissionInput, ContributionInput, Role, SubjectKind, User},
    services,
};

const NOW: i64 = 1_796_210_000;

async fn grant(
    c: &TestClient,
    kind: SubjectKind,
    subject: &str,
    action: CompanyAction,
    purpose: Option<&str>,
) {
    services::grant_company_permission(
        &c.pool,
        &User {
            id: "two".into(),
            username: "two".into(),
            role: Role::Programmer,
        },
        CompanyPermissionInput {
            subject_kind: kind,
            subject_id: subject.into(),
            wiki_id: "insight".into(),
            company_id: "company-a".into(),
            project_id: None,
            action,
            purpose: purpose.map(Into::into),
            expires_at: None,
        },
        1_796_000_000,
    )
    .await
    .unwrap();
}

async fn world() -> TestClient {
    let c = TestClient::new().await;
    c.seed_accounts().await;
    for sql in [
        "INSERT INTO clients(id,display_name) VALUES('client-a','Client A')",
        "INSERT INTO projects(id,name,client_id) VALUES('project-a','Project A','client-a'),('project-b','Project B','client-a')",
        "INSERT INTO company_compartments(id,wiki_id,company_id,display_name,created_at) VALUES('cc-a','insight','company-a','Company A','2026-12-10T00:00:00Z')",
        "INSERT INTO person_email_assignments(email,user_id,assigned_by,assigned_at) VALUES('one@example.test','one','admin','2026-12-11T00:00:00Z')",
    ] {
        sqlx::query(sql).execute(&c.pool).await.unwrap();
    }
    services::designate_company_permission_manager(&c.pool, "two", "test")
        .await
        .unwrap();
    services::set_receiving_compartment(&c.pool, "insight", "company-a")
        .await
        .unwrap();
    grant(&c, SubjectKind::User, "one", CompanyAction::Write, None).await;
    grant(
        &c,
        SubjectKind::Agent,
        "insight",
        CompanyAction::Export,
        Some("estimate"),
    )
    .await;
    grant(
        &c,
        SubjectKind::Agent,
        "estimator",
        CompanyAction::Receive,
        Some("estimate"),
    )
    .await;
    c
}

async fn contribute(c: &TestClient, key: char, project: &str, text: &str) -> String {
    let input: ContributionInput = serde_json::from_value(serde_json::json!({
        "idempotency_key": key.to_string().repeat(64),
        "author": "cli-1",
        "person_email": "one@example.test",
        "company_id": "company-a",
        "client_id": "client-a",
        "project_id": project,
        "purpose": "estimate",
        "kind": "note",
        "title": "Synthetic note",
        "text": text,
        "contributed_at": "2026-12-10T10:00:00+00:00",
    }))
    .unwrap();
    services::save_contribution(&c.pool, input)
        .await
        .unwrap()
        .record_id
}

/// The delivered texts, sorted, or `None` when Brain refuses.
async fn ask(
    c: &TestClient,
    request: &str,
    recipient: &str,
    project: Option<&str>,
    ids: &[&str],
) -> Option<Vec<String>> {
    let decision = NexusExchangeDecisionInput {
        decision_id: format!("dec-{request}"),
        request_id: request.into(),
        context_id: "ctx".into(),
        requester_agent_id: recipient.into(),
        origin_wiki_id: "insight".into(),
        recipient_agent_id: recipient.into(),
        company_id: "company-a".into(),
        project_id: project.map(Into::into),
        purpose: "estimate".into(),
        allowed_fragment_ids: ids.iter().map(|id| id.to_string()).collect(),
        authority_ref: "test".into(),
        decided_at: NOW - 5,
        expires_at: NOW + 120,
        revoked_at: None,
    };
    let signer = SyntheticKeyAuthority::new("sipi-brain", "synthetic-key");
    let (bundle, _) = prepare_nexus_projection(&c.pool, recipient, &decision, &signer, NOW)
        .await
        .ok()?;
    assert_eq!(bundle.manifest.items.len(), bundle.company_context.len());
    assert!(bundle.company_context.iter().all(|f| f.fragment_id != "*"));
    let mut texts: Vec<String> = bundle
        .company_context
        .into_iter()
        .map(|f| f.projected_text.replace("Synthetic note\n\n", ""))
        .collect();
    texts.sort();
    Some(texts)
}

#[tokio::test]
async fn the_wildcard_delivers_the_current_fragments_of_one_project() {
    let c = world().await;
    contribute(&c, 'a', "project-a", "first").await;
    let conflicted = contribute(&c, 'b', "project-a", "conflicted").await;
    let edited = contribute(&c, 'c', "project-a", "edited").await;
    contribute(&c, 'd', "project-b", "other project").await;
    let before = ask(&c, "r1", "estimator", Some("project-a"), &["*"])
        .await
        .unwrap();
    assert_eq!(before, ["conflicted", "edited", "first"]);

    sqlx::query("UPDATE records SET state='conflicted' WHERE id=$1")
        .bind(&conflicted)
        .execute(&c.pool)
        .await
        .unwrap();
    // A newer head revision leaves the old fragment stale.
    sqlx::query("WITH next AS (INSERT INTO revisions(id,record_id,parent_revision_id,body_markdown,author_id,created_at,epistemic_kind) SELECT 'newer',record_id,id,'newer',author_id,created_at,epistemic_kind FROM revisions WHERE record_id=$1 RETURNING record_id) UPDATE records SET head_revision_id='newer' FROM next WHERE records.id=next.record_id")
        .bind(&edited)
        .execute(&c.pool)
        .await
        .unwrap();
    contribute(&c, 'e', "project-a", "just saved").await;
    let after = ask(&c, "r2", "estimator", Some("project-a"), &["*"])
        .await
        .unwrap();
    assert_eq!(after, ["first", "just saved"]);

    let stored: String = sqlx::query_scalar(
        "SELECT allowed_fragment_ids FROM nexus_exchange_decisions WHERE request_id='r2'",
    )
    .fetch_one(&c.pool)
    .await
    .unwrap();
    let stored: Vec<String> = serde_json::from_str(&stored).unwrap();
    assert_eq!(stored.len(), 2);
    assert!(!stored.contains(&"*".to_string()));
}

#[tokio::test]
async fn the_wildcard_is_refused_when_mixed_unscoped_or_not_permitted() {
    let c = world().await;
    contribute(&c, 'a', "project-a", "first").await;
    let id: String = sqlx::query_scalar("SELECT id FROM company_fragments")
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(
        ask(&c, "r1", "estimator", Some("project-a"), &["*", &id]).await,
        None
    );
    assert_eq!(ask(&c, "r2", "estimator", None, &["*"]).await, None);
    assert_eq!(
        ask(&c, "r3", "insight", Some("project-a"), &["*"]).await,
        None
    );
    // An explicit list behaves as before.
    assert_eq!(
        ask(&c, "r4", "estimator", Some("project-a"), &[&id])
            .await
            .unwrap(),
        ["first"]
    );
}
