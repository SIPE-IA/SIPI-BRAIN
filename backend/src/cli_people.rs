//! Spec 013: one block per person for the CLIs registered in SIPI Nexus.
//! A person is recognised by the email the CLI declares; nothing proves it.

use crate::{
    access, db,
    models::{ApiError, ErrorCode},
};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use std::collections::{BTreeMap, HashMap};

#[derive(Serialize)]
pub struct Tool {
    pub agent_id: String,
    pub name: String,
    /// Status in the SIPI Nexus registry.
    pub status: String,
    pub last_seen_at: String,
}

#[derive(Serialize)]
pub struct PersonRecord {
    pub record_id: String,
    pub title: String,
    pub tool: String,
    pub received_at: String,
}

#[derive(Serialize)]
pub struct PersonCompany {
    pub wiki_id: String,
    pub company_id: String,
    pub records: Vec<PersonRecord>,
}

#[derive(Serialize)]
pub struct Person {
    pub user_id: String,
    pub username: String,
    pub emails: Vec<String>,
    pub tools: Vec<Tool>,
    pub companies: Vec<PersonCompany>,
}

#[derive(Serialize)]
pub struct Unassigned {
    pub email: String,
    pub tools: Vec<String>,
    pub last_seen_at: String,
}

#[derive(Serialize)]
pub struct Account {
    pub id: String,
    pub username: String,
}

#[derive(Serialize)]
pub struct CliPeople {
    pub people: Vec<Person>,
    pub unassigned: Vec<Unassigned>,
    pub users: Vec<Account>,
}

/// Lowercased email, or `None` when it is not one.
pub fn normalize_email(value: &str) -> Option<String> {
    let email = value.trim().to_lowercase();
    let (name, domain) = email.split_once('@')?;
    let plain = !name.is_empty()
        && !domain.is_empty()
        && !domain.contains('@')
        && email.len() <= 254
        && !email.chars().any(|c| c.is_whitespace() || c.is_control());
    plain.then_some(email)
}

pub async fn record_usage(conn: &mut PgConnection, email: &str, agent_id: &str) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO cli_usages(email,agent_id,last_seen_at) VALUES($1,$2,$3)
         ON CONFLICT (email,agent_id) DO UPDATE SET last_seen_at = EXCLUDED.last_seen_at",
    )
    .bind(email)
    .bind(agent_id)
    .bind(db::now())
    .execute(conn)
    .await?;
    Ok(())
}

/// The active user an email currently belongs to.
pub async fn user_for_email(conn: &mut PgConnection, email: &str) -> Result<Option<String>, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT u.id FROM (SELECT user_id FROM person_email_assignments WHERE email = $1 ORDER BY id DESC LIMIT 1) a
         JOIN users u ON u.id = a.user_id AND u.active = true",
    )
    .bind(email)
    .fetch_optional(conn)
    .await?)
}

/// Administrator only. `user_id: None` removes the association; past contributions keep their author.
pub async fn assign_email(
    pool: &PgPool,
    admin_id: &str,
    email: &str,
    user_id: Option<String>,
) -> Result<(), ApiError> {
    let email = normalize_email(email).ok_or(ApiError(ErrorCode::InvalidInput))?;
    let admin = admin_id.to_owned();
    db::write(pool, move |conn| {
        let (admin, email, user) = (admin.clone(), email.clone(), user_id.clone());
        Box::pin(async move {
            access::admin_on(conn, &admin).await?;
            if let Some(user) = &user {
                let active: bool =
                    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND active = true)")
                        .bind(user)
                        .fetch_one(&mut *conn)
                        .await?;
                if !active {
                    return Err(ApiError(ErrorCode::InvalidInput));
                }
            }
            sqlx::query("INSERT INTO person_email_assignments(email,user_id,assigned_by,assigned_at) VALUES($1,$2,$3,$4)")
                .bind(&email)
                .bind(&user)
                .bind(&admin)
                .bind(db::now())
                .execute(conn)
                .await?;
            Ok(())
        })
    })
    .await
}

