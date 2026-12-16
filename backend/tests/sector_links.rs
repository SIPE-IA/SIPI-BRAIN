mod common;

use common::TestClient;
use serde_json::{Value, json};
use sipibrain::{
    models::{CompanyAction, CompanyPermissionInput, Role, SubjectKind, User},
    sectors,
    semantic_index::{
        DEFAULT_PROFILE_ID, LocalInferenceWorker, SemanticProfile, ensure_profile,
        index_all_pending,
    },
    semantic_ops::set_semantic_activation,
    semantic_search::SemanticRuntime,
    services,
};

const STOCK: &str = "The availability check reads warehouse stock and never reserves inventory units.";
const LOGIN: &str = "Passwords are hashed with Argon2 and the login session expires after one hour.";

fn user(id: &str) -> User {
    User { id: id.into(), username: id.into(), role: Role::Programmer }
}

/// "one" reads and writes company-a and company-b in `insight`; "two" only reads company-b.
async fn companies() -> TestClient {
    let c = TestClient::knowledge().await;
    sqlx::query("INSERT INTO company_compartments(id,wiki_id,company_id,display_name,created_at) VALUES('cc-a','insight','company-a','Acme','2026-12-10T00:00:00Z'),('cc-b','insight','company-b','Globex','2026-12-10T00:00:00Z')")
        .execute(&c.pool)
        .await
        .unwrap();
    services::designate_company_permission_manager(&c.pool, "two", "test").await.unwrap();
    for (subject, company, action) in [
        ("one", "company-a", CompanyAction::Read),
        ("one", "company-a", CompanyAction::Write),
        ("one", "company-b", CompanyAction::Read),
        ("one", "company-b", CompanyAction::Write),
        ("two", "company-b", CompanyAction::Read),
    ] {
        services::grant_company_permission(
            &c.pool,
            &user("two"),
            CompanyPermissionInput {
                subject_kind: SubjectKind::User,
                subject_id: subject.into(),
                wiki_id: "insight".into(),
                company_id: company.into(),
                project_id: None,
                action,
                purpose: None,
                expires_at: None,
            },
            1_796_000_000,
        )
        .await
        .unwrap();
    }
    ensure_profile(&c.pool, &SemanticProfile::default_candidate()).await.unwrap();
    c
}

/// A record that already shows in the sector overview.
async fn record(c: &mut TestClient, company: &str, body: &str) -> String {
    let reply = c
        .post(
            &format!("/api/wikis/insight/companies/{company}/records"),
            json!({"submission_id": uuid::Uuid::new_v4().to_string(), "kind": "note", "title": "Rule",
                   "body_markdown": body, "project_id": null, "client_id": null,
                   "epistemic_kind": "assumption", "source_ids": []}),
        )
        .await;
    assert_eq!(reply.status, 201, "{}", reply.body);
    let id = reply.body["record"]["id"].as_str().or(reply.body["id"].as_str()).unwrap().to_owned();
    let path = format!("/api/wikis/insight/records/{id}/sector");
    c.request("PUT", &path, json!({"sector_id": null}), Some(common::ORIGIN), true).await;
    id
}

async fn index(c: &TestClient) {
    index_all_pending(
        &c.pool,
        &LocalInferenceWorker::from_repo_root(),
        DEFAULT_PROFILE_ID,
        time::OffsetDateTime::now_utc().unix_timestamp(),
    )
    .await
    .unwrap();
}

async fn activate(c: &TestClient) {
    set_semantic_activation(&c.pool, &SemanticRuntime::default(), "admin", true, true, true)
        .await
        .unwrap();
}

async fn overview(c: &TestClient, who: &str) -> Value {
    let seen = sectors::overview(&c.pool, who, &SemanticRuntime::default()).await.unwrap();
    serde_json::to_value(seen).unwrap()
}

fn pairs(overview: &Value) -> Vec<[String; 2]> {
    overview["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|link| {
            let mut pair = [link["a"].as_str().unwrap().to_owned(), link["b"].as_str().unwrap().to_owned()];
            pair.sort();
            pair
        })
        .collect()
}

fn sorted(a: &str, b: &str) -> [String; 2] {
    let mut pair = [a.to_owned(), b.to_owned()];
    pair.sort();
    pair
}

