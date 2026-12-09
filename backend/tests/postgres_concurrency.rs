mod common;

use common::{PASSWORD, TestClient, postgres::IsolatedTestDb};
use serde_json::json;
use sipibrain::{auth, models::*, services};

#[tokio::test]
async fn concurrent_admin_bootstrap_creates_at_most_one_administrator() {
    let (_db, pool) = IsolatedTestDb::new_migrated().await;

    let mut handles = Vec::new();
    for i in 0..5 {
        let p = pool.clone();
        handles.push(tokio::spawn(async move {
            auth::create_user(&p, &format!("admin-{i}"), PASSWORD.into(), true).await
        }));
    }

    let mut created = 0;
    let mut rejected = 0;
    for h in handles {
        match h.await.unwrap() {
            Ok(_) => created += 1,
            Err(ApiError(ErrorCode::Forbidden)) => rejected += 1,
            Err(other) => panic!("unexpected error during concurrent bootstrap: {:?}", other.0),
        }
    }
    assert_eq!(created, 1);
    assert_eq!(rejected, 4);

    let db_admins: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE role = 'admin'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(db_admins, 1);
}

#[tokio::test]
async fn concurrent_duplicate_submission_id_is_idempotent_with_single_record() {
    let c = TestClient::knowledge().await;
    let user = User {
        id: "one".into(),
        username: "one".into(),
        role: Role::Programmer,
    };
    let submission_id = uuid::Uuid::new_v4().to_string();

    let mut handles = Vec::new();
    for _ in 0..5 {
        let p = c.pool.clone();
        let u = user.clone();
        let sub = submission_id.clone();
        handles.push(tokio::spawn(async move {
            services::create_record(
                &p,
                &u,
                "insight",
                RecordInput {
                    submission_id: sub,
                    kind: RecordKind::Note,
                    title: "Concurrent idempotent note".into(),
                    body_markdown: "Same payload across concurrent callers".into(),
                    project_id: None,
                    client_id: None,
                    epistemic_kind: EpistemicKind::VerifiedFact,
                    source_ids: vec![],
                },
            )
            .await
        }));
    }

    let mut record_ids = std::collections::HashSet::new();
    for h in handles {
        let detail = h.await.unwrap().expect("concurrent idempotent call must succeed");
        record_ids.insert(detail.summary.id);
    }
    assert_eq!(record_ids.len(), 1);

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM records WHERE wiki_id = 'insight'")
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn concurrent_conflicting_proposals_produce_single_pending_conflict() {
    let mut c = TestClient::knowledge().await;
    let base = c.record("Initial body", vec![]).await;
    let record_id = base["id"].as_str().unwrap().to_owned();
    let base_rev = base["head_revision_id"].as_str().unwrap().to_owned();

    let user_one = User {
        id: "one".into(),
        username: "one".into(),
        role: Role::Programmer,
    };
    let user_two = User {
        id: "two".into(),
        username: "two".into(),
        role: Role::Programmer,
    };

    let p1 = c.pool.clone();
    let p2 = c.pool.clone();
    let (r1, r2) = (record_id.clone(), record_id.clone());
    let (b1, b2) = (base_rev.clone(), base_rev.clone());

    let h1 = tokio::spawn(async move {
        services::propose(
            &p1,
            &user_one,
            "insight",
            &r1,
            ProposalInput {
                submission_id: uuid::Uuid::new_v4().to_string(),
                base_revision_id: b1,
                body_markdown: "Concurrent edit A".into(),
                epistemic_kind: EpistemicKind::Decision,
                source_ids: vec![],
            },
        )
        .await
    });
    let h2 = tokio::spawn(async move {
        services::propose(
            &p2,
            &user_two,
            "insight",
            &r2,
            ProposalInput {
                submission_id: uuid::Uuid::new_v4().to_string(),
                base_revision_id: b2,
                body_markdown: "Concurrent edit B".into(),
                epistemic_kind: EpistemicKind::Decision,
                source_ids: vec![],
            },
        )
        .await
    });

    let res1 = h1.await.unwrap().unwrap();
    let res2 = h2.await.unwrap().unwrap();
    let statuses = [res1.0, res2.0];
    assert!(
        statuses.contains(&201) && statuses.contains(&202),
        "expected one 201 commit and one 202 pending conflict, got {statuses:?}"
    );

    let pending_conflicts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM edit_conflicts WHERE record_id = $1 AND state = 'pending'",
    )
    .bind(&record_id)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(pending_conflicts, 1);

    let candidates: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM conflict_candidates cc
         JOIN edit_conflicts ec ON ec.id = cc.conflict_id
         WHERE ec.record_id = $1 AND ec.state = 'pending'",
    )
    .bind(&record_id)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(candidates, 2);

    // Ensure non-conflicted GET still works cleanly.
    let conflicts_reply = c.get("/api/wikis/insight/conflicts").await;
    assert_eq!(conflicts_reply.status, 200);
    assert_eq!(conflicts_reply.body["items"].as_array().unwrap().len(), 1);
    let _ = json!({});
}