/// People who use a CLI and, per company the reader may see, what they contributed.
pub async fn overview(pool: &PgPool, reader_id: &str, is_admin: bool) -> Result<CliPeople, ApiError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;

    let owners: HashMap<String, Option<String>> = sqlx::query_as::<_, (String, Option<String>)>(
        "SELECT DISTINCT ON (email) email, user_id FROM person_email_assignments ORDER BY email, id DESC",
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();

    let wikis: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT wiki_id FROM records WHERE company_id IS NOT NULL")
            .fetch_all(&mut *tx)
            .await?;
    let mut readable = Vec::new();
    for wiki in wikis {
        match access::wiki_access_on(&mut tx, reader_id, &wiki, false).await {
            Ok(()) => readable.push(wiki),
            Err(ApiError(ErrorCode::NotFound | ErrorCode::Forbidden)) => {}
            Err(error) => return Err(error),
        }
    }
    type Contribution = (String, String, String, String, String, String, String);
    let contributions: Vec<Contribution> = sqlx::query_as(
        "SELECT DISTINCT ON (r.id) s.contributor_id, r.wiki_id, r.company_id, r.id, r.title, s.origin_ref, s.received_at
         FROM original_sources s
         JOIN source_references x ON x.source_id = s.id
         JOIN revisions v ON v.id = x.revision_id
         JOIN records r ON r.id = v.record_id
         WHERE s.origin_kind = 'nexus_cli' AND r.company_id IS NOT NULL AND r.wiki_id = ANY($1)
           AND NOT EXISTS (SELECT 1 FROM record_withdrawals w WHERE w.record_id = r.id)
           AND EXISTS (SELECT 1 FROM company_permissions p
                       WHERE p.subject_kind = 'user' AND p.subject_id = $2 AND p.wiki_id = r.wiki_id
                         AND p.company_id = r.company_id AND p.action = 'read' AND p.revoked_at IS NULL
                         AND (p.expires_at IS NULL OR p.expires_at > $3)
                         AND (p.project_id IS NULL OR p.project_id = r.project_id))
         ORDER BY r.id, s.received_at",
    )
    .bind(&readable)
    .bind(reader_id)
    .bind(time::OffsetDateTime::now_utc().unix_timestamp())
    .fetch_all(&mut *tx)
    .await?;

    type Usage = (String, String, String, String, String);
    let usages: Vec<Usage> = sqlx::query_as(
        "SELECT u.email, u.agent_id, COALESCE(g.name, u.agent_id), COALESCE(g.nexus_status, 'absent'), u.last_seen_at
         FROM cli_usages u LEFT JOIN agents g ON g.id = u.agent_id
         ORDER BY u.agent_id, u.last_seen_at",
    )
    .fetch_all(&mut *tx)
    .await?;
    let accounts: Vec<(String, String, bool)> =
        sqlx::query_as("SELECT id, username, active FROM users ORDER BY username")
            .fetch_all(&mut *tx)
            .await?;
    let registry: HashMap<String, (String, String)> =
        sqlx::query_as::<_, (String, String, String)>("SELECT id, name, nexus_status FROM agents")
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .map(|(id, name, status)| (id, (name, status)))
            .collect();
    tx.commit().await?;

    // user -> (emails, tools by id, records by company)
    #[derive(Default)]
    struct Block {
        emails: Vec<String>,
        tools: BTreeMap<String, Tool>,
        companies: BTreeMap<(String, String), Vec<PersonRecord>>,
    }
    let mut blocks: HashMap<String, Block> = HashMap::new();
    for (email, user) in &owners {
        if let Some(user) = user {
            blocks.entry(user.clone()).or_default().emails.push(email.clone());
        }
    }
    let mut waiting: BTreeMap<String, Unassigned> = BTreeMap::new();
    for (email, agent_id, name, status, last_seen_at) in usages {
        match owners.get(&email).cloned().flatten() {
            // Rows come oldest first, so the newest use of a tool wins.
            Some(user) => {
                blocks.entry(user).or_default().tools.insert(
                    agent_id.clone(),
                    Tool { agent_id, name, status, last_seen_at },
                );
            }
            None => {
                let entry = waiting.entry(email.clone()).or_insert_with(|| Unassigned {
                    email,
                    tools: Vec::new(),
                    last_seen_at: String::new(),
                });
                entry.tools.push(agent_id);
                entry.last_seen_at = entry.last_seen_at.clone().max(last_seen_at);
            }
        }
    }
    for (user, wiki_id, company_id, record_id, title, tool, received_at) in contributions {
        let block = blocks.entry(user).or_default();
        let known = block.tools.entry(tool.clone()).or_insert_with(|| {
            let (name, status) = registry
                .get(&tool)
                .cloned()
                .unwrap_or_else(|| (tool.clone(), "absent".to_owned()));
            Tool { agent_id: tool.clone(), name, status, last_seen_at: received_at.clone() }
        });
        known.last_seen_at = known.last_seen_at.clone().max(received_at.clone());
        block
            .companies
            .entry((company_id, wiki_id))
            .or_default()
            .push(PersonRecord { record_id, title, tool, received_at });
    }

    let people = accounts
        .iter()
        .filter_map(|(id, username, _)| {
            let mut block = blocks.remove(id)?;
            block.emails.sort();
            Some(Person {
                user_id: id.clone(),
                username: username.clone(),
                emails: if is_admin { block.emails } else { Vec::new() },
                tools: block.tools.into_values().collect(),
                companies: block
                    .companies
                    .into_iter()
                    .map(|((company_id, wiki_id), mut records)| {
                        records.sort_by(|a, b| b.received_at.cmp(&a.received_at));
                        PersonCompany { wiki_id, company_id, records }
                    })
                    .collect(),
            })
        })
        .collect();
    let (unassigned, users) = if is_admin {
        (
            waiting.into_values().collect(),
            accounts
                .into_iter()
                .filter(|(_, _, active)| *active)
                .map(|(id, username, _)| Account { id, username })
                .collect(),
        )
    } else {
        (Vec::new(), Vec::new())
    };
    Ok(CliPeople { people, unassigned, users })
}
