mod common;

use common::TestClient;
use serde_json::json;
use sipibrain::{
    models::{ErrorCode, Role, User},
    services::retrieve_rfds,
};

fn user(id: &str, role: Role) -> User {
    User {
        id: id.into(),
        username: id.into(),
        role,
    }
}

async fn fixture() -> TestClient {
    let c = TestClient::knowledge().await;
    sqlx::raw_sql(
        "INSERT INTO clients VALUES ('alfa', 'Same name'), ('beta', 'Same name');
         INSERT INTO projects VALUES ('project-alfa', 'Same project name', 'alfa'),
           ('project-beta', 'Same project name', 'beta'), ('also-alfa', 'Another', 'alfa'),
           ('empty', 'Empty', 'alfa'), ('without-client', 'Independent', NULL);",
    )
    .execute(&c.pool)
    .await
    .unwrap();
    c
}

async fn source(c: &mut TestClient, project: &str, origin: &str) -> String {
    let reply = c
        .post(
            "/api/wikis/insight/sources",
            json!({
                "body": "Original source text must not be included in a scoped retrieval",
                "origin_kind": "selected_text", "origin_ref": origin, "project_id": project
            }),
        )
        .await;
    assert_eq!(reply.status, 201, "{}", reply.body);
    reply.body["id"].as_str().unwrap().into()
}

async fn add_record(
    c: &mut TestClient,
    kind: &str,
    title: &str,
    project: &str,
    client: Option<&str>,
    sources: &[String],
) -> serde_json::Value {
    let reply = c
        .post(
            "/api/wikis/insight/records",
            json!({
                "submission_id": uuid::Uuid::new_v4(),
                "kind": kind, "title": title, "body_markdown": format!("Synthetic text: {title}"),
                "project_id": project, "client_id": client, "epistemic_kind": "assumption",
                "source_ids": sources
            }),
        )
        .await;
    assert_eq!(reply.status, 201, "{}", reply.body);
    reply.body
}

#[tokio::test]
async fn retrieves_three_individual_rfds_with_only_same_project_provenance() {
    let mut c = fixture().await;
    let one = user("one", Role::Programmer);
    let alfa = source(&mut c, "project-alfa", "Synthetic Alfa reference").await;
    let second_alfa = source(&mut c, "project-alfa", "Second Alfa reference").await;
    let beta = source(
        &mut c,
        "project-beta",
        "BETA-PROVENANCE-MUST-NOT-BE-RETURNED",
    )
    .await;
    let first = add_record(
        &mut c,
        "rfd",
        "RFD-001",
        "project-alfa",
        Some("alfa"),
        &[alfa.clone(), beta, second_alfa.clone()],
    )
    .await;
    add_record(&mut c, "rfd", "RFD-002", "project-alfa", Some("alfa"), &[]).await;
    add_record(&mut c, "rfd", "RFD-003", "project-alfa", Some("alfa"), &[]).await;
    add_record(&mut c, "rfd", "RFD-004", "project-beta", Some("beta"), &[]).await;
    add_record(
        &mut c,
        "rfd",
        "Other project with same client",
        "also-alfa",
        Some("alfa"),
        &[],
    )
    .await;
    add_record(
        &mut c,
        "note",
        "Not an RFD",
        "project-alfa",
        Some("alfa"),
        &[],
    )
    .await;
    // US1 permits an untagged RFD. It must not inherit a client during retrieval.
    add_record(&mut c, "rfd", "No client label", "project-alfa", None, &[]).await;

    let before = c.business_snapshot().await;
    let mut result = retrieve_rfds(&c.pool, &one, "insight", "project-alfa", Some("alfa"))
        .await
        .unwrap()
        .items;
    result.sort_by(|a, b| a.record.title.cmp(&b.record.title));
    assert_eq!(
        result
            .iter()
            .map(|rfd| rfd.record.title.as_str())
            .collect::<Vec<_>>(),
        ["RFD-001", "RFD-002", "RFD-003"]
    );
    for rfd in &result {
        assert_eq!(rfd.record.wiki_id, "insight");
        assert_eq!(rfd.record.project_id.as_deref(), Some("project-alfa"));
        assert_eq!(rfd.record.client_id.as_deref(), Some("alfa"));
        assert_eq!(rfd.revision.id, rfd.record.head_revision_id);
        assert_eq!(rfd.revision.record_id, rfd.record.id);
        assert_eq!(
            rfd.revision.body_markdown,
            format!("Synthetic text: {}", rfd.record.title)
        );
    }
    assert_eq!(first["revision"]["id"], result[0].revision.id.as_str());
    assert_eq!(result[0].sources.len(), 2);
    assert!(
        result[0]
            .sources
            .iter()
            .any(|s| s.source_id == alfa && s.origin_ref == "Synthetic Alfa reference")
    );
    assert!(
        result[0]
            .sources
            .iter()
            .any(|s| s.source_id == second_alfa && s.origin_ref == "Second Alfa reference")
    );
    let encoded = serde_json::to_string(&result).unwrap();
    assert!(!encoded.contains("BETA-PROVENANCE"));
    assert!(!encoded.contains("Original source text"));
    assert!(result[1].sources.is_empty());

    let beta = retrieve_rfds(&c.pool, &one, "insight", "project-beta", Some("beta"))
        .await
        .unwrap();
    assert_eq!(beta.items.len(), 1);
    assert_eq!(beta.items[0].record.title, "RFD-004");
    assert_eq!(c.business_snapshot().await, before);
}