async fn counts(c: &TestClient) -> (i64, i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM records), (SELECT count(*) FROM record_links), (SELECT count(*) FROM tech_dependency_edges)")
        .fetch_one(&c.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn only_similar_records_of_one_company_are_linked_and_only_for_readers() {
    let mut c = companies().await;
    let first = record(&mut c, "company-a", STOCK).await;
    let second = record(&mut c, "company-a", STOCK).await;
    record(&mut c, "company-a", LOGIN).await;
    // Identical text in another company must never be linked.
    record(&mut c, "company-b", STOCK).await;
    index(&c).await;
    activate(&c).await;

    let before = counts(&c).await;
    let all = overview(&c, "one").await;
    assert_eq!(all["links_status"], "ready");
    assert_eq!(pairs(&all), [sorted(&first, &second)]);
    assert!(all["links"][0]["score"].as_f64().unwrap() > 0.9);
    assert_eq!(counts(&c).await, before, "reading links writes nothing");

    let limited = overview(&c, "two").await;
    assert!(pairs(&limited).is_empty());
    assert!(!limited.to_string().contains(&first));

    // Revoking the permission removes the lines on the next read.
    sqlx::query("DELETE FROM company_permissions WHERE subject_id = 'one' AND company_id = 'company-a' AND action = 'read'")
        .execute(&c.pool)
        .await
        .unwrap();
    assert!(pairs(&overview(&c, "one").await).is_empty());
}

#[tokio::test]
async fn a_record_is_linked_only_to_its_closest_one() {
    let mut c = companies().await;
    let mut ids = Vec::new();
    for _ in 0..6 {
        ids.push(record(&mut c, "company-a", STOCK).await);
    }
    index(&c).await;
    activate(&c).await;
    let links = pairs(&overview(&c, "one").await);
    assert!(!links.is_empty());
    for id in &ids {
        assert!(links.iter().filter(|pair| pair.contains(id)).count() <= 1);
    }
}

#[tokio::test]
async fn withdrawn_and_conflicted_records_have_no_links() {
    let mut c = companies().await;
    let stock = record(&mut c, "company-a", STOCK).await;
    let stock_twin = record(&mut c, "company-a", STOCK).await;
    let login = record(&mut c, "company-a", LOGIN).await;
    let login_twin = record(&mut c, "company-a", LOGIN).await;
    index(&c).await;
    activate(&c).await;
    assert_eq!(pairs(&overview(&c, "one").await).len(), 2);

    sqlx::query("INSERT INTO record_withdrawals(record_id,withdrawn_by,withdrawn_at) VALUES($1,'one','2026-12-10T00:00:00Z')")
        .bind(&stock)
        .execute(&c.pool)
        .await
        .unwrap();
    let left = pairs(&overview(&c, "one").await);
    assert_eq!(left, [sorted(&login, &login_twin)]);
    assert!(!left[0].contains(&stock_twin));
    sqlx::query("UPDATE records SET state = 'conflicted' WHERE id = $1")
        .bind(&login)
        .execute(&c.pool)
        .await
        .unwrap();
    assert!(pairs(&overview(&c, "one").await).is_empty());
}

#[tokio::test]
async fn the_status_never_reveals_records_the_person_cannot_read() {
    let mut c = companies().await;
    let first = record(&mut c, "company-b", STOCK).await;
    index(&c).await;
    assert_eq!(overview(&c, "one").await["links_status"], "disabled");
    activate(&c).await;
    assert_eq!(overview(&c, "one").await["links_status"], "ready");

    // Saving works without the model; the new record waits for the indexer.
    let hidden = record(&mut c, "company-a", STOCK).await;
    let reader = overview(&c, "one").await;
    assert_eq!(reader["links_status"], "preparing");
    assert_eq!(reader["links_pending"], 1);
    assert!(pairs(&reader).is_empty());
    let outsider = overview(&c, "two").await;
    assert_eq!(outsider["links_status"], "disabled");
    assert_eq!(outsider["links_pending"], 0);
    assert!(!outsider.to_string().contains(&hidden));

    // After one indexer round the new record appears, but not across companies.
    let twin = record(&mut c, "company-b", STOCK).await;
    index(&c).await;
    let ready = overview(&c, "one").await;
    assert_eq!(ready["links_status"], "ready");
    assert_eq!(pairs(&ready), [sorted(&first, &twin)]);
}

#[tokio::test]
async fn a_new_revision_replaces_the_old_links() {
    let mut c = companies().await;
    record(&mut c, "company-a", STOCK).await;
    let edited = record(&mut c, "company-a", STOCK).await;
    index(&c).await;
    activate(&c).await;
    assert_eq!(pairs(&overview(&c, "one").await).len(), 1);

    sqlx::query(
        "WITH new AS (
            INSERT INTO revisions(id,record_id,parent_revision_id,body_markdown,author_id,created_at,epistemic_kind)
            SELECT $2, id, head_revision_id, $3, 'one', '2026-12-11T00:00:00Z', 'assumption' FROM records WHERE id = $1
            RETURNING id
         )
         UPDATE records SET head_revision_id = (SELECT id FROM new), generation = generation + 1 WHERE id = $1",
    )
    .bind(&edited)
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(LOGIN)
    .execute(&c.pool)
    .await
    .unwrap();
    // The sector assignment belongs to the new revision too.
    let path = format!("/api/wikis/insight/records/{edited}/sector");
    c.request("PUT", &path, json!({"sector_id": null}), Some(common::ORIGIN), true).await;
    index(&c).await;
    let after = overview(&c, "one").await;
    assert_eq!(after["links_status"], "ready");
    assert!(pairs(&after).is_empty());
}

#[tokio::test]
async fn a_hundred_records_open_in_under_three_seconds() {
    let mut c = companies().await;
    for n in 0..100 {
        record(&mut c, "company-a", if n % 2 == 0 { STOCK } else { LOGIN }).await;
    }
    index(&c).await;
    activate(&c).await;
    let started = std::time::Instant::now();
    let seen = overview(&c, "one").await;
    let took = started.elapsed();
    println!("SC-004: 100 records, {} links, {took:?}", pairs(&seen).len());
    assert_eq!(seen["links_status"], "ready");
    assert!(took.as_secs() < 3, "{took:?}");
}
