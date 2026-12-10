mod common;

use common::TestClient;
use serde_json::{Value, json};
use sipibrain::{
    models::{CompanyAction, CompanyPermissionInput, Role, SubjectKind, User},
    sectors::{Classifier, Skips, Step, classify_next},
    services,
};
use std::{path::PathBuf, sync::Arc};

/// Stand-in for the Claude CLI: a script that records its arguments and prints `reply.json`.
#[derive(Clone)]
struct Model {
    dir: PathBuf,
    classifier: Arc<Classifier>,
}

impl Model {
    async fn start() -> Self {
        let dir = std::env::temp_dir().join(format!("fake-claude-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        #[cfg(windows)]
        let (name, script) = (
            "claude.cmd",
            "@echo off\r\necho %* > \"%~dp0args.txt\"\r\nfindstr \"^\" > \"%~dp0input.txt\"\r\ntype \"%~dp0reply.json\"\r\n",
        );
        #[cfg(not(windows))]
        let (name, script) = (
            "claude",
            "#!/bin/sh\nd=$(dirname \"$0\")\necho \"$@\" > \"$d/args.txt\"\ncat > \"$d/input.txt\"\ncat \"$d/reply.json\"\n",
        );
        let program = dir.join(name);
        std::fs::write(&program, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let classifier = Arc::new(Classifier::new(program.to_str().unwrap(), "test-model"));
        Self { dir, classifier }
    }

    fn prints(&self, result: &str, is_error: bool) {
        let reply = json!({"is_error": is_error, "result": result}).to_string();
        std::fs::write(self.dir.join("reply.json"), reply).unwrap();
    }

    fn answers(&self, sector: &str) {
        self.prints(&json!({"sector": sector}).to_string(), false);
    }

    /// Any call from now on fails, so a success proves the model was not asked.
    fn signs_out(&self) {
        self.prints("Not logged in", true);
    }

    fn received(&self) -> String {
        String::from_utf8_lossy(&std::fs::read(self.dir.join("input.txt")).unwrap()).into_owned()
    }

    async fn classify(&self, c: &TestClient, skips: &mut Skips) -> Step {
        classify_next(&c.pool, &self.classifier, skips).await.unwrap()
    }
}

fn user(id: &str) -> User {
    User {
        id: id.into(),
        username: id.into(),
        role: Role::Programmer,
    }
}

/// "one" reads and writes company-a and company-b in the `insight` wiki; "two" only reads company-b.
async fn companies() -> TestClient {
    let c = TestClient::knowledge().await;
    for sql in [
        "INSERT INTO clients(id,display_name) VALUES('client-a','Zentrix')",
        "INSERT INTO company_compartments(id,wiki_id,company_id,display_name,created_at) VALUES('cc-a','insight','company-a','Acme','2026-12-10T00:00:00Z'),('cc-b','insight','company-b','Globex','2026-12-10T00:00:00Z')",
    ] {
        sqlx::query(sql).execute(&c.pool).await.unwrap();
    }
    services::designate_company_permission_manager(&c.pool, "two", "test")
        .await
        .unwrap();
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
    c
}

async fn company_record(c: &mut TestClient, company: &str, title: &str) -> String {
    let reply = c
        .post(
            &format!("/api/wikis/insight/companies/{company}/records"),
            json!({"submission_id": uuid::Uuid::new_v4().to_string(), "kind": "note", "title": title,
                   "body_markdown": "Synthetic body", "project_id": null, "client_id": null,
                   "epistemic_kind": "assumption", "source_ids": []}),
        )
        .await;
    assert_eq!(reply.status, 201, "{}", reply.body);
    reply.body["record"]["id"]
        .as_str()
        .or(reply.body["id"].as_str())
        .unwrap_or_else(|| panic!("no record id in {}", reply.body))
        .to_owned()
}

/// A new revision, as an edit would leave it.
async fn edit(c: &TestClient, record: &str) {
    sqlx::query(
        "WITH new AS (
            INSERT INTO revisions(id,record_id,parent_revision_id,body_markdown,author_id,created_at,epistemic_kind)
            SELECT $2, id, head_revision_id, 'Edited body', 'one', '2026-12-11T00:00:00Z', 'assumption' FROM records WHERE id = $1
            RETURNING id
         )
         UPDATE records SET head_revision_id = (SELECT id FROM new), generation = generation + 1 WHERE id = $1",
    )
    .bind(record)
    .bind(uuid::Uuid::new_v4().to_string())
    .execute(&c.pool)
    .await
    .unwrap();
}

/// Name of the current sector, `None` when unclassified.
async fn current(c: &TestClient, record: &str) -> (Option<String>, String) {
    sqlx::query_as(
        "SELECT s.name, a.source FROM record_sector_assignments a
         LEFT JOIN sectors s ON s.id = a.sector_id WHERE a.record_id = $1 ORDER BY a.id DESC LIMIT 1",
    )
    .bind(record)
    .fetch_one(&c.pool)
    .await
    .unwrap()
}

async fn count(c: &TestClient, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&c.pool).await.unwrap()
}

#[tokio::test]
async fn a_company_record_gets_the_sector_the_model_answers() {
    let mut c = companies().await;
    let model = Model::start().await;
    let record = company_record(&mut c, "company-a", "Medical orders").await;
    c.record("Personal note without company", vec![]).await;
    let before = c.business_snapshot().await;
    let mut skips = Skips::default();
    model.answers("salud");
    assert_eq!(model.classify(&c, &mut skips).await, Step::Classified);
    assert_eq!(current(&c, &record).await, (Some("Salud".into()), "auto".into()));
    assert_eq!(model.classify(&c, &mut skips).await, Step::Idle);
    assert_eq!(c.business_snapshot().await, before);
}

#[tokio::test]
async fn an_unclear_company_is_asked_again_and_then_all_its_records_move() {
    let mut c = companies().await;
    let model = Model::start().await;
    let mut skips = Skips::default();

    let unclear = company_record(&mut c, "company-a", "Branch names").await;
    model.answers("Sin clasificar");
    model.classify(&c, &mut skips).await;
    assert_eq!(current(&c, &unclear).await.0, None);
    assert_eq!(count(&c, "SELECT count(*) FROM company_sectors").await, 0);
    assert_eq!(model.classify(&c, &mut skips).await, Step::Idle);

    let trucks = company_record(&mut c, "company-a", "Truck routes").await;
    model.answers("Logística");
    model.classify(&c, &mut skips).await;
    assert_eq!(current(&c, &trucks).await.0.as_deref(), Some("Logística"));
    assert_eq!(current(&c, &unclear).await.0.as_deref(), Some("Logística"));
    assert_eq!(count(&c, "SELECT count(*) FROM sectors WHERE created_by_system").await, 1);

    let other = company_record(&mut c, "company-b", "More routes").await;
    model.answers("LOGÍSTICA");
    model.classify(&c, &mut skips).await;
    assert_eq!(current(&c, &other).await.0.as_deref(), Some("Logística"));
    assert_eq!(count(&c, "SELECT count(*) FROM sectors").await, 6);
}

#[tokio::test]
async fn all_records_of_a_company_share_its_sector() {
    let mut c = companies().await;
    let model = Model::start().await;
    let mut skips = Skips::default();
    let orders = company_record(&mut c, "company-a", "Medical orders").await;
    let stock = company_record(&mut c, "company-a", "Warehouse stock").await;
    let manual = company_record(&mut c, "company-a", "Chosen by hand").await;
    let path = format!("/api/wikis/insight/records/{manual}/sector");
    c.request("PUT", &path, json!({"sector_id": "comercio"}), Some(common::ORIGIN), true).await;
    company_record(&mut c, "company-b", "Bank secret").await;

    model.answers("Salud");
    assert_eq!(model.classify(&c, &mut skips).await, Step::Classified);
    let sent = model.received();
    assert!(sent.contains("Acme") && sent.contains("Medical orders") && sent.contains("Warehouse stock"), "{sent}");
    assert!(!sent.contains("Bank secret") && !sent.contains("Globex"), "{sent}");
    assert_eq!(current(&c, &orders).await.0.as_deref(), Some("Salud"));
    assert_eq!(current(&c, &stock).await.0.as_deref(), Some("Salud"));
    assert_eq!(current(&c, &manual).await, (Some("Comercio".into()), "manual".into()));

    model.answers("Banca y finanzas");
    model.classify(&c, &mut skips).await;
    let later = company_record(&mut c, "company-a", "Git rules").await;
    model.signs_out();
    assert_eq!(model.classify(&c, &mut skips).await, Step::Classified);
    assert_eq!(current(&c, &later).await.0.as_deref(), Some("Salud"));
}

#[tokio::test]
async fn a_record_classified_by_its_own_text_is_redone_once() {
    let mut c = companies().await;
    let model = Model::start().await;
    let mut skips = Skips::default();
    let record = company_record(&mut c, "company-a", "Inventory").await;
    sqlx::query(
        "INSERT INTO record_sector_assignments(record_id,revision_id,sector_id,source,assigned_by,assigned_at)
         SELECT id, head_revision_id, 'comercio', 'auto', 'haiku', '2026-12-10T00:00:00Z' FROM records WHERE id = $1",
    )
    .bind(&record)
    .execute(&c.pool)
    .await
    .unwrap();
    model.answers("Salud");
    assert_eq!(model.classify(&c, &mut skips).await, Step::Classified);
    assert_eq!(model.classify(&c, &mut skips).await, Step::Idle);
    assert_eq!(current(&c, &record).await.0.as_deref(), Some("Salud"));
    assert_eq!(count(&c, "SELECT count(*) FROM record_sector_assignments").await, 2);
}

#[tokio::test]
async fn a_sector_name_never_reveals_a_client_or_company() {
    let mut c = companies().await;
    let model = Model::start().await;
    let mut skips = Skips::default();
    for name in ["Ventas Acme", "Portal Zentrix", "Globex", "Retail 2000", "ab"] {
        let record = company_record(&mut c, "company-a", name).await;
        model.answers(name);
        assert_eq!(model.classify(&c, &mut skips).await, Step::Classified);
        assert_eq!(current(&c, &record).await.0, None, "{name}");
    }
    assert_eq!(count(&c, "SELECT count(*) FROM sectors").await, 5);
}

#[tokio::test]
async fn a_failing_model_writes_nothing_and_does_not_block_the_queue() {
    let mut c = companies().await;
    let model = Model::start().await;
    let mut skips = Skips::default();
    company_record(&mut c, "company-a", "First").await;

    let missing = Classifier::new("no-such-claude-program", "test-model");
    assert_eq!(classify_next(&c.pool, &missing, &mut skips).await.unwrap(), Step::Unreachable);
    // Signed out or over the usage limit: the CLI answers, but with an error.
    model.prints("Not logged in", true);
    for _ in 0..4 {
        assert_eq!(model.classify(&c, &mut skips).await, Step::Unreachable);
    }
    model.prints("not json", false);
    for _ in 0..3 {
        assert_eq!(model.classify(&c, &mut skips).await, Step::InvalidReply);
    }
    assert_eq!(model.classify(&c, &mut skips).await, Step::Idle);
    assert_eq!(count(&c, "SELECT count(*) FROM record_sector_assignments").await, 0);

    let second = company_record(&mut c, "company-a", "Second").await;
    model.answers("Comercio");
    assert_eq!(model.classify(&c, &mut skips).await, Step::Classified);
    assert_eq!(current(&c, &second).await.0.as_deref(), Some("Comercio"));
}

#[tokio::test]
async fn a_withdrawn_record_is_not_classified() {
    let mut c = companies().await;
    let model = Model::start().await;
    let record = company_record(&mut c, "company-a", "Old").await;
    sqlx::query("INSERT INTO record_withdrawals(record_id,withdrawn_by,withdrawn_at) VALUES($1,'one','2026-12-10T00:00:00Z')")
        .bind(&record)
        .execute(&c.pool)
        .await
        .unwrap();
    model.answers("Salud");
    assert_eq!(model.classify(&c, &mut Skips::default()).await, Step::Idle);
}

#[tokio::test]
async fn the_cli_runs_without_tools_and_may_fence_its_answer() {
    let mut c = companies().await;
    let model = Model::start().await;
    let record = company_record(&mut c, "company-a", "Medical orders").await;
    model.prints("```json\n{\"sector\": \"Salud\"}\n```", false);
    assert_eq!(model.classify(&c, &mut Skips::default()).await, Step::Classified);
    assert_eq!(current(&c, &record).await.0.as_deref(), Some("Salud"));
    let args = std::fs::read_to_string(model.dir.join("args.txt")).unwrap();
    for flag in ["--tools", "--strict-mcp-config", "--setting-sources", "--no-session-persistence", "test-model"] {
        assert!(args.contains(flag), "{flag} missing in {args}");
    }
}

fn groups(body: &Value) -> Vec<(String, i64)> {
    let mut groups: Vec<(String, i64)> = body["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            (
                g["sector"]["name"].as_str().unwrap_or("-").to_owned(),
                g["count"].as_i64().unwrap(),
            )
        })
        .collect();
    groups.sort();
    groups
}

