mod common;

use common::{TestClient, fake_claude::FakeClaude};
use serde_json::{Value, json};
use sipibrain::{
    models::{CompanyAction, CompanyPermissionInput, Role, SubjectKind, User},
    relations::{candidates, review_next},
    sectors::{self, Classifier, Skips, Step},
    semantic_index::{
        DEFAULT_PROFILE_ID, LocalInferenceWorker, SemanticProfile, ensure_profile,
        index_all_pending,
    },
    semantic_ops::set_semantic_activation,
    semantic_search::SemanticRuntime,
    services,
};

const STOCK: &str = "The availability check reads warehouse stock and never reserves inventory units.";
const SECRET: &str = "The availability check reads warehouse stock. password=Sup3rSecretValue123!";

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

async fn ready(c: &TestClient) {
    index(c).await;
    set_semantic_activation(&c.pool, &SemanticRuntime::default(), "admin", true, true, true)
        .await
        .unwrap();
}

fn claude() -> (FakeClaude, Classifier) {
    let fake = FakeClaude::start();
    let model = Classifier::new(&fake.program, "test-model");
    (fake, model)
}

fn says_related(fake: &FakeClaude) {
    fake.prints(&json!({"related": true, "kind": "same_topic", "reason": "Ambos hablan del inventario."}).to_string(), false);
}

async fn review(c: &TestClient, model: &Classifier, skips: &mut Skips) -> Step {
    review_next(&c.pool, model, &SemanticRuntime::default(), skips).await.unwrap()
}

async fn overview(c: &TestClient, who: &str, model: Option<&Classifier>) -> Value {
    let seen = sectors::overview_with(&c.pool, who, &SemanticRuntime::default(), model).await.unwrap();
    serde_json::to_value(seen).unwrap()
}

async fn count(c: &TestClient, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&c.pool).await.unwrap()
}

const ROWS: &str = "SELECT count(*) FROM record_relations";

#[tokio::test]
async fn each_record_picks_at_most_five_neighbours_of_its_own_company() {
    let mut c = companies().await;
    let mut own = Vec::new();
    for _ in 0..7 {
        own.push(record(&mut c, "company-a", STOCK).await);
    }
    let other = record(&mut c, "company-b", STOCK).await;
    ready(&c).await;
    let mut conn = c.pool.acquire().await.unwrap();
    let pairs = candidates(&mut conn, DEFAULT_PROFILE_ID, None).await.unwrap();
    // All 21 pairs of 7 identical records would mean somebody picked 6.
    assert!(pairs.len() < 21, "{}", pairs.len());
    for id in &own {
        assert!(pairs.iter().filter(|p| &p.a == id || &p.b == id).count() >= 5);
    }
    assert!(pairs.iter().all(|p| p.a != other && p.b != other));
}

