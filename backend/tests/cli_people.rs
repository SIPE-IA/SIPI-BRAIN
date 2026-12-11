#![cfg(feature = "spec001-exchange-contract")]
mod common;

use common::{ORIGIN, TestClient};
use serde_json::{Value, json};
use sipibrain::{
    models::{CompanyAction, CompanyPermissionInput, ContributionInput, Role, SubjectKind, User},
    services,
};

/// "one" writes and reads company-a and company-b; "two" only reads company-b.
/// Claude Code is available in Nexus and Codex was revoked there.
async fn companies() -> TestClient {
    let c = TestClient::knowledge().await;
    for sql in [
        "INSERT INTO clients(id,display_name) VALUES('client-a','Client A')",
        "INSERT INTO projects(id,name,client_id) VALUES('project-a','Project A','client-a')",
        "INSERT INTO company_compartments(id,wiki_id,company_id,display_name,created_at) VALUES('cc-a','insight','company-a','Acme','2026-12-10T00:00:00Z'),('cc-b','insight','company-b','Globex','2026-12-10T00:00:00Z')",
        "INSERT INTO agents(id,name,active,connection_type,nexus_status,source_origin) VALUES('claude-code','Claude Code',true,'cli','active','sipi_nexus'),('codex','Codex',true,'cli','revoked','sipi_nexus')",
    ] {
        sqlx::query(sql).execute(&c.pool).await.unwrap();
    }
    services::designate_company_permission_manager(&c.pool, "two", "test").await.unwrap();
    let manager = User { id: "two".into(), username: "two".into(), role: Role::Programmer };
    for (subject, company, action) in [
        ("one", "company-a", CompanyAction::Read),
        ("one", "company-a", CompanyAction::Write),
        ("one", "company-b", CompanyAction::Read),
        ("one", "company-b", CompanyAction::Write),
        ("two", "company-b", CompanyAction::Read),
    ] {
        services::grant_company_permission(
            &c.pool,
            &manager,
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
    for company in ["company-a", "company-b"] {
        services::set_receiving_compartment(&c.pool, "insight", company).await.unwrap();
    }
    c
}

/// What Nexus forwards when a CLI saves something.
async fn contribute(c: &TestClient, email: &str, tool: &str, company: &str, title: &str) -> bool {
    let key = format!("{:0>64}", uuid::Uuid::new_v4().simple().to_string());
    let input: ContributionInput = serde_json::from_value(json!({
        "idempotency_key": key, "author": tool, "person_email": email, "company_id": company,
        "client_id": "client-a", "project_id": "project-a", "purpose": "estimate",
        "kind": "note", "title": title, "text": format!("Synthetic text about {title}."),
        "contributed_at": "2026-12-11T10:00:00+00:00",
    }))
    .unwrap();
    services::save_contribution(&c.pool, input).await.is_ok()
}

async fn assign(admin: &mut TestClient, email: &str, user: Option<&str>) -> u16 {
    admin
        .request("PUT", "/api/cli-emails", json!({"email": email, "user_id": user}), Some(ORIGIN), true)
        .await
        .status
}

async fn people(c: &mut TestClient) -> Value {
    let reply = c.get("/api/cli-people").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body
}

fn names<'a>(list: &'a Value, field: &str) -> Vec<&'a str> {
    list.as_array().unwrap().iter().map(|item| item[field].as_str().unwrap()).collect()
}