#[tokio::test]
async fn groups_only_show_what_the_person_can_read() {
    let mut c = companies().await;
    let model = Model::start().await;
    let mut skips = Skips::default();
    company_record(&mut c, "company-a", "Medical").await;
    model.answers("Salud");
    model.classify(&c, &mut skips).await;
    company_record(&mut c, "company-b", "Bank").await;
    model.answers("Banca y finanzas");
    model.classify(&c, &mut skips).await;
    let unclear = company_record(&mut c, "company-b", "Unclear").await;
    model.classify(&c, &mut skips).await;
    let path = format!("/api/wikis/insight/records/{unclear}/sector");
    c.request("PUT", &path, json!({"sector_id": null}), Some(common::ORIGIN), true).await;
    company_record(&mut c, "company-a", "Waiting").await;

    let all = c.get("/api/sectors").await;
    assert_eq!(all.status, 200, "{}", all.body);
    assert_eq!(all.body["classifier"], "disabled");
    assert_eq!(all.body["pending"], 1);
    assert_eq!(
        groups(&all.body),
        [("-".into(), 1), ("Banca y finanzas".into(), 1), ("Salud".into(), 1)]
    );
    assert_eq!(all.body["sectors"].as_array().unwrap().len(), 5);

    let mut two = c.fork("two").await;
    let limited = two.get("/api/sectors").await;
    assert_eq!(limited.body["pending"], 0);
    assert_eq!(groups(&limited.body), [("-".into(), 1), ("Banca y finanzas".into(), 1)]);
    assert!(!limited.body.to_string().contains("Medical"));

    c.cookie.clear();
    assert_eq!(c.get("/api/sectors").await.status, 401);
}