#[tokio::test]
async fn requires_exact_client_when_applicable_and_distinguishes_empty_scope() {
    let mut c = fixture().await;
    let one = user("one", Role::Programmer);
    add_record(&mut c, "rfd", "Independent", "without-client", None, &[]).await;
    for (project, client) in [
        ("project-alfa", None),
        ("project-alfa", Some("beta")),
        ("project-alfa", Some("Same name")),
        ("Same project name", Some("alfa")),
        ("", Some("alfa")),
        ("without-client", Some("alfa")),
    ] {
        assert!(matches!(
            retrieve_rfds(&c.pool, &one, "insight", project, client)
                .await
                .err()
                .map(|e| e.0),
            Some(ErrorCode::InvalidInput)
        ));
    }
    assert!(
        retrieve_rfds(&c.pool, &one, "insight", "empty", Some("alfa"))
            .await
            .unwrap()
            .items
            .is_empty()
    );
    let independent = retrieve_rfds(&c.pool, &one, "insight", "without-client", None)
        .await
        .unwrap();
    assert_eq!(independent.items.len(), 1);
    assert_eq!(independent.items[0].record.client_id, None);
}

#[tokio::test]
async fn requires_own_wiki_assignment_before_resolving_scope() {
    let mut c = fixture().await;
    let one = user("one", Role::Programmer);
    let admin = user("admin", Role::Admin);
    add_record(
        &mut c,
        "rfd",
        "Protected",
        "project-alfa",
        Some("alfa"),
        &[],
    )
    .await;
    for (actor, wiki, project) in [
        (&admin, "insight", "project-alfa"),
        (&one, "estimator", "project-alfa"),
        (&one, "estimator", "missing"),
    ] {
        assert!(matches!(
            retrieve_rfds(&c.pool, actor, wiki, project, Some("alfa"))
                .await
                .err()
                .map(|e| e.0),
            Some(ErrorCode::NotFound)
        ));
    }
    sqlx::query("DELETE FROM wiki_assignments WHERE user_id='one' AND wiki_id='insight'")
        .execute(&c.pool)
        .await
        .unwrap();
    assert!(matches!(
        retrieve_rfds(&c.pool, &one, "insight", "project-alfa", Some("alfa"))
            .await
            .err()
            .map(|e| e.0),
        Some(ErrorCode::NotFound)
    ));
}