#[tokio::test]
async fn an_unknown_email_waits_until_an_administrator_assigns_it() {
    let mut c = companies().await;
    let mut admin = c.fork("admin").await;

    assert!(!contribute(&c, "Vane@Example.test", "claude-code", "company-a", "Rejected").await);
    let waiting = people(&mut admin).await;
    assert_eq!(names(&waiting["unassigned"], "email"), ["vane@example.test"]);
    assert_eq!(waiting["people"], json!([]));
    assert!(names(&waiting["users"], "username").contains(&"one"));
    // Only administrators see emails and users.
    let other = people(&mut c).await;
    assert_eq!(other["unassigned"], json!([]));
    assert_eq!(other["users"], json!([]));

    assert_eq!(assign(&mut c, "vane@example.test", Some("one")).await, 403);
    assert_eq!(assign(&mut admin, "not-an-email", Some("one")).await, 400);
    assert_eq!(assign(&mut admin, "vane@example.test", Some("nobody")).await, 400);
    assert_eq!(assign(&mut admin, "VANE@example.test", Some("one")).await, 204);
    assert!(contribute(&c, "vane@example.test", "claude-code", "company-a", "Accepted").await);
    assert!(!contribute(&c, "vane@example.test", "codex", "company-x", "No such company").await);

    let seen = people(&mut admin).await;
    assert_eq!(seen["unassigned"], json!([]));
    assert_eq!(names(&seen["people"], "username"), ["one"]);
    assert_eq!(seen["people"][0]["emails"], json!(["vane@example.test"]));
    assert_eq!(names(&seen["people"][0]["tools"], "agent_id"), ["claude-code", "codex"]);
    assert_eq!(names(&seen["people"][0]["tools"], "status"), ["active", "revoked"]);
    assert_eq!(people(&mut c).await["people"][0]["emails"], json!([]));

    // Removing the association keeps what was already contributed under the person.
    assert_eq!(assign(&mut admin, "vane@example.test", None).await, 204);
    let after = people(&mut c).await;
    assert_eq!(after["people"][0]["companies"][0]["records"][0]["title"], "Accepted");
    // The tool is known from the contribution itself, even without an associated email.
    assert_eq!(names(&after["people"][0]["tools"], "name"), ["Claude Code"]);
    let history: i64 = sqlx::query_scalar("SELECT count(*) FROM person_email_assignments WHERE assigned_by = 'admin'")
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(history, 2);

    c.cookie.clear();
    assert_eq!(c.get("/api/cli-people").await.status, 401);
}

#[tokio::test]
async fn a_person_block_gathers_companies_the_reader_may_see() {
    let mut c = companies().await;
    let mut admin = c.fork("admin").await;
    assert_eq!(assign(&mut admin, "one@example.test", Some("one")).await, 204);
    assert!(contribute(&c, "one@example.test", "claude-code", "company-a", "Acme rule").await);
    assert!(contribute(&c, "one@example.test", "codex", "company-b", "Globex rule").await);
    assert!(contribute(&c, "one@example.test", "claude-code", "company-b", "Withdrawn rule").await);
    sqlx::query("INSERT INTO record_withdrawals(record_id,withdrawn_by,withdrawn_at) SELECT id,'one','2026-12-11T00:00:00Z' FROM records WHERE title='Withdrawn rule'")
        .execute(&c.pool)
        .await
        .unwrap();

    let own = people(&mut c).await;
    let companies = &own["people"][0]["companies"];
    assert_eq!(names(companies, "company_id"), ["company-a", "company-b"]);
    assert_eq!(companies[0]["records"][0]["tool"], "claude-code");
    assert_eq!(companies[1]["records"][0]["tool"], "codex");
    assert_eq!(companies[1]["records"].as_array().unwrap().len(), 1);

    // A colleague with permission on one company sees that one and nothing of the other.
    let mut two = c.fork("two").await;
    let limited = people(&mut two).await;
    assert_eq!(names(&limited["people"][0]["companies"], "company_id"), ["company-b"]);
    assert!(!limited.to_string().contains("Acme"));
    assert!(!limited.to_string().contains("company-a"));

    // A deactivated person keeps their context visible.
    sqlx::query("UPDATE users SET active = false WHERE id = 'one'").execute(&c.pool).await.unwrap();
    assert_eq!(people(&mut two).await["people"][0]["username"], "one");
}

#[tokio::test]
async fn ten_people_with_four_tools_open_in_under_three_seconds() {
    let c = companies().await;
    let mut admin = c.fork("admin").await;
    for n in 0..10 {
        sqlx::query("INSERT INTO users(id,username,password_hash,active,role) VALUES($1,$1,'x',true,'programmer')")
            .bind(format!("person-{n}"))
            .execute(&c.pool)
            .await
            .unwrap();
        let email = format!("person-{n}@example.test");
        assert_eq!(assign(&mut admin, &email, Some(&format!("person-{n}"))).await, 204);
        for tool in ["claude-code", "codex", "copilot", "opencode"] {
            sqlx::query("INSERT INTO cli_usages(email,agent_id,last_seen_at) VALUES($1,$2,'2026-12-11T00:00:00Z')")
                .bind(&email)
                .bind(tool)
                .execute(&c.pool)
                .await
                .unwrap();
        }
    }
    let started = std::time::Instant::now();
    let seen = people(&mut admin).await;
    println!("SC-001: {} blocks in {:?}", seen["people"].as_array().unwrap().len(), started.elapsed());
    assert_eq!(seen["people"].as_array().unwrap().len(), 10);
    assert!(started.elapsed().as_secs() < 3);
}