#[tokio::test]
async fn a_person_with_write_permission_corrects_the_sector_and_it_stays() {
    let mut c = companies().await;
    let model = Model::start().await;
    let mut skips = Skips::default();
    let record = company_record(&mut c, "company-b", "Insurance").await;
    model.answers("Salud");
    model.classify(&c, &mut skips).await;
    edit(&c, &record).await;
    assert_eq!(model.classify(&c, &mut skips).await, Step::Classified, "an edit is classified again");
    let path = format!("/api/wikis/insight/records/{record}/sector");

    let mut two = c.fork("two").await;
    let denied = two.request("PUT", &path, json!({"sector_id": "banca"}), Some(common::ORIGIN), true).await;
    assert_eq!(denied.status, 404, "{}", denied.body);

    let bad = c.request("PUT", &path, json!({"sector_id": "nope"}), Some(common::ORIGIN), true).await;
    assert_eq!(bad.status, 400);
    let saved = c.request("PUT", &path, json!({"sector_id": "banca"}), Some(common::ORIGIN), true).await;
    assert_eq!(saved.status, 204, "{}", saved.body);
    assert_eq!(current(&c, &record).await, (Some("Banca y finanzas".into()), "manual".into()));
    edit(&c, &record).await;
    assert_eq!(model.classify(&c, &mut skips).await, Step::Idle, "a manual choice wins");

    let cleared = c.request("PUT", &path, json!({"sector_id": null}), Some(common::ORIGIN), true).await;
    assert_eq!(cleared.status, 204);
    assert_eq!(current(&c, &record).await, (None, "manual".into()));
}