#[tokio::test]
async fn a_related_verdict_is_stored_and_shown_with_its_reason() {
    let mut c = companies().await;
    record(&mut c, "company-a", STOCK).await;
    record(&mut c, "company-a", STOCK).await;
    ready(&c).await;
    let (fake, model) = claude();
    says_related(&fake);
    let mut skips = Skips::default();
    assert_eq!(review(&c, &model, &mut skips).await, Step::Classified);
    assert!(fake.received().contains("warehouse stock"));
    assert_eq!(count(&c, "SELECT count(*) FROM record_relations WHERE related AND kind = 'same_topic' AND model = 'test-model' AND created_at <> ''").await, 1);

    let seen = overview(&c, "one", Some(&model)).await;
    assert_eq!(seen["relations_status"], "ready");
    assert_eq!(seen["relations_pending"], 0);
    assert_eq!(seen["links"].as_array().unwrap().len(), 1);
    assert_eq!(seen["links"][0]["confirmed"], true);
    assert_eq!(seen["links"][0]["kind"], "same_topic");
    assert_eq!(seen["links"][0]["reason"], "Ambos hablan del inventario.");
    // A reader without permission on the company receives nothing.
    assert!(overview(&c, "two", Some(&model)).await["links"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn an_unrelated_verdict_removes_the_line() {
    let mut c = companies().await;
    record(&mut c, "company-a", STOCK).await;
    record(&mut c, "company-a", STOCK).await;
    ready(&c).await;
    let (fake, model) = claude();
    fake.prints(&json!({"related": false}).to_string(), false);
    let before = overview(&c, "one", Some(&model)).await;
    assert_eq!(before["links"][0]["confirmed"], false);
    assert_eq!(before["relations_pending"], 1);

    assert_eq!(review(&c, &model, &mut Skips::default()).await, Step::Classified);
    assert_eq!(count(&c, "SELECT count(*) FROM record_relations WHERE NOT related AND kind IS NULL AND reason IS NULL").await, 1);
    assert!(overview(&c, "one", Some(&model)).await["links"].as_array().unwrap().is_empty());
    assert!(overview(&c, "one", None).await["links"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn bad_replies_store_nothing_and_a_long_reason_is_cut() {
    let mut c = companies().await;
    record(&mut c, "company-a", STOCK).await;
    record(&mut c, "company-a", STOCK).await;
    ready(&c).await;
    let (fake, model) = claude();
    for bad in [
        "not json".to_owned(),
        json!({"related": true, "kind": "cousins", "reason": "x"}).to_string(),
        json!({"related": true, "kind": "same_topic", "reason": " "}).to_string(),
        json!({"related": true, "kind": "same_topic", "reason": "password=Sup3rSecretValue123!"}).to_string(),
    ] {
        fake.prints(&bad, false);
        assert_eq!(review(&c, &model, &mut Skips::default()).await, Step::InvalidReply, "{bad}");
    }
    assert_eq!(count(&c, ROWS).await, 0);
    fake.prints(&json!({"related": true, "kind": "depends_on", "reason": "á".repeat(400)}).to_string(), false);
    assert_eq!(review(&c, &model, &mut Skips::default()).await, Step::Classified);
    assert_eq!(count(&c, "SELECT length(reason)::bigint FROM record_relations").await, 300);
}

#[tokio::test]
async fn a_pair_with_a_possible_secret_is_never_sent_nor_counted() {
    let mut c = companies().await;
    record(&mut c, "company-a", STOCK).await;
    record(&mut c, "company-a", STOCK).await;
    record(&mut c, "company-b", SECRET).await;
    record(&mut c, "company-b", SECRET).await;
    ready(&c).await;
    let (fake, model) = claude();
    says_related(&fake);
    let mut skips = Skips::default();
    // The secret pair is newer, so it comes first and must be stepped over.
    assert_eq!(review(&c, &model, &mut skips).await, Step::Classified);
    assert!(!fake.received().contains("Sup3rSecret"));
    assert_eq!(review(&c, &model, &mut skips).await, Step::Idle);
    assert_eq!(count(&c, ROWS).await, 1);
    let seen = overview(&c, "one", Some(&model)).await;
    assert_eq!(seen["relations_pending"], 0);
    assert_eq!(seen["links"].as_array().unwrap().iter().filter(|l| l["confirmed"] == false).count(), 1);
}

#[tokio::test]
async fn a_reviewed_pair_is_not_asked_again_until_a_record_changes() {
    let mut c = companies().await;
    record(&mut c, "company-a", STOCK).await;
    let edited = record(&mut c, "company-a", STOCK).await;
    ready(&c).await;
    let (fake, model) = claude();
    says_related(&fake);
    let mut skips = Skips::default();
    assert_eq!(review(&c, &model, &mut skips).await, Step::Classified);
    // Any further call would fail, so Idle proves there was none, also after a "restart".
    fake.prints("Not logged in", true);
    assert_eq!(review(&c, &model, &mut Skips::default()).await, Step::Idle);

    // A new record: only its two pairs are asked.
    let third = record(&mut c, "company-a", STOCK).await;
    index(&c).await;
    says_related(&fake);
    assert_eq!(review(&c, &model, &mut skips).await, Step::Classified);
    assert_eq!(review(&c, &model, &mut skips).await, Step::Classified);
    assert_eq!(review(&c, &model, &mut skips).await, Step::Idle);
    assert_eq!(count(&c, ROWS).await, 3);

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
    .bind(format!("{STOCK} Updated."))
    .execute(&c.pool)
    .await
    .unwrap();
    index(&c).await;
    assert_eq!(review(&c, &model, &mut skips).await, Step::Classified);

    // Withdrawn records are neither asked nor shown.
    sqlx::query("INSERT INTO record_withdrawals(record_id,withdrawn_by,withdrawn_at) VALUES($1,'one','2026-12-11T00:00:00Z')")
        .bind(&third)
        .execute(&c.pool)
        .await
        .unwrap();
    while review(&c, &model, &mut skips).await == Step::Classified {}
    assert!(!overview(&c, "one", Some(&model)).await["links"].to_string().contains(&third));
}

#[tokio::test]
async fn a_pair_that_keeps_failing_is_skipped_and_the_rest_go_on() {
    let mut c = companies().await;
    record(&mut c, "company-b", STOCK).await;
    record(&mut c, "company-b", STOCK).await;
    record(&mut c, "company-a", STOCK).await;
    record(&mut c, "company-a", STOCK).await;
    ready(&c).await;
    let (fake, model) = claude();
    let mut skips = Skips::default();

    // A binary that cannot start counts against no pair.
    let missing = Classifier::new("no-such-claude-program", "test-model");
    for _ in 0..4 {
        assert_eq!(review(&c, &missing, &mut skips).await, Step::Unreachable);
    }
    // The CLI answers with an error for the newest pair.
    fake.prints("Prompt rejected", true);
    for _ in 0..3 {
        assert_eq!(review(&c, &model, &mut skips).await, Step::Rejected);
    }
    says_related(&fake);
    assert_eq!(review(&c, &model, &mut skips).await, Step::Classified);
    assert_eq!(review(&c, &model, &mut skips).await, Step::Idle);
    // It was the older pair that got through.
    assert_eq!(count(&c, "SELECT count(*) FROM record_relations x JOIN records r ON r.id = x.record_a WHERE r.company_id = 'company-b'").await, 1);
}

#[tokio::test]
async fn without_the_model_confirmed_lines_stay_and_the_rest_are_unconfirmed() {
    let mut c = companies().await;
    record(&mut c, "company-a", STOCK).await;
    record(&mut c, "company-a", STOCK).await;
    ready(&c).await;
    let (fake, model) = claude();
    says_related(&fake);
    let off = overview(&c, "one", None).await;
    assert_eq!(off["relations_status"], "disabled");
    assert_eq!(off["links"][0]["confirmed"], false);
    assert_eq!(off["relations_pending"], 1);
    let missing = Classifier::new("no-such-claude-program", "test-model");
    assert_eq!(overview(&c, "one", Some(&missing)).await["relations_status"], "unavailable");

    assert_eq!(review(&c, &model, &mut Skips::default()).await, Step::Classified);
    // A new record that is still waiting for its vector must not hide confirmed lines.
    record(&mut c, "company-a", STOCK).await;
    let preparing = overview(&c, "one", None).await;
    assert_eq!(preparing["links_status"], "preparing");
    assert_eq!(preparing["links"].as_array().unwrap().len(), 1);
    assert_eq!(preparing["links"][0]["confirmed"], true);
}