#[tokio::test]
async fn an_administrator_creates_renames_and_merges_sectors() {
    let mut c = companies().await;
    let model = Model::start().await;
    let mut skips = Skips::default();
    let record = company_record(&mut c, "company-a", "Clinic").await;
    model.answers("Médico");
    model.classify(&c, &mut skips).await;
    let created: String = sqlx::query_scalar("SELECT id FROM sectors WHERE name = 'Médico'")
        .fetch_one(&c.pool)
        .await
        .unwrap();

    assert_eq!(c.post("/api/admin/sectors", json!({"name": "Educación"})).await.status, 403);
    let mut admin = c.fork("admin").await;
    assert_eq!(admin.post("/api/admin/sectors", json!({"name": "Educación"})).await.status, 201);
    assert_eq!(admin.post("/api/admin/sectors", json!({"name": "educación"})).await.status, 409);
    assert_eq!(admin.post("/api/admin/sectors", json!({"name": "Acme"})).await.status, 400);

    let renamed = admin
        .request("PUT", &format!("/api/admin/sectors/{created}"), json!({"name": "Servicios médicos"}), Some(common::ORIGIN), true)
        .await;
    assert_eq!(renamed.status, 204, "{}", renamed.body);

    let merged = admin
        .post(&format!("/api/admin/sectors/{created}/merge"), json!({"into": "salud"}))
        .await;
    assert_eq!(merged.status, 204, "{}", merged.body);
    assert_eq!(current(&c, &record).await, (Some("Salud".into()), "auto".into()));

    // The company follows the merge, without asking the model again.
    let next = company_record(&mut c, "company-a", "Another clinic").await;
    model.signs_out();
    assert_eq!(model.classify(&c, &mut skips).await, Step::Classified);
    assert_eq!(current(&c, &next).await.0.as_deref(), Some("Salud"));

    // A model that still uses the old name lands in the destination.
    let other = company_record(&mut c, "company-b", "Hospital").await;
    model.answers("Servicios médicos");
    model.classify(&c, &mut skips).await;
    assert_eq!(current(&c, &other).await.0.as_deref(), Some("Salud"));
}

#[tokio::test]
async fn an_administrator_changes_the_sector_of_a_company() {
    let mut c = companies().await;
    let model = Model::start().await;
    let mut skips = Skips::default();
    let record = company_record(&mut c, "company-a", "Orders").await;
    let manual = company_record(&mut c, "company-a", "Chosen by hand").await;
    model.answers("Comercio");
    model.classify(&c, &mut skips).await;
    let path = format!("/api/wikis/insight/records/{manual}/sector");
    c.request("PUT", &path, json!({"sector_id": "banca"}), Some(common::ORIGIN), true).await;

    let company = "/api/admin/wikis/insight/companies/company-a/sector";
    let denied = c.request("PUT", company, json!({"sector_id": "salud"}), Some(common::ORIGIN), true).await;
    assert_eq!(denied.status, 403, "{}", denied.body);
    let mut admin = c.fork("admin").await;
    let unknown = admin
        .request("PUT", "/api/admin/wikis/insight/companies/nobody/sector", json!({"sector_id": "salud"}), Some(common::ORIGIN), true)
        .await;
    assert_eq!(unknown.status, 404, "{}", unknown.body);
    let bad = admin.request("PUT", company, json!({"sector_id": "nope"}), Some(common::ORIGIN), true).await;
    assert_eq!(bad.status, 400);
    let saved = admin.request("PUT", company, json!({"sector_id": "salud"}), Some(common::ORIGIN), true).await;
    assert_eq!(saved.status, 204, "{}", saved.body);
    assert_eq!(current(&c, &record).await, (Some("Salud".into()), "auto".into()));
    assert_eq!(current(&c, &manual).await, (Some("Banca y finanzas".into()), "manual".into()));

    let later = company_record(&mut c, "company-a", "Later").await;
    model.signs_out();
    assert_eq!(model.classify(&c, &mut skips).await, Step::Classified);
    assert_eq!(current(&c, &later).await.0.as_deref(), Some("Salud"));
}
