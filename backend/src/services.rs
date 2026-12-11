use crate::windows_vault::{MAX_SECRET_BYTES, SecretVault, VaultWrite};
use crate::{auth, db, models::*};
use sqlx::PgPool;
use std::sync::Arc;

pub async fn create_secret(
    pool: &PgPool,
    user: &User,
    vault: Option<Arc<dyn SecretVault>>,
    input: SecretInput,
) -> Result<SecretCreated, ApiError> {
    if user.role != Role::Programmer {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    let vault = vault.ok_or(ApiError(ErrorCode::LocalVaultUnavailable))?;
    let name = secret_name(&input.name)?.to_owned();
    if !(1..=MAX_SECRET_BYTES).contains(&input.value.len()) {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let target = {
        let creator = user.id.clone();
        let name = name.clone();
        let target = id();
        db::write(pool, move |conn| {
            let (creator, name, target) = (creator.clone(), name.clone(), target.clone());
            Box::pin(async move {
                let allowed: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id=$1 AND active = true AND role='programmer')")
                    .bind(&creator).fetch_one(&mut *conn).await?;
                if !allowed {
                    return Err(ApiError(ErrorCode::Forbidden));
                }
                let inserted = sqlx::query("INSERT INTO secret_reservations (creator_id,name,target,state) VALUES ($1,$2,$3,'reserved') ON CONFLICT(creator_id,name) DO NOTHING")
                    .bind(creator).bind(name).bind(&target).execute(conn).await?;
                if inserted.rows_affected() != 1 {
                    return Err(ApiError(ErrorCode::SecretNameUnavailable));
                }
                Ok(target)
            })
        }).await?
    };
    // Mark uncertainty *before* calling the vault so cancellation, process loss
    // or a failed confirmation never authorizes replay of the external write.
    let started = sqlx::query(
        "UPDATE secret_reservations SET state='indeterminate' WHERE target=$1 AND state='reserved'
         AND EXISTS(SELECT 1 FROM users WHERE id=creator_id AND active = true AND role='programmer')",
    )
    .bind(&target)
    .execute(pool)
    .await?;
    if started.rows_affected() != 1 {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    let result = {
        let target = target.clone();
        let value = input.value;
        tokio::task::spawn_blocking(move || vault.create(&target, &value))
            .await
            .unwrap_or(VaultWrite::Indeterminate)
    };
    let state = match result {
        VaultWrite::Written => "created",
        VaultWrite::NotWritten => "failed",
        VaultWrite::Indeterminate => return Err(ApiError(ErrorCode::CreationIndeterminate)),
    };
    if !finish_secret(pool, &target, state, true)
        .await
        .unwrap_or(false)
    {
        return Err(ApiError(ErrorCode::CreationIndeterminate));
    }
    if result == VaultWrite::NotWritten {
        return Err(ApiError(ErrorCode::LocalVaultUnavailable));
    }
    Ok(SecretCreated { name, state })
}

/// Local reconciliation probes only an existing, creator-owned opaque target.
/// It never accepts a value or sends a write to the vault.
pub async fn reconcile_secret(
    pool: &PgPool,
    user: &User,
    vault: Arc<dyn SecretVault>,
    name: &str,
) -> Result<bool, ApiError> {
    if user.role != Role::Programmer {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    let target: Option<String> = sqlx::query_scalar(
        "SELECT s.target FROM secret_reservations s JOIN users u ON u.id=s.creator_id
         WHERE s.creator_id=$1 AND s.name=$2 AND s.state='indeterminate' AND u.active = true AND u.role='programmer'",
    )
    .bind(&user.id)
    .bind(secret_name(name)?)
    .fetch_optional(pool)
    .await?;
    let Some(target) = target else {
        return Ok(false);
    };
    let present = {
        let target = target.clone();
        tokio::task::spawn_blocking(move || vault.exists(&target))
            .await
            .ok()
            .flatten()
    };
    if present != Some(true) {
        return Ok(false);
    }
    finish_secret(pool, &target, "created", false).await
}

fn secret_name(name: &str) -> Result<&str, ApiError> {
    let name = name.trim();
    if !(1..=128).contains(&name.chars().count()) || name.chars().any(char::is_control) {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    Ok(name)
}

async fn finish_secret(
    pool: &PgPool,
    target: &str,
    state: &str,
    confirm: bool,
) -> Result<bool, ApiError> {
    let updated = sqlx::query(
        "UPDATE secret_reservations SET state=$1 WHERE target=$2 AND state='indeterminate'
         AND EXISTS(SELECT 1 FROM users WHERE id=creator_id AND active = true AND role='programmer')",
    )
    .bind(state)
    .bind(target)
    .execute(pool)
    .await?;
    if updated.rows_affected() == 1 {
        return Ok(true);
    }
    if confirm && state == "created" {
        // A simultaneous local reconciliation may have already confirmed it.
        return Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM secret_reservations s JOIN users u ON u.id=s.creator_id
                           WHERE s.target=$1 AND s.state='created' AND u.active = true AND u.role='programmer')",
        )
        .bind(target)
        .fetch_one(pool)
        .await?);
    }
    Ok(false)
}

pub async fn assignments(pool: &PgPool, user: &User) -> Result<Assignments, ApiError> {
    auth::require_admin(user)?;
    let users: Vec<(String, String, String)> =
        sqlx::query_as("SELECT id,username,role FROM users WHERE active = true ORDER BY username,id")
            .fetch_all(pool)
            .await?;
    let wikis: Vec<(String, String, String, Option<i32>)> = sqlx::query_as(
        "SELECT w.id,w.agent_id,w.name,g.port FROM wikis w JOIN agents g ON g.id=w.agent_id WHERE g.active = true ORDER BY w.name,w.id",
    )
    .fetch_all(pool)
    .await?;
    let items: Vec<(String, String)> =
        sqlx::query_as("SELECT user_id,wiki_id FROM wiki_assignments ORDER BY user_id,wiki_id")
            .fetch_all(pool)
            .await?;
    Ok(Assignments {
        users: users
            .into_iter()
            .map(|(id, username, role)| User {
                id,
                username,
                role: if role == "admin" {
                    Role::Admin
                } else {
                    Role::Programmer
                },
            })
            .collect(),
        wikis: wikis
            .into_iter()
            .map(|(id, agent_id, name, port)| Wiki {
                id,
                agent_id,
                name,
                port: port.and_then(|value| u16::try_from(value).ok()),
            })
            .collect(),
        items: items
            .into_iter()
            .map(|(user_id, wiki_id)| Assignment { user_id, wiki_id })
            .collect(),
    })
}
pub async fn set_assignment(
    pool: &PgPool,
    user: &User,
    input: AssignmentInput,
) -> Result<AssignmentResult, ApiError> {
    auth::require_admin(user)?;
    let user = user.clone();
    db::write(pool, move |tx| {
        let user = user.clone();
        let input = input.clone();
        Box::pin(async move {
            let admin: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND active = true AND role = 'admin')",
            )
            .bind(&user.id)
            .fetch_one(&mut *tx)
            .await?;
            if !admin {
                return Err(ApiError(ErrorCode::Forbidden));
            }
            let valid: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM users u, wikis w JOIN agents g ON g.id = w.agent_id WHERE u.id = $1 AND u.active = true AND w.id = $2 AND g.active = true)",
            )
            .bind(&input.user_id)
            .bind(&input.wiki_id)
            .fetch_one(&mut *tx)
            .await?;
            if !valid {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            let assigned = matches!(input.action, AssignmentAction::Grant);
            if assigned {
                sqlx::query(
                    "INSERT INTO wiki_assignments(user_id,wiki_id,assigned_by,assigned_at) VALUES($1,$2,$3,$4) ON CONFLICT(user_id,wiki_id) DO NOTHING",
                )
                .bind(&input.user_id)
                .bind(&input.wiki_id)
                .bind(&user.id)
                .bind(db::now())
                .execute(&mut *tx)
                .await?;
            } else {
                sqlx::query("DELETE FROM wiki_assignments WHERE user_id = $1 AND wiki_id = $2")
                    .bind(&input.user_id)
                    .bind(&input.wiki_id)
                    .execute(&mut *tx)
                    .await?;
            }
            Ok(AssignmentResult {
                user_id: input.user_id,
                wiki_id: input.wiki_id,
                assigned,
            })
        })
    })
    .await
}
pub async fn wikis(pool: &PgPool, user: &User) -> Result<Items<Wiki>, ApiError> {
    let nexus_configured: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM nexus_detection_config WHERE id = 1)")
            .fetch_one(pool)
            .await?;
    let rows: Vec<(String, String, String, Option<i32>)> = if nexus_configured {
        sqlx::query_as(
            "SELECT w.id, w.agent_id, w.name, g.port
             FROM wikis w
             JOIN agents g ON g.id = w.agent_id
             WHERE g.source_origin = 'sipi_nexus'
                OR EXISTS(SELECT 1 FROM wiki_assignments a WHERE a.user_id = $1 AND a.wiki_id = w.id)
             ORDER BY w.name, w.id",
        )
        .bind(&user.id)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as(
            "SELECT w.id,w.agent_id,w.name,g.port FROM wikis w JOIN wiki_assignments a ON a.wiki_id=w.id JOIN agents g ON g.id=w.agent_id WHERE a.user_id=$1 AND g.active = true ORDER BY w.name,w.id",
        )
        .bind(&user.id)
        .fetch_all(pool)
        .await?
    };
    Ok(Items {
        items: rows
            .into_iter()
            .map(|(id, agent_id, name, port)| Wiki {
                id,
                agent_id,
                name,
                port: port.and_then(|value| u16::try_from(value).ok()),
            })
            .collect(),
    })
}

use crate::access;
use serde::{Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use sqlx::{Row, PgConnection, postgres::PgRow};

async fn admin_wiki_items(conn: &mut PgConnection) -> Result<Vec<WikiAdminItem>, ApiError> {
    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT w.id,w.name,g.id,g.name FROM wikis w JOIN agents g ON g.id=w.agent_id ORDER BY w.name,w.id",
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, agent_id, agent_name)| WikiAdminItem {
            id,
            name,
            agent: AgentSummary {
                id: agent_id,
                name: agent_name,
            },
        })
        .collect())
}

pub async fn admin_wikis(pool: &PgPool, user: &User) -> Result<WikiAdminIndex, ApiError> {
    let mut tx = pool.begin().await?;
    access::admin_on(&mut tx, &user.id).await?;
    let items = admin_wiki_items(&mut tx).await?;
    let agents: Vec<(String, String)> = sqlx::query_as(
        "SELECT g.id,g.name FROM agents g WHERE g.active = true
         AND NOT EXISTS(SELECT 1 FROM wikis w WHERE w.agent_id=g.id) ORDER BY g.name,g.id",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(WikiAdminIndex {
        items,
        eligible_agents: agents
            .into_iter()
            .map(|(id, name)| AgentSummary { id, name })
            .collect(),
    })
}

pub async fn admin_agents(
    pool: &PgPool,
    user: &User,
) -> Result<Items<AgentOnboardingItem>, ApiError> {
    let mut tx = pool.begin().await?;
    access::admin_on(&mut tx, &user.id).await?;
    let rows: Vec<AgentProjection> = sqlx::query_as(
        "SELECT a.id,a.name,a.active,c.destination_id,c.expected_identity,c.revision
         FROM agents a LEFT JOIN agent_connections c ON c.agent_id=a.id ORDER BY a.name,a.id",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Items {
        items: rows
            .into_iter()
            .map(|(id, name, active, destination, identity, revision)| {
                let connection = destination.zip(identity).zip(revision).map(
                    |((destination_id, expected_identity), revision)| ConnectionSummary {
                        destination_id,
                        expected_identity,
                        revision,
                    },
                );
                AgentOnboardingItem {
                    id,
                    name,
                    active,
                    connection,
                }
            })
            .collect(),
    })
}

type AgentProjection = (
    String,
    String,
    bool,
    Option<String>,
    Option<String>,
    Option<String>,
);

pub async fn connection_config(
    pool: &PgPool,
    user: &User,
    agent: &str,
) -> Result<Option<ConnectionSummary>, ApiError> {
    let mut tx = pool.begin().await?;
    access::admin_on(&mut tx, &user.id).await?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM agents WHERE id=$1)")
        .bind(agent)
        .fetch_one(&mut *tx)
        .await?;
    if !exists {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let config: Option<(String, String, String)> = sqlx::query_as(
        "SELECT destination_id,expected_identity,revision FROM agent_connections WHERE agent_id=$1",
    )
    .bind(agent)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(config.map(
        |(destination_id, expected_identity, revision)| ConnectionSummary {
            destination_id,
            expected_identity,
            revision,
        },
    ))
}

pub async fn save_connection(
    pool: &PgPool,
    user: &User,
    agent: &str,
    config: ConnectionInput,
) -> Result<ConnectionSummary, ApiError> {
    text(&config.expected_identity)?;
    db::write(pool, |conn| {
        let (user, agent) = (user.id.clone(), agent.to_owned());
        let (destination_id, expected_identity) = (
            config.destination_id.clone(),
            config.expected_identity.clone(),
        );
        Box::pin(async move {
            access::admin_on(conn, &user).await?;
            let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM agents WHERE id=$1)")
                .bind(&agent)
                .fetch_one(&mut *conn)
                .await?;
            if !exists {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            let revision: String = sqlx::query_scalar(
                "INSERT INTO agent_connections(agent_id,destination_id,expected_identity,revision)
                 VALUES($1,$2,$3,$4) ON CONFLICT(agent_id) DO UPDATE SET
                   revision=CASE WHEN agent_connections.destination_id=excluded.destination_id
                                  AND agent_connections.expected_identity=excluded.expected_identity
                                 THEN agent_connections.revision ELSE excluded.revision END,
                   destination_id=excluded.destination_id,expected_identity=excluded.expected_identity
                 RETURNING revision",
            )
            .bind(agent)
            .bind(&destination_id)
            .bind(&expected_identity)
            .bind(id())
            .fetch_one(conn)
            .await?;
            Ok(ConnectionSummary {
                destination_id,
                expected_identity,
                revision,
            })
        })
    })
    .await
}

pub async fn register_agent(
    pool: &PgPool,
    user: &User,
    input: AgentRegistration,
) -> Result<AgentOnboardingItem, ApiError> {
    let id = input.id.trim();
    let name = input.name.trim();
    db::write(pool, |conn| {
        let (id, name, user_id) = (id.to_owned(), name.to_owned(), user.id.clone());
        Box::pin(async move {
            access::admin_on(conn, &user_id).await?;
            text(&id)?;
            if matches!(id.as_str(), "." | "..") {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            text(&name)?;
            let result =
                sqlx::query("INSERT INTO agents(id,name) VALUES($1,$2) ON CONFLICT(id) DO NOTHING")
                    .bind(&id)
                    .bind(&name)
                    .execute(conn)
                    .await?;
            if result.rows_affected() == 0 {
                return Err(ApiError(ErrorCode::AgentAlreadyExists));
            }
            Ok(AgentOnboardingItem {
                id,
                name,
                active: true,
                connection: None,
            })
        })
    })
    .await
}

pub async fn wiki_activity(
    pool: &PgPool,
    user: &User,
) -> Result<Items<WikiActivitySummary>, ApiError> {
    let mut tx = pool.begin().await?;
    access::admin_on(&mut tx, &user.id).await?;
    let wikis = admin_wiki_items(&mut tx).await?;
    let mut items = Vec::with_capacity(wikis.len());
    for wiki in wikis {
        let can_read = match access::assignment_on(&mut tx, &user.id, &wiki.id).await {
            Ok(()) => true,
            Err(ApiError(ErrorCode::NotFound)) => false,
            Err(error) => return Err(error),
        };
        let (record_count, source_count): (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM records WHERE wiki_id=$1),
                    (SELECT count(*) FROM original_sources WHERE wiki_id=$2)",
        )
        .bind(&wiki.id)
        .bind(&wiki.id)
        .fetch_one(&mut *tx)
        .await?;
        let events: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT e.created_at, CASE WHEN $1 THEN u.username END
             FROM wiki_events e JOIN users u ON u.id=e.actor_id
             WHERE e.wiki_id=$2 AND e.action IN
               ('record_created','source_created','revision_saved','proposal_pending','conflict_resolved')
             ORDER BY rtrim(e.created_at,'Z') DESC,e.sequence DESC LIMIT 10",
        )
        .bind(can_read)
        .bind(&wiki.id)
        .fetch_all(&mut *tx)
        .await?;
        items.push(WikiActivitySummary {
            wiki,
            record_count,
            source_count,
            last_contribution_at: events.first().map(|(date, _)| date.clone()),
            recent_activity: events
                .into_iter()
                .map(|(occurred_at, author_name)| WikiActivityEntry {
                    occurred_at,
                    author_name,
                })
                .collect(),
        });
    }
    tx.commit().await?;
    Ok(Items { items })
}

pub async fn create_wiki(
    pool: &PgPool,
    user: &User,
    input: WikiCreateInput,
) -> Result<WikiAdminItem, ApiError> {
    auth::require_admin(user)?;
    let user_id = &user.id;
    let name = input.name.trim();
    let agent_id = input.agent_id.as_str();
    let wiki_id = id();
    db::write(pool, |conn| {
        let wiki_id = wiki_id.clone();
        let user_id = user_id.clone();
        let name = name.to_owned();
        let agent_id = agent_id.to_owned();
        Box::pin(async move {
            access::admin_on(conn, &user_id).await?;
            text(&name)?;
            let agent_name: String =
                sqlx::query_scalar("SELECT name FROM agents WHERE id=$1 AND active = true")
                    .bind(&agent_id)
                    .fetch_optional(&mut *conn)
                    .await?
                    .ok_or(ApiError(ErrorCode::InvalidInput))?;
            let result = sqlx::query(
                "INSERT INTO wikis(id,agent_id,name) VALUES($1,$2,$3) ON CONFLICT(agent_id) DO NOTHING",
            )
            .bind(&wiki_id)
            .bind(&agent_id)
            .bind(&name)
            .execute(conn)
            .await?;
            if result.rows_affected() == 0 {
                return Err(ApiError(ErrorCode::WikiAlreadyExists));
            }
            Ok(WikiAdminItem {
                id: wiki_id,
                name,
                agent: AgentSummary {
                    id: agent_id,
                    name: agent_name,
                },
            })
        })
    })
    .await
}

fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}
fn text(value: &str) -> Result<(), ApiError> {
    if value.trim().is_empty() {
        Err(ApiError(ErrorCode::InvalidInput))
    } else {
        Ok(())
    }
}
fn enum_value<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .expect("enum serializes")
        .as_str()
        .expect("string enum")
        .into()
}
fn parse_enum<T: DeserializeOwned>(value: String) -> Result<T, ApiError> {
    serde_json::from_value(serde_json::Value::String(value))
        .map_err(|_| ApiError(ErrorCode::InternalError))
}
fn fingerprint(value: impl Serialize) -> Result<String, ApiError> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&value).map_err(|_| ApiError(ErrorCode::InvalidInput))?)
    ))
}
fn submission(value: &str) -> Result<String, ApiError> {
    uuid::Uuid::parse_str(value)
        .map(|uuid| uuid.to_string())
        .map_err(|_| ApiError(ErrorCode::InvalidInput))
}

fn now_unix() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}

fn summary(row: &PgRow) -> Result<RecordSummary, ApiError> {
    Ok(RecordSummary {
        id: row.try_get("id")?,
        wiki_id: row.try_get("wiki_id")?,
        company_id: row.try_get("company_id")?,
        kind: parse_enum(row.try_get("kind")?)?,
        title: row.try_get("title")?,
        project_id: row.try_get("project_id")?,
        client_id: row.try_get("client_id")?,
        head_revision_id: row.try_get("head_revision_id")?,
        generation: i64::from(row.try_get::<i32, _>("generation")?),
        state: parse_enum(row.try_get("state")?)?,
    })
}
fn revision(row: &PgRow) -> Result<Revision, ApiError> {
    revision_with_ids(row, row.try_get("id")?, row.try_get("record_id")?)
}

fn revision_with_ids(row: &PgRow, id: String, record_id: String) -> Result<Revision, ApiError> {
    Ok(Revision {
        id,
        record_id,
        parent_revision_id: row.try_get("parent_revision_id")?,
        body_markdown: row.try_get("body_markdown")?,
        author_id: row.try_get("author_id")?,
        author_agent_id: row.try_get("author_agent_id")?,
        created_at: row.try_get("created_at")?,
        epistemic_kind: parse_enum(row.try_get("epistemic_kind")?)?,
    })
}
fn source_row(row: &PgRow) -> Result<Source, ApiError> {
    Ok(Source {
        id: row.try_get("id")?,
        wiki_id: row.try_get("wiki_id")?,
        body: row.try_get("body")?,
        content_hash: row.try_get("content_hash")?,
        origin_kind: row.try_get("origin_kind")?,
        origin_ref: row.try_get("origin_ref")?,
        project_id: row.try_get("project_id")?,
        contributor_id: row.try_get("contributor_id")?,
        received_at: row.try_get("received_at")?,
    })
}
async fn record_on(
    conn: &mut PgConnection,
    wiki: &str,
    record: &str,
) -> Result<RecordSummary, ApiError> {
    let row = sqlx::query("SELECT * FROM records WHERE wiki_id=$1 AND id=$2")
        .bind(wiki)
        .bind(record)
        .fetch_optional(conn)
        .await?
        .ok_or(ApiError(ErrorCode::NotFound))?;
    summary(&row)
}
async fn source_ids_on(
    conn: &mut PgConnection,
    wiki: &str,
    sources: &[String],
) -> Result<(), ApiError> {
    let mut seen = std::collections::HashSet::new();
    for source in sources {
        if !seen.insert(source) {
            return Err(ApiError(ErrorCode::InvalidInput));
        }
        let present: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM original_sources WHERE wiki_id=$1 AND id=$2)",
        )
        .bind(wiki)
        .bind(source)
        .fetch_one(&mut *conn)
        .await?;
        if !present {
            return Err(ApiError(ErrorCode::InvalidInput));
        }
    }
    Ok(())
}
async fn project_on(
    conn: &mut PgConnection,
    project: Option<&str>,
    client: Option<&str>,
) -> Result<(), ApiError> {
    if let Some(project) = project {
        let actual = project_client_on(conn, project).await?;
        if client.is_some() && actual.as_deref() != client {
            return Err(ApiError(ErrorCode::InvalidInput));
        }
    }
    if let Some(client) = client {
        let present: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM clients WHERE id=$1)")
            .bind(client)
            .fetch_one(&mut *conn)
            .await?;
        if !present {
            return Err(ApiError(ErrorCode::InvalidInput));
        }
    }
    Ok(())
}
async fn project_client_on(
    conn: &mut PgConnection,
    project: &str,
) -> Result<Option<String>, ApiError> {
    sqlx::query_scalar("SELECT client_id FROM projects WHERE id=$1")
        .bind(project)
        .fetch_optional(conn)
        .await?
        .ok_or(ApiError(ErrorCode::InvalidInput))
}
async fn event(
    conn: &mut PgConnection,
    wiki: &str,
    actor: &str,
    action: &str,
    reference: &str,
) -> Result<(), ApiError> {
    sqlx::query("INSERT INTO wiki_events(id,wiki_id,actor_id,action,reference_id,created_at) VALUES($1,$2,$3,$4,$5,$6)").bind(id()).bind(wiki).bind(actor).bind(action).bind(reference).bind(db::now()).execute(conn).await?;
    Ok(())
}
async fn add_revision(
    conn: &mut PgConnection,
    revision: &Revision,
    sources: &[String],
) -> Result<(), ApiError> {
    sqlx::query("INSERT INTO revisions(id,record_id,parent_revision_id,body_markdown,author_id,author_agent_id,created_at,epistemic_kind) VALUES($1,$2,$3,$4,$5,$6,$7,$8)").bind(&revision.id).bind(&revision.record_id).bind(&revision.parent_revision_id).bind(&revision.body_markdown).bind(&revision.author_id).bind(&revision.author_agent_id).bind(&revision.created_at).bind(enum_value(&revision.epistemic_kind)).execute(&mut *conn).await?;
    for source in sources {
        sqlx::query("INSERT INTO source_references(revision_id,source_id) VALUES($1,$2)")
            .bind(&revision.id)
            .bind(source)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}
async fn detail_on(
    conn: &mut PgConnection,
    wiki: &str,
    record: &str,
) -> Result<RecordDetail, ApiError> {
    let summary = record_on(conn, wiki, record).await?;
    let row = sqlx::query("SELECT * FROM revisions WHERE id=$1 AND record_id=$2")
        .bind(&summary.head_revision_id)
        .bind(record)
        .fetch_one(&mut *conn)
        .await?;
    let revision = revision(&row)?;
    let sources=sqlx::query("SELECT s.* FROM original_sources s JOIN source_references f ON f.source_id=s.id WHERE f.revision_id=$1 AND s.wiki_id=$2 ORDER BY s.id").bind(&revision.id).bind(wiki).fetch_all(&mut *conn).await?.iter().map(source_row).collect::<Result<Vec<_>,_>>()?;
    let rows:Vec<(String,String,String)>=sqlx::query_as("SELECT source_record_id,target_record_id,relation FROM record_links WHERE source_record_id=$1 ORDER BY target_record_id,relation").bind(record).fetch_all(&mut *conn).await?;
    let links = rows
        .into_iter()
        .map(
            |(source_record_id, target_record_id, relation)| RecordLink {
                source_record_id,
                target_record_id,
                relation,
            },
        )
        .collect();
    let review = sqlx::query(
        "SELECT * FROM knowledge_reviews WHERE revision_id=$1 ORDER BY sequence DESC LIMIT 1",
    )
    .bind(&revision.id)
    .fetch_optional(&mut *conn)
    .await?
    .map(|row| -> Result<_, ApiError> {
        Ok(KnowledgeReview {
            revision_id: row.try_get("revision_id")?,
            result: parse_enum(row.try_get("result")?)?,
            reviewer_id: row.try_get("reviewer_id")?,
            reviewed_at: row.try_get("reviewed_at")?,
            note: row.try_get("note")?,
        })
    })
    .transpose()?;
    Ok(RecordDetail {
        summary,
        revision,
        sources,
        links,
        review,
    })
}

pub async fn create_source(
    pool: &PgPool,
    user: &User,
    wiki: &str,
    input: SourceInput,
) -> Result<Source, ApiError> {
    let user = user.clone();
    let wiki = wiki.to_owned();
    db::write(pool, move |conn| { let user=user.clone();let wiki=wiki.clone();let input=input.clone();Box::pin(async move {
        access::wiki_access_on(conn, &user.id, &wiki, true).await?;
        text(&input.body)?;text(&input.origin_kind)?;text(&input.origin_ref)?;
        project_on(conn,input.project_id.as_deref(),None).await?;
        let source=Source{id:id(),wiki_id:wiki,content_hash:format!("{:x}",Sha256::digest(input.body.as_bytes())),body:input.body,origin_kind:input.origin_kind,origin_ref:input.origin_ref,project_id:input.project_id,contributor_id:user.id,received_at:db::now()};
        sqlx::query("INSERT INTO original_sources(id,wiki_id,body,content_hash,origin_kind,origin_ref,project_id,contributor_id,received_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(&source.id).bind(&source.wiki_id).bind(&source.body).bind(&source.content_hash).bind(&source.origin_kind).bind(&source.origin_ref).bind(&source.project_id).bind(&source.contributor_id).bind(&source.received_at).execute(&mut *conn).await?;
        event(conn,&source.wiki_id,&source.contributor_id,"source_created",&source.id).await?;
        Ok(source)
    })}).await
}

pub async fn get_source(
    pool: &PgPool,
    user: &User,
    wiki: &str,
    source: &str,
) -> Result<Source, ApiError> {
    let mut tx = pool.begin().await?;
    access::wiki_access_on(&mut tx, &user.id, wiki, false).await?;
    let row = sqlx::query("SELECT * FROM original_sources WHERE wiki_id=$1 AND id=$2")
        .bind(wiki)
        .bind(source)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError(ErrorCode::NotFound))?;
    let result = source_row(&row)?;
    tx.commit().await?;
    Ok(result)
}

pub(crate) enum SourceScope {
    #[allow(dead_code)]
    Wiki,
    Project,
}

async fn project_source_ids_on(
    conn: &mut PgConnection,
    wiki: &str,
    project: &str,
    ids: &[String],
) -> Result<(), ApiError> {
    if ids.is_empty() {
        return Ok(());
    }
    let mut query = sqlx::QueryBuilder::<sqlx::Postgres>::new(
        "SELECT count(*) FROM original_sources WHERE wiki_id=",
    );
    query
        .push_bind(wiki)
        .push(" AND project_id=")
        .push_bind(project)
        .push(" AND id IN (");
    let mut params = query.separated(", ");
    for id in ids {
        params.push_bind(id);
    }
    params.push_unseparated(")");
    let found: i64 = query.build_query_scalar().fetch_one(conn).await?;
    if found != ids.len() as i64 {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    Ok(())
}

/// Persists a record without authorizing it. The caller must verify the actor,
/// write permission, and applicable scope in this same transaction on every call.
pub(crate) async fn create_record_on(
    conn: &mut PgConnection,
    author: &str,
    wiki: &str,
    mut input: RecordInput,
    source_scope: SourceScope,
) -> Result<RecordDetail, ApiError> {
    input.submission_id = submission(&input.submission_id)?;
    text(&input.title)?;
    text(&input.body_markdown)?;
    let hash = fingerprint((wiki, &input))?;
    let previous: Option<(String, String)> = sqlx::query_as(
        "SELECT payload_hash,record_id FROM record_submissions WHERE author_id=$1 AND submission_id=$2",
    )
    .bind(author)
    .bind(&input.submission_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some((previous_hash, record)) = previous {
        if previous_hash != hash {
            return Err(ApiError(ErrorCode::IdempotencyConflict));
        }
        return detail_on(conn, wiki, &record).await;
    }
    if input.kind == RecordKind::Rfd && input.project_id.is_none() {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    project_on(
        conn,
        input.project_id.as_deref(),
        input.client_id.as_deref(),
    )
    .await?;
    match source_scope {
        SourceScope::Wiki => source_ids_on(conn, wiki, &input.source_ids).await?,
        SourceScope::Project => {
            let project = input
                .project_id
                .as_deref()
                .ok_or(ApiError(ErrorCode::InvalidInput))?;
            project_source_ids_on(conn, wiki, project, &input.source_ids).await?;
        }
    }
    let record = id();
    let revision = Revision {
        id: id(),
        record_id: record.clone(),
        parent_revision_id: None,
        body_markdown: input.body_markdown,
        author_id: author.to_owned(),
        author_agent_id: None,
        created_at: db::now(),
        epistemic_kind: input.epistemic_kind,
    };
    sqlx::query(
        "INSERT INTO records(id,wiki_id,kind,title,project_id,client_id,head_revision_id,generation,state) VALUES($1,$2,$3,$4,$5,$6,$7,1,'active')",
    )
    .bind(&record)
    .bind(wiki)
    .bind(enum_value(&input.kind))
    .bind(&input.title)
    .bind(&input.project_id)
    .bind(&input.client_id)
    .bind(&revision.id)
    .execute(&mut *conn)
    .await?;
    add_revision(conn, &revision, &input.source_ids).await?;
    crate::semantic_index::enqueue_revision_jobs_on(conn, &record, &revision.id).await?;
    sqlx::query(
        "INSERT INTO record_submissions(author_id,submission_id,payload_hash,record_id) VALUES($1,$2,$3,$4)",
    )
    .bind(author)
    .bind(&input.submission_id)
    .bind(hash)
    .bind(&record)
    .execute(&mut *conn)
    .await?;
    event(conn, wiki, author, "record_created", &record).await?;
    detail_on(conn, wiki, &record).await
}

pub async fn create_record(
    pool: &PgPool,
    user: &User,
    wiki: &str,
    input: RecordInput,
) -> Result<RecordDetail, ApiError> {
    create_owned_record(pool, &user.id, wiki, None, input).await
}

async fn create_owned_record(
    pool: &PgPool,
    contributor: &str,
    wiki: &str,
    agent_id: Option<&str>,
    input: RecordInput,
) -> Result<RecordDetail, ApiError> {
    let contributor = contributor.to_owned();
    let wiki = wiki.to_owned();
    let agent_id = agent_id.map(str::to_owned);
    db::write(pool,move|conn| {let contributor=contributor.clone();let wiki=wiki.clone();let agent_id=agent_id.clone();let mut input=input.clone();Box::pin(async move {
        access::wiki_access_on(conn, &contributor, &wiki, true).await?;
        if let Some(agent_id) = agent_id.as_deref() {
            agent_owner_on(conn,agent_id,&wiki,&contributor).await?;
        }
        input.submission_id=submission(&input.submission_id)?;text(&input.title)?;text(&input.body_markdown)?;
        let hash=fingerprint((&wiki,&input))?;
        let previous:Option<(String,String,Option<String>)>=sqlx::query_as("SELECT s.payload_hash,s.record_id,v.author_agent_id FROM record_submissions s JOIN revisions v ON v.record_id=s.record_id AND v.parent_revision_id IS NULL WHERE s.author_id=$1 AND s.submission_id=$2").bind(&contributor).bind(&input.submission_id).fetch_optional(&mut *conn).await?;
        if let Some((previous_hash,record,previous_agent))=previous {
            if previous_agent != agent_id || previous_hash!=hash {return Err(ApiError(ErrorCode::IdempotencyConflict));}
            return detail_on(conn,&wiki,&record).await;
        }
        if input.kind==RecordKind::Rfd && input.project_id.is_none() {return Err(ApiError(ErrorCode::InvalidInput));}
        project_on(conn,input.project_id.as_deref(),input.client_id.as_deref()).await?;
        source_ids_on(conn,&wiki,&input.source_ids).await?;
        let record=id();let revision=Revision{id:id(),record_id:record.clone(),parent_revision_id:None,body_markdown:input.body_markdown,author_id:contributor.clone(),author_agent_id:agent_id,created_at:db::now(),epistemic_kind:input.epistemic_kind};
        sqlx::query("INSERT INTO records(id,wiki_id,kind,title,project_id,client_id,head_revision_id,generation,state) VALUES($1,$2,$3,$4,$5,$6,$7,1,'active')").bind(&record).bind(&wiki).bind(enum_value(&input.kind)).bind(&input.title).bind(&input.project_id).bind(&input.client_id).bind(&revision.id).execute(&mut *conn).await?;
        add_revision(conn,&revision,&input.source_ids).await?;
        crate::semantic_index::enqueue_revision_jobs_on(conn,&record,&revision.id).await?;
        sqlx::query("INSERT INTO record_submissions(author_id,submission_id,payload_hash,record_id) VALUES($1,$2,$3,$4)").bind(&contributor).bind(&input.submission_id).bind(hash).bind(&record).execute(&mut *conn).await?;
        event(conn,&wiki,&contributor,"record_created",&record).await?;
        detail_on(conn,&wiki,&record).await
    })}).await
}

pub async fn get_record(
    pool: &PgPool,
    user: &User,
    wiki: &str,
    record: &str,
) -> Result<RecordDetail, ApiError> {
    let mut tx = pool.begin().await?;
    access::wiki_access_on(&mut tx, &user.id, wiki, false).await?;
    let result = detail_on(&mut tx, wiki, record).await?;
    if let Some(company_id) = result.summary.company_id.as_deref() {
        access::require_company_permission(
            &mut tx,
            SubjectKind::User,
            &user.id,
            wiki,
            company_id,
            result.summary.project_id.as_deref(),
            CompanyAction::Read,
            None,
            now_unix(),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(result)
}

pub async fn contribute_as_agent(
    pool: &PgPool,
    agent: Option<&crate::integrations::VerifiedAgent>,
    input: RecordInput,
) -> Result<RecordDetail, ApiError> {
    let agent = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    create_owned_record(
        pool,
        &agent.contributor,
        &agent.wiki,
        Some(&agent.agent_id),
        input,
    )
    .await
}

pub async fn agent_records(
    pool: &PgPool,
    agent: Option<&crate::integrations::VerifiedAgent>,
    query: RecordQuery,
) -> Result<Vec<RecordDetail>, ApiError> {
    let agent = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let mut tx = pool.begin().await?;
    access::assignment_on(&mut tx, &agent.contributor, &agent.wiki).await?;
    agent_owner_on(&mut tx, &agent.agent_id, &agent.wiki, &agent.contributor).await?;
    let rows = db::search_records(&mut tx, &agent.wiki, &query, record_limit(&query)?).await?;
    let mut own = Vec::with_capacity(rows.len());
    for row in rows {
        let id: String = row.try_get("id")?;
        own.push(detail_on(&mut tx, &agent.wiki, &id).await?);
    }
    tx.commit().await?;
    Ok(own)
}

async fn agent_owner_on(
    conn: &mut PgConnection,
    agent_id: &str,
    wiki: &str,
    contributor: &str,
) -> Result<(), ApiError> {
    let bound: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM wikis w JOIN users u ON u.id=$1
                        WHERE w.id=$2 AND w.agent_id=$3 AND u.active = true AND u.role='programmer')",
    )
    .bind(contributor)
    .bind(wiki)
    .bind(agent_id)
    .fetch_one(conn)
    .await?;
    if !bound {
        return Err(ApiError(ErrorCode::NotFound));
    }
    Ok(())
}

/// Reads the assigned wiki only. Cross-agent authorization and transfer are
/// separate: this function never grants access on behalf of another agent.
/// A valid scope with no matching RFDs returns an empty list.
#[cfg(feature = "spec001-exchange-contract")]
pub async fn retrieve_rfds(
    pool: &PgPool,
    user: &User,
    wiki: &str,
    project: &str,
    client: Option<&str>,
) -> Result<Items<ScopedRfd>, ApiError> {
    let mut tx = pool.begin().await?;
    access::assignment_on(&mut tx, &user.id, wiki).await?;
    text(project)?;
    if let Some(client) = client {
        text(client)?;
    }
    if project_client_on(&mut tx, project).await?.as_deref() != client {
        return Err(ApiError(ErrorCode::InvalidInput));
    }

    let rows = sqlx::query(
        "SELECT r.*, v.id AS matched_revision_id, v.parent_revision_id,
                v.body_markdown, v.author_id, v.author_agent_id, v.created_at, v.epistemic_kind,
                COALESCE((SELECT json_agg(json_build_object(
                    'source_id', p.id, 'origin_kind', p.origin_kind,
                    'origin_ref', p.origin_ref, 'locator', p.locator) ORDER BY p.id COLLATE \"C\")
                 FROM (SELECT s.id, s.origin_kind, s.origin_ref, f.locator
                       FROM source_references f JOIN original_sources s ON s.id = f.source_id
                       WHERE f.revision_id = v.id AND s.wiki_id = r.wiki_id
                         AND s.project_id = r.project_id) p), '[]'::json)::text AS provenance
         FROM records r
         LEFT JOIN revisions v ON v.id = r.head_revision_id AND v.record_id = r.id
         WHERE r.wiki_id = $1 AND r.kind = 'rfd' AND r.project_id = $2 AND r.client_id IS NOT DISTINCT FROM $3
         ORDER BY r.id COLLATE \"C\"",
    )
    .bind(wiki)
    .bind(project)
    .bind(client)
    .fetch_all(&mut *tx)
    .await?;
    let items = rows
        .iter()
        .map(|row| {
            let record = summary(row)?;
            let revision_id: String = row
                .try_get::<Option<String>, _>("matched_revision_id")?
                .ok_or(ApiError(ErrorCode::InternalError))?;
            let revision = revision_with_ids(row, revision_id, record.id.clone())?;
            let sources = serde_json::from_str(row.try_get("provenance")?)
                .map_err(|_| ApiError(ErrorCode::InternalError))?;
            Ok(ScopedRfd {
                record,
                revision,
                sources,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    tx.commit().await?;
    Ok(Items { items })
}

pub async fn records(
    pool: &PgPool,
    user: &User,
    wiki: &str,
    query: RecordQuery,
) -> Result<Items<RecordSummary>, ApiError> {
    let mut tx = pool.begin().await?;
    access::wiki_access_on(&mut tx, &user.id, wiki, false).await?;
    let rows = db::search_records_for_user(
        &mut tx,
        wiki,
        &user.id,
        now_unix(),
        &query,
        record_limit(&query)?,
    )
    .await?;
    let items = rows.iter().map(summary).collect::<Result<Vec<_>, _>>()?;
    tx.commit().await?;
    Ok(Items { items })
}

fn record_limit(query: &RecordQuery) -> Result<u32, ApiError> {
    match query.limit.unwrap_or(100) {
        limit @ 1..=100 => Ok(limit),
        _ => Err(ApiError(ErrorCode::InvalidInput)),
    }
}

async fn proposal_result(
    conn: &mut PgConnection,
    proposal_id: &str,
) -> Result<(u16, ProposalResult), ApiError> {
    let row=sqlx::query("SELECT p.id,p.record_id,p.proposed_revision_id,r.generation,r.state FROM edit_proposals p JOIN records r ON r.id=p.record_id WHERE p.id=$1").bind(proposal_id).fetch_one(conn).await?;
    let pending = row.try_get::<String, _>("state")? == "conflicted";
    Ok((
        if pending { 202 } else { 201 },
        ProposalResult {
            record_id: row.try_get("record_id")?,
            proposal_id: row.try_get("id")?,
            revision_id: row.try_get("proposed_revision_id")?,
            state: if pending {
                ProposalState::Pending
            } else {
                ProposalState::Active
            },
            generation: i64::from(row.try_get::<i32, _>("generation")?),
        },
    ))
}

pub async fn propose(
    pool: &PgPool,
    user: &User,
    wiki: &str,
    record: &str,
    input: ProposalInput,
) -> Result<(u16, ProposalResult), ApiError> {
    let user = user.clone();
    let wiki = wiki.to_owned();
    let record = record.to_owned();
    db::write(pool,move|conn| {let user=user.clone();let wiki=wiki.clone();let record=record.clone();let mut input=input.clone();Box::pin(async move {
        access::wiki_access_on(conn, &user.id, &wiki, true).await?;
        let current=record_on(conn,&wiki,&record).await?;
        if let Some(company_id) = current.company_id.as_deref() {
            access::require_company_permission(
                conn,
                SubjectKind::User,
                &user.id,
                &wiki,
                company_id,
                current.project_id.as_deref(),
                CompanyAction::Write,
                None,
                now_unix(),
            )
            .await?;
        }
        input.submission_id=submission(&input.submission_id)?;text(&input.body_markdown)?;
        let hash=fingerprint((&wiki,&record,&input))?;
        let previous:Option<(String,String)>=sqlx::query_as("SELECT payload_hash,id FROM edit_proposals WHERE author_id=$1 AND submission_id=$2").bind(&user.id).bind(&input.submission_id).fetch_optional(&mut *conn).await?;
        if let Some((previous_hash,proposal))=previous {
            if previous_hash!=hash {return Err(ApiError(ErrorCode::IdempotencyConflict));}
            return proposal_result(conn,&proposal).await;
        }
        let valid_base:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM revisions WHERE id=$1 AND record_id=$2)").bind(&input.base_revision_id).bind(&record).fetch_one(&mut *conn).await?;
        if !valid_base {return Err(ApiError(ErrorCode::InvalidInput));}
        source_ids_on(conn,&wiki,&input.source_ids).await?;
        let revision=Revision{id:id(),record_id:record.clone(),parent_revision_id:Some(input.base_revision_id.clone()),body_markdown:input.body_markdown,author_id:user.id.clone(),author_agent_id:None,created_at:db::now(),epistemic_kind:input.epistemic_kind};
        add_revision(conn,&revision,&input.source_ids).await?;
        let proposal=id();let generation=i32::try_from(current.generation+1).map_err(|_| ApiError(ErrorCode::InvalidInput))?;
        let active=current.state==RecordState::Active && current.head_revision_id==input.base_revision_id;
        sqlx::query("INSERT INTO edit_proposals(id,record_id,base_revision_id,proposed_revision_id,submission_id,payload_hash,author_id,created_at,state) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(&proposal).bind(&record).bind(&input.base_revision_id).bind(&revision.id).bind(&input.submission_id).bind(hash).bind(&user.id).bind(&revision.created_at).bind(if active {"active"}else{"pending"}).execute(&mut *conn).await?;
        if active {
            sqlx::query("UPDATE records SET head_revision_id=$1,generation=$2,state='active' WHERE id=$3").bind(&revision.id).bind(generation).bind(&record).execute(&mut *conn).await?;
            crate::semantic_index::enqueue_revision_jobs_on(conn, &record, &revision.id).await?;
        } else {
            let open:Option<String>=sqlx::query_scalar("SELECT id FROM edit_conflicts WHERE record_id=$1 AND state='pending'").bind(&record).fetch_optional(&mut *conn).await?;
            let conflict=if let Some(conflict)=open {
                sqlx::query("UPDATE edit_conflicts SET generation=$1 WHERE id=$2").bind(generation).bind(&conflict).execute(&mut *conn).await?;
                sqlx::query("UPDATE records SET generation=$1 WHERE id=$2").bind(generation).bind(&record).execute(&mut *conn).await?;
                conflict
            } else {
                let conflict=id();
                sqlx::query("INSERT INTO edit_conflicts(id,record_id,base_revision_id,generation,state) VALUES($1,$2,$3,$4,'pending')").bind(&conflict).bind(&record).bind(&input.base_revision_id).bind(generation).execute(&mut *conn).await?;
                let existing:Option<String>=sqlx::query_scalar("SELECT id FROM edit_proposals WHERE record_id=$1 AND proposed_revision_id=$2").bind(&record).bind(&current.head_revision_id).fetch_optional(&mut *conn).await?;
                let candidate=if let Some(existing)=existing {existing} else {
                    // A late edit also preserves a previous manual resolution as a candidate.
                    let previous=sqlx::query("SELECT author_id,created_at FROM revisions WHERE id=$1 AND record_id=$2").bind(&current.head_revision_id).bind(&record).fetch_one(&mut *conn).await?;
                    let candidate=id();
                    sqlx::query("INSERT INTO edit_proposals(id,record_id,base_revision_id,proposed_revision_id,submission_id,payload_hash,author_id,created_at,state) VALUES($1,$2,$3,$4,$5,$6,$7,$8,'pending')").bind(&candidate).bind(&record).bind(&input.base_revision_id).bind(&current.head_revision_id).bind(id()).bind(fingerprint((&current.head_revision_id,&input.base_revision_id))?).bind(previous.try_get::<String,_>("author_id")?).bind(previous.try_get::<String,_>("created_at")?).execute(&mut *conn).await?;
                    candidate
                };
                sqlx::query("INSERT INTO conflict_candidates(conflict_id,proposal_id) VALUES($1,$2)").bind(&conflict).bind(&candidate).execute(&mut *conn).await?;
                sqlx::query("UPDATE edit_proposals SET state='pending' WHERE id=$1").bind(&candidate).execute(&mut *conn).await?;
                sqlx::query("UPDATE records SET head_revision_id=$1,generation=$2,state='conflicted' WHERE id=$3").bind(&input.base_revision_id).bind(generation).bind(&record).execute(&mut *conn).await?;
                conflict
            };
            sqlx::query("INSERT INTO conflict_candidates(conflict_id,proposal_id) VALUES($1,$2)").bind(&conflict).bind(&proposal).execute(&mut *conn).await?;
        }
        event(conn,&wiki,&user.id,if active {"revision_saved"}else{"proposal_pending"},&proposal).await?;
        proposal_result(conn,&proposal).await
    })}).await
}

pub async fn conflicts(
    pool: &PgPool,
    user: &User,
    wiki: &str,
) -> Result<Items<Conflict>, ApiError> {
    let mut tx = pool.begin().await?;
    access::wiki_access_on(&mut tx, &user.id, wiki, false).await?;
    let rows=sqlx::query("SELECT c.* FROM edit_conflicts c JOIN records r ON r.id=c.record_id WHERE r.wiki_id=$1 AND c.state='pending' ORDER BY c.id").bind(wiki).fetch_all(&mut *tx).await?;
    let mut items = vec![];
    for row in rows {
        let conflict_id: String = row.try_get("id")?;
        let candidates=sqlx::query("SELECT p.id AS proposal_id,p.submission_id,p.base_revision_id,v.* FROM conflict_candidates c JOIN edit_proposals p ON p.id=c.proposal_id JOIN revisions v ON v.id=p.proposed_revision_id WHERE c.conflict_id=$1 ORDER BY p.created_at,p.id").bind(&conflict_id).fetch_all(&mut *tx).await?;
        let proposals = candidates
            .iter()
            .map(|row| -> Result<_, ApiError> {
                Ok(ConflictProposal {
                    id: row.try_get("proposal_id")?,
                    submission_id: row.try_get("submission_id")?,
                    base_revision_id: row.try_get("base_revision_id")?,
                    revision: revision(row)?,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        items.push(Conflict {
            id: conflict_id,
            record_id: row.try_get("record_id")?,
            base_revision_id: row.try_get("base_revision_id")?,
            generation: i64::from(row.try_get::<i32, _>("generation")?),
            state: ConflictState::Pending,
            proposals,
        });
    }
    tx.commit().await?;
    Ok(Items { items })
}

pub async fn resolve(
    pool: &PgPool,
    user: &User,
    wiki: &str,
    conflict: &str,
    input: ResolutionInput,
) -> Result<RecordDetail, ApiError> {
    auth::require_admin(user)?;
    let user = user.clone();
    let wiki = wiki.to_owned();
    let conflict = conflict.to_owned();
    db::write(pool,move|conn| {let user=user.clone();let wiki=wiki.clone();let conflict=conflict.clone();let input=input.clone();Box::pin(async move {
        access::admin_on(conn,&user.id).await?;access::wiki_access_on(conn,&user.id,&wiki,true).await?;
        text(&input.body_markdown)?;text(&input.reason)?;
        let row=sqlx::query("SELECT c.* FROM edit_conflicts c JOIN records r ON r.id=c.record_id WHERE c.id=$1 AND r.wiki_id=$2").bind(&conflict).bind(&wiki).fetch_optional(&mut *conn).await?.ok_or(ApiError(ErrorCode::NotFound))?;
        if row.try_get::<String,_>("state")?!="pending" || i64::from(row.try_get::<i32,_>("generation")?)!=input.expected_generation {return Err(ApiError(ErrorCode::ConflictChanged));}
        let expected_gen_i32 = i32::try_from(input.expected_generation).map_err(|_| ApiError(ErrorCode::InvalidInput))?;
        let record:String=row.try_get("record_id")?;
        source_ids_on(conn,&wiki,&input.source_ids).await?;
        let revision=Revision{id:id(),record_id:record.clone(),parent_revision_id:Some(row.try_get("base_revision_id")?),body_markdown:input.body_markdown,author_id:user.id.clone(),author_agent_id:None,created_at:db::now(),epistemic_kind:input.epistemic_kind};
        add_revision(conn,&revision,&input.source_ids).await?;
        sqlx::query("INSERT INTO conflict_resolutions(id,conflict_id,expected_generation,result_revision_id,administrator_id,created_at,reason) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(id()).bind(&conflict).bind(expected_gen_i32).bind(&revision.id).bind(&user.id).bind(&revision.created_at).bind(&input.reason).execute(&mut *conn).await?;
        sqlx::query("UPDATE edit_conflicts SET state='resolved' WHERE id=$1").bind(&conflict).execute(&mut *conn).await?;
        sqlx::query("UPDATE edit_proposals SET state='resolved' WHERE id IN(SELECT proposal_id FROM conflict_candidates WHERE conflict_id=$1)").bind(&conflict).execute(&mut *conn).await?;
        sqlx::query("UPDATE records SET head_revision_id=$1,generation=generation+1,state='active' WHERE id=$2").bind(&revision.id).bind(&record).execute(&mut *conn).await?;
        crate::semantic_index::enqueue_revision_jobs_on(conn, &record, &revision.id).await?;
        event(conn,&wiki,&user.id,"conflict_resolved",&conflict).await?;
        detail_on(conn,&wiki,&record).await
    })}).await
}

pub async fn link(
    pool: &PgPool,
    user: &User,
    wiki: &str,
    record: &str,
    input: LinkInput,
) -> Result<RecordLink, ApiError> {
    let user = user.clone();
    let wiki = wiki.to_owned();
    let record = record.to_owned();
    db::write(pool,move|conn| {let user=user.clone();let wiki=wiki.clone();let record=record.clone();let input=input.clone();Box::pin(async move {
        access::wiki_access_on(conn,&user.id,&wiki,true).await?;record_on(conn,&wiki,&record).await?;
        text(&input.relation)?;
        let target:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM records WHERE id=$1 AND wiki_id=$2)").bind(&input.target_record_id).bind(&wiki).fetch_one(&mut *conn).await?;
        if !target {return Err(ApiError(ErrorCode::InvalidInput));}
        sqlx::query("INSERT INTO record_links(source_record_id,target_record_id,relation) VALUES($1,$2,$3) ON CONFLICT DO NOTHING").bind(&record).bind(&input.target_record_id).bind(&input.relation).execute(&mut *conn).await?;
        event(conn,&wiki,&user.id,"record_linked",&record).await?;
        Ok(RecordLink{source_record_id:record,target_record_id:input.target_record_id,relation:input.relation})
    })}).await
}

async fn maintenance_on(conn: &mut PgConnection, wiki: &str) -> Result<Maintenance, ApiError> {
    let row = sqlx::query("SELECT * FROM wiki_maintenance WHERE wiki_id=$1")
        .bind(wiki)
        .fetch_optional(conn)
        .await?;
    match row {
        Some(row) => Ok(Maintenance {
            wiki_id: wiki.into(),
            rules: row.try_get("rules")?,
            status: parse_enum(row.try_get("status")?)?,
            reviewed_at: row.try_get("reviewed_at")?,
        }),
        None => Ok(Maintenance {
            wiki_id: wiki.into(),
            rules: String::new(),
            status: MaintenanceStatus::Pending,
            reviewed_at: None,
        }),
    }
}

pub async fn maintenance(
    pool: &PgPool,
    user: &User,
    wiki: &str,
) -> Result<Maintenance, ApiError> {
    let mut tx = pool.begin().await?;
    access::wiki_access_on(&mut tx, &user.id, wiki, false).await?;
    let result = maintenance_on(&mut tx, wiki).await?;
    tx.commit().await?;
    Ok(result)
}

pub async fn set_maintenance(
    pool: &PgPool,
    user: &User,
    wiki: &str,
    input: MaintenanceInput,
) -> Result<Maintenance, ApiError> {
    let user = user.clone();
    let wiki = wiki.to_owned();
    db::write(pool,move|conn| {let user=user.clone();let wiki=wiki.clone();let input=input.clone();Box::pin(async move {
        access::wiki_access_on(conn,&user.id,&wiki,true).await?;
        let reviewed_at=if input.status==MaintenanceStatus::Reviewed {Some(db::now())}else{None};
        sqlx::query("INSERT INTO wiki_maintenance(wiki_id,rules,status,reviewed_at) VALUES($1,$2,$3,$4) ON CONFLICT(wiki_id) DO UPDATE SET rules=excluded.rules,status=excluded.status,reviewed_at=excluded.reviewed_at").bind(&wiki).bind(input.rules).bind(enum_value(&input.status)).bind(reviewed_at).execute(&mut *conn).await?;
        event(conn,&wiki,&user.id,"maintenance_updated",&wiki).await?;maintenance_on(conn,&wiki).await
    })}).await
}

pub async fn review(
    pool: &PgPool,
    user: &User,
    wiki: &str,
    record: &str,
    input: ReviewInput,
) -> Result<KnowledgeReview, ApiError> {
    let user = user.clone();
    let wiki = wiki.to_owned();
    let record = record.to_owned();
    db::write(pool,move|conn| {let user=user.clone();let wiki=wiki.clone();let record=record.clone();let input=input.clone();Box::pin(async move {
        access::wiki_access_on(conn,&user.id,&wiki,true).await?;record_on(conn,&wiki,&record).await?;
        let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM revisions WHERE id=$1 AND record_id=$2)").bind(&input.revision_id).bind(&record).fetch_one(&mut *conn).await?;
        if !valid {return Err(ApiError(ErrorCode::InvalidInput));}
        let review=KnowledgeReview{revision_id:input.revision_id,result:input.result,reviewer_id:user.id.clone(),reviewed_at:db::now(),note:input.note};
        sqlx::query("INSERT INTO knowledge_reviews(revision_id,result,reviewer_id,reviewed_at,note) VALUES($1,$2,$3,$4,$5)").bind(&review.revision_id).bind(enum_value(&review.result)).bind(&review.reviewer_id).bind(&review.reviewed_at).bind(&review.note).execute(&mut *conn).await?;
        event(conn,&wiki,&user.id,"knowledge_reviewed",&review.revision_id).await?;Ok(review)
    })}).await
}

pub async fn events(
    pool: &PgPool,
    user: &User,
    wiki: &str,
) -> Result<Items<WikiEvent>, ApiError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    access::wiki_access_on(&mut tx, &user.id, wiki, false).await?;
    let now_unix = time::OffsetDateTime::now_utc().unix_timestamp();
    let rows = sqlx::query(
        "SELECT e.*
         FROM wiki_events e
         WHERE e.wiki_id = $1
           AND (
               e.action NOT LIKE 'graph_%'
               OR (
                   e.action IN ('graph_entity_created', 'graph_entity_updated', 'graph_entity_retired')
                   AND EXISTS (
                       SELECT 1 FROM tech_entities te
                       WHERE te.wiki_id = e.wiki_id AND te.id = e.reference_id
                         AND (
                             te.company_id IS NULL OR EXISTS (
                                 SELECT 1 FROM company_permissions p
                                 WHERE p.subject_kind = 'user' AND p.subject_id = $2
                                   AND p.wiki_id = te.wiki_id AND p.company_id = te.company_id
                                   AND p.action = 'read' AND p.revoked_at IS NULL
                                   AND (p.expires_at IS NULL OR p.expires_at > $3)
                                   AND (p.project_id IS NULL OR p.project_id = te.project_id)
                             )
                         )
                   )
               )
               OR (
                   e.action IN ('graph_edge_created', 'graph_edge_superseded')
                   AND EXISTS (
                       SELECT 1 FROM tech_dependency_edges ed
                       JOIN tech_entities src ON src.wiki_id = ed.wiki_id AND src.id = ed.source_entity_id
                       JOIN tech_entities dst ON dst.wiki_id = ed.wiki_id AND dst.id = ed.target_entity_id
                       WHERE ed.wiki_id = e.wiki_id AND ed.id = e.reference_id
                         AND (
                             src.company_id IS NULL OR EXISTS (
                                 SELECT 1 FROM company_permissions p
                                 WHERE p.subject_kind = 'user' AND p.subject_id = $2
                                   AND p.wiki_id = src.wiki_id AND p.company_id = src.company_id
                                   AND p.action = 'read' AND p.revoked_at IS NULL
                                   AND (p.expires_at IS NULL OR p.expires_at > $3)
                                   AND (p.project_id IS NULL OR p.project_id = src.project_id)
                             )
                         )
                         AND (
                             dst.company_id IS NULL OR EXISTS (
                                 SELECT 1 FROM company_permissions p
                                 WHERE p.subject_kind = 'user' AND p.subject_id = $2
                                   AND p.wiki_id = dst.wiki_id AND p.company_id = dst.company_id
                                   AND p.action = 'read' AND p.revoked_at IS NULL
                                   AND (p.expires_at IS NULL OR p.expires_at > $3)
                                   AND (p.project_id IS NULL OR p.project_id = dst.project_id)
                             )
                         )
                   )
               )
               OR (
                   e.action = 'graph_edge_disputed'
                   AND EXISTS (
                       SELECT 1 FROM tech_dependency_disputes d
                       JOIN tech_dependency_edges ed ON ed.wiki_id = d.wiki_id AND ed.id = d.edge_id
                       JOIN tech_entities src ON src.wiki_id = ed.wiki_id AND src.id = ed.source_entity_id
                       JOIN tech_entities dst ON dst.wiki_id = ed.wiki_id AND dst.id = ed.target_entity_id
                       WHERE d.wiki_id = e.wiki_id AND d.id = e.reference_id
                         AND (
                             src.company_id IS NULL OR EXISTS (
                                 SELECT 1 FROM company_permissions p
                                 WHERE p.subject_kind = 'user' AND p.subject_id = $2
                                   AND p.wiki_id = src.wiki_id AND p.company_id = src.company_id
                                   AND p.action = 'read' AND p.revoked_at IS NULL
                                   AND (p.expires_at IS NULL OR p.expires_at > $3)
                                   AND (p.project_id IS NULL OR p.project_id = src.project_id)
                             )
                         )
                         AND (
                             dst.company_id IS NULL OR EXISTS (
                                 SELECT 1 FROM company_permissions p
                                 WHERE p.subject_kind = 'user' AND p.subject_id = $2
                                   AND p.wiki_id = dst.wiki_id AND p.company_id = dst.company_id
                                   AND p.action = 'read' AND p.revoked_at IS NULL
                                   AND (p.expires_at IS NULL OR p.expires_at > $3)
                                   AND (p.project_id IS NULL OR p.project_id = dst.project_id)
                             )
                         )
                   )
               )
               OR (
                   e.action = 'graph_link_created'
                   AND EXISTS (
                       SELECT 1 FROM tech_entities te
                       JOIN records r ON r.wiki_id = e.wiki_id AND r.id = split_part(e.reference_id, ':', 2)
                       WHERE te.wiki_id = e.wiki_id AND te.id = split_part(e.reference_id, ':', 1)
                         AND (
                             te.company_id IS NULL OR EXISTS (
                                 SELECT 1 FROM company_permissions p
                                 WHERE p.subject_kind = 'user' AND p.subject_id = $2
                                   AND p.wiki_id = te.wiki_id AND p.company_id = te.company_id
                                   AND p.action = 'read' AND p.revoked_at IS NULL
                                   AND (p.expires_at IS NULL OR p.expires_at > $3)
                                   AND (p.project_id IS NULL OR p.project_id = te.project_id)
                             )
                         )
                         AND (
                             r.company_id IS NULL OR EXISTS (
                                 SELECT 1 FROM company_permissions p
                                 WHERE p.subject_kind = 'user' AND p.subject_id = $2
                                   AND p.wiki_id = r.wiki_id AND p.company_id = r.company_id
                                   AND p.action = 'read' AND p.revoked_at IS NULL
                                   AND (p.expires_at IS NULL OR p.expires_at > $3)
                                   AND (p.project_id IS NULL OR p.project_id = r.project_id)
                             )
                         )
                   )
               )
           )
         ORDER BY e.sequence",
    )
    .bind(wiki)
    .bind(&user.id)
    .bind(now_unix)
    .fetch_all(&mut *tx)
    .await?;
    let items = rows
        .iter()
        .map(|row| -> Result<_, ApiError> {
            Ok(WikiEvent {
                id: row.try_get("id")?,
                wiki_id: row.try_get("wiki_id")?,
                actor_id: row.try_get("actor_id")?,
                action: row.try_get("action")?,
                reference_id: row.try_get("reference_id")?,
                created_at: row.try_get("created_at")?,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    tx.commit().await?;
    Ok(Items { items })
}

#[cfg(feature = "spec001-exchange-contract")]
pub use crate::integrations::{ExchangeError, execute_exchange};

fn valid_company_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.contains('\0')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'))
}

pub async fn designate_company_permission_manager(
    pool: &PgPool,
    user_id: &str,
    designation_ref: &str,
) -> Result<(), ApiError> {
    let user_id = user_id.to_owned();
    let designation_ref = designation_ref.trim().to_owned();
    if designation_ref.is_empty() || designation_ref.len() > 128 || designation_ref.contains('\0') {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    db::write(pool, move |conn| {
        let user_id = user_id.clone();
        let designation_ref = designation_ref.clone();
        Box::pin(async move {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND active = true)",
            )
            .bind(&user_id)
            .fetch_one(&mut *conn)
            .await?;
            if !exists {
                return Err(ApiError(ErrorCode::NotFound));
            }
            sqlx::query(
                "INSERT INTO company_permission_managers(user_id, designated_at, designation_ref, active)
                 VALUES($1, $2, $3, true)
                 ON CONFLICT(user_id) DO UPDATE SET
                   designated_at = excluded.designated_at,
                   designation_ref = excluded.designation_ref,
                   active = true",
            )
            .bind(&user_id)
            .bind(db::now())
            .bind(&designation_ref)
            .execute(&mut *conn)
            .await?;
            Ok(())
        })
    })
    .await
}

pub async fn create_company_compartment(
    pool: &PgPool,
    actor: &User,
    input: CompanyCompartmentInput,
) -> Result<CompanyCompartment, ApiError> {
    if !valid_company_id(&input.company_id) || input.display_name.trim().is_empty() {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let actor = actor.clone();
    db::write(pool, move |conn| {
        let actor = actor.clone();
        let input = input.clone();
        Box::pin(async move {
            access::require_company_permission_manager(conn, &actor.id).await?;
            let wiki_exists: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM wikis WHERE id = $1)")
                    .bind(&input.wiki_id)
                    .fetch_one(&mut *conn)
                    .await?;
            if !wiki_exists {
                return Err(ApiError(ErrorCode::NotFound));
            }
            let duplicate: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM company_compartments WHERE wiki_id = $1 AND company_id = $2)",
            )
            .bind(&input.wiki_id)
            .bind(&input.company_id)
            .fetch_one(&mut *conn)
            .await?;
            if duplicate {
                return Err(ApiError(ErrorCode::IdempotencyConflict));
            }
            let compartment = CompanyCompartment {
                id: uuid::Uuid::new_v4().to_string(),
                wiki_id: input.wiki_id,
                company_id: input.company_id,
                display_name: input.display_name.trim().to_owned(),
                created_at: db::now(),
            };
            sqlx::query(
                "INSERT INTO company_compartments(id, wiki_id, company_id, display_name, created_at)
                 VALUES($1, $2, $3, $4, $5)",
            )
            .bind(&compartment.id)
            .bind(&compartment.wiki_id)
            .bind(&compartment.company_id)
            .bind(&compartment.display_name)
            .bind(&compartment.created_at)
            .execute(&mut *conn)
            .await?;
            Ok(compartment)
        })
    })
    .await
}

pub async fn grant_company_permission(
    pool: &PgPool,
    actor: &User,
    input: CompanyPermissionInput,
    now: i64,
) -> Result<CompanyPermission, ApiError> {
    if now <= 0
        || !valid_company_id(&input.company_id)
        || input.subject_id.trim().is_empty()
        || input.expires_at.is_some_and(|exp| exp <= now)
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let normalized_purpose = input.purpose.as_deref().map(str::trim).map(str::to_owned);
    if matches!(input.action, CompanyAction::Export | CompanyAction::Receive)
        && normalized_purpose.as_deref().is_none_or(str::is_empty)
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let actor = actor.clone();
    db::write(pool, move |conn| {
        let actor = actor.clone();
        let input = input.clone();
        let normalized_purpose = normalized_purpose.clone();
        Box::pin(async move {
            access::require_company_permission_manager(conn, &actor.id).await?;
            let comp_exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM company_compartments WHERE wiki_id = $1 AND company_id = $2)",
            )
            .bind(&input.wiki_id)
            .bind(&input.company_id)
            .fetch_one(&mut *conn)
            .await?;
            if !comp_exists {
                return Err(ApiError(ErrorCode::NotFound));
            }
            if let Some(ref project_id) = input.project_id {
                let project_exists: bool =
                    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM projects WHERE id = $1)")
                        .bind(project_id)
                        .fetch_one(&mut *conn)
                        .await?;
                if !project_exists {
                    return Err(ApiError(ErrorCode::InvalidInput));
                }
            }
            let permission = CompanyPermission {
                id: uuid::Uuid::new_v4().to_string(),
                subject_kind: input.subject_kind,
                subject_id: input.subject_id,
                wiki_id: input.wiki_id,
                company_id: input.company_id,
                project_id: input.project_id,
                action: input.action,
                purpose: normalized_purpose,
                granted_by: actor.id,
                granted_at: now,
                expires_at: input.expires_at,
                revoked_at: None,
            };
            sqlx::query(
                "INSERT INTO company_permissions
                 (id, subject_kind, subject_id, wiki_id, company_id, project_id, action, purpose, granted_by, granted_at, expires_at, revoked_at)
                 VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NULL)",
            )
            .bind(&permission.id)
            .bind(enum_value(&permission.subject_kind))
            .bind(&permission.subject_id)
            .bind(&permission.wiki_id)
            .bind(&permission.company_id)
            .bind(&permission.project_id)
            .bind(enum_value(&permission.action))
            .bind(&permission.purpose)
            .bind(&permission.granted_by)
            .bind(permission.granted_at)
            .bind(permission.expires_at)
            .execute(&mut *conn)
            .await?;
            Ok(permission)
        })
    })
    .await
}

pub async fn revoke_company_permission(
    pool: &PgPool,
    actor: &User,
    permission_id: &str,
    now: i64,
) -> Result<(), ApiError> {
    if now <= 0 {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let actor = actor.clone();
    let permission_id = permission_id.to_owned();
    db::write(pool, move |conn| {
        let actor = actor.clone();
        let permission_id = permission_id.clone();
        Box::pin(async move {
            access::require_company_permission_manager(conn, &actor.id).await?;
            let result = sqlx::query(
                "UPDATE company_permissions SET revoked_at = $1
                 WHERE id = $2 AND revoked_at IS NULL AND $3 >= granted_at",
            )
            .bind(now)
            .bind(&permission_id)
            .bind(now)
            .execute(&mut *conn)
            .await?;
            if result.rows_affected() == 0 {
                return Err(ApiError(ErrorCode::NotFound));
            }
            Ok(())
        })
    })
    .await
}

pub async fn register_company_fragment(
    pool: &PgPool,
    subject_kind: SubjectKind,
    subject_id: &str,
    input: CompanyFragmentInput,
    now: i64,
) -> Result<CompanyFragment, ApiError> {
    if now <= 0 || !valid_company_id(&input.company_id) || input.projected_text.trim().is_empty() {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let subject_id = subject_id.to_owned();
    db::write(pool, move |conn| {
        let subject_id = subject_id.clone();
        let input = input.clone();
        Box::pin(async move {
            access::require_company_permission(
                conn,
                subject_kind,
                &subject_id,
                &input.wiki_id,
                &input.company_id,
                input.project_id.as_deref(),
                CompanyAction::Write,
                None,
                now,
            )
            .await?;
            let valid_record: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                    SELECT 1 FROM records r
                    JOIN revisions v ON v.record_id = r.id
                    WHERE r.id = $1 AND r.wiki_id = $2 AND v.id = $3
                )",
            )
            .bind(&input.record_id)
            .bind(&input.wiki_id)
            .bind(&input.revision_id)
            .fetch_one(&mut *conn)
            .await?;
            if !valid_record {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            let hash = format!(
                "{:x}",
                <sha2::Sha256 as sha2::Digest>::digest(input.projected_text.as_bytes())
            );
            let fragment = CompanyFragment {
                id: uuid::Uuid::new_v4().to_string(),
                wiki_id: input.wiki_id,
                company_id: input.company_id,
                project_id: input.project_id,
                record_id: input.record_id,
                revision_id: input.revision_id,
                projected_text: input.projected_text,
                projection_hash: hash,
                classification: "enterprise_llmwiki".into(),
                created_by: subject_id,
                created_at: db::now(),
            };
            sqlx::query(
                "INSERT INTO company_fragments
                 (id, wiki_id, company_id, project_id, record_id, revision_id, projected_text, projection_hash, classification, created_by, created_at)
                 VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
            )
            .bind(&fragment.id)
            .bind(&fragment.wiki_id)
            .bind(&fragment.company_id)
            .bind(&fragment.project_id)
            .bind(&fragment.record_id)
            .bind(&fragment.revision_id)
            .bind(&fragment.projected_text)
            .bind(&fragment.projection_hash)
            .bind(&fragment.classification)
            .bind(&fragment.created_by)
            .bind(&fragment.created_at)
            .execute(&mut *conn)
            .await?;
            Ok(fragment)
        })
    })
    .await
}

pub async fn query_company_records(
    pool: &PgPool,
    subject_kind: SubjectKind,
    subject_id: &str,
    query: CompanyQuery,
    now: i64,
) -> Result<Items<CompanyFragment>, ApiError> {
    if now <= 0 || !valid_company_id(&query.company_id) {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let mut tx = pool.begin().await?;
    access::require_company_permission(
        &mut tx,
        subject_kind,
        subject_id,
        &query.wiki_id,
        &query.company_id,
        query.project_id.as_deref(),
        CompanyAction::Read,
        None,
        now,
    )
    .await?;
    let rows = sqlx::query(
        "SELECT f.* FROM company_fragments f
         WHERE f.wiki_id = $1
           AND f.company_id = $2
           AND ($3::text IS NULL OR f.project_id = $3)
           AND ($4::text IS NULL OR strpos(lower(f.projected_text), lower($4)) > 0)
         ORDER BY f.id",
    )
    .bind(&query.wiki_id)
    .bind(&query.company_id)
    .bind(query.project_id.as_deref())
    .bind(query.q.as_deref())
    .fetch_all(&mut *tx)
    .await?;
    let items = rows
        .iter()
        .map(|row| -> Result<_, ApiError> {
            Ok(CompanyFragment {
                id: row.try_get("id")?,
                wiki_id: row.try_get("wiki_id")?,
                company_id: row.try_get("company_id")?,
                project_id: row.try_get("project_id")?,
                record_id: row.try_get("record_id")?,
                revision_id: row.try_get("revision_id")?,
                projected_text: row.try_get("projected_text")?,
                projection_hash: row.try_get("projection_hash")?,
                classification: row.try_get("classification")?,
                created_by: row.try_get("created_by")?,
                created_at: row.try_get("created_at")?,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    tx.commit().await?;
    Ok(Items { items })
}

fn parse_private_experience(row: &sqlx::postgres::PgRow) -> Result<PrivateExperience, ApiError> {
    let epistemic_str: String = row.try_get("epistemic_kind")?;
    let epistemic_kind = match epistemic_str.as_str() {
        "verified_fact" => EpistemicKind::VerifiedFact,
        "decision" => EpistemicKind::Decision,
        "assumption" => EpistemicKind::Assumption,
        _ => return Err(ApiError(ErrorCode::InternalError)),
    };
    let state_str: String = row.try_get("state")?;
    let state = match state_str.as_str() {
        "active" => PrivateExperienceState::Active,
        "outdated" => PrivateExperienceState::Outdated,
        _ => return Err(ApiError(ErrorCode::InternalError)),
    };
    let review_str: String = row.try_get("review_status")?;
    let review_status = match review_str.as_str() {
        "unreviewed" => PrivateReviewStatus::Unreviewed,
        "verified" => PrivateReviewStatus::Verified,
        "needs_review" => PrivateReviewStatus::NeedsReview,
        "outdated" => PrivateReviewStatus::Outdated,
        _ => return Err(ApiError(ErrorCode::InternalError)),
    };
    Ok(PrivateExperience {
        id: row.try_get("id")?,
        owner_agent_id: row.try_get("owner_agent_id")?,
        company_id: row.try_get("company_id")?,
        project_id: row.try_get("project_id")?,
        title: row.try_get("title")?,
        body_markdown: row.try_get("body_markdown")?,
        epistemic_kind,
        origin_kind: row.try_get("origin_kind")?,
        origin_ref: row.try_get("origin_ref")?,
        author_id: row.try_get("author_id")?,
        created_at: row.try_get("created_at")?,
        state,
        review_status,
    })
}

#[cfg(feature = "spec001-exchange-contract")]
async fn verify_private_agent(
    conn: &mut sqlx::PgConnection,
    agent: &crate::integrations::VerifiedAgent,
) -> Result<(), ApiError> {
    let valid_binding: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM wikis w
            JOIN agents a ON a.id = w.agent_id
            WHERE w.id = $1 AND w.agent_id = $2 AND a.active = true
        )",
    )
    .bind(&agent.wiki)
    .bind(&agent.agent_id)
    .fetch_one(&mut *conn)
    .await?;
    if !valid_binding {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    let active_contributor: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND active = true)")
            .bind(&agent.contributor)
            .fetch_one(&mut *conn)
            .await?;
    if !active_contributor {
        return Err(ApiError(ErrorCode::Forbidden));
    }
    Ok(())
}

#[cfg(feature = "spec001-exchange-contract")]
pub async fn record_private_experience(
    pool: &PgPool,
    agent: Option<&crate::integrations::VerifiedAgent>,
    input: PrivateExperienceInput,
    now: i64,
) -> Result<PrivateExperience, ApiError> {
    let agent = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    if now <= 0
        || input.title.trim().is_empty()
        || input.body_markdown.trim().is_empty()
        || input.origin_kind.trim().is_empty()
        || input.origin_ref.trim().is_empty()
        || input
            .company_id
            .as_deref()
            .is_some_and(|c| !valid_company_id(c))
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let owner_agent_id = agent.agent_id.clone();
    let wiki_id = agent.wiki.clone();
    let author_id = agent.contributor.clone();
    db::write(pool, move |conn| {
        let owner_agent_id = owner_agent_id.clone();
        let wiki_id = wiki_id.clone();
        let author_id = author_id.clone();
        let input = input.clone();
        Box::pin(async move {
            let binding = crate::integrations::VerifiedAgent::from_authenticated_adapter(
                &owner_agent_id,
                &wiki_id,
                &author_id,
            );
            verify_private_agent(conn, &binding).await?;
            if let Some(ref project_id) = input.project_id {
                let exists: bool =
                    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM projects WHERE id = $1)")
                        .bind(project_id)
                        .fetch_one(&mut *conn)
                        .await?;
                if !exists {
                    return Err(ApiError(ErrorCode::InvalidInput));
                }
            }
            if let Some(ref company_id) = input.company_id {
                access::require_company_permission(
                    conn,
                    SubjectKind::Agent,
                    &owner_agent_id,
                    &wiki_id,
                    company_id,
                    input.project_id.as_deref(),
                    CompanyAction::Write,
                    None,
                    now,
                )
                .await?;
            }
            let exp = PrivateExperience {
                id: uuid::Uuid::new_v4().to_string(),
                owner_agent_id: owner_agent_id.clone(),
                company_id: input.company_id,
                project_id: input.project_id,
                title: input.title.trim().to_owned(),
                body_markdown: input.body_markdown,
                epistemic_kind: input.epistemic_kind,
                origin_kind: input.origin_kind.trim().to_owned(),
                origin_ref: input.origin_ref.trim().to_owned(),
                author_id,
                created_at: db::now(),
                state: PrivateExperienceState::Active,
                review_status: PrivateReviewStatus::Unreviewed,
            };
            sqlx::query(
                "INSERT INTO private_experiences
                 (id, owner_agent_id, company_id, project_id, title, body_markdown, epistemic_kind,
                  origin_kind, origin_ref, author_id, created_at, state, review_status)
                 VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'active', 'unreviewed')",
            )
            .bind(&exp.id)
            .bind(&exp.owner_agent_id)
            .bind(&exp.company_id)
            .bind(&exp.project_id)
            .bind(&exp.title)
            .bind(&exp.body_markdown)
            .bind(enum_value(&exp.epistemic_kind))
            .bind(&exp.origin_kind)
            .bind(&exp.origin_ref)
            .bind(&exp.author_id)
            .bind(&exp.created_at)
            .execute(&mut *conn)
            .await?;
            Ok(exp)
        })
    })
    .await
}

#[cfg(feature = "spec001-exchange-contract")]
pub async fn query_private_experiences(
    pool: &PgPool,
    agent: Option<&crate::integrations::VerifiedAgent>,
    query: PrivateExperienceQuery,
    now: i64,
) -> Result<Items<PrivateExperience>, ApiError> {
    let agent = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    if now <= 0
        || query
            .task_company_id
            .as_deref()
            .is_some_and(|c| !valid_company_id(c))
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let mut tx = pool.begin().await?;
    verify_private_agent(&mut tx, agent).await?;
    if let Some(ref company_id) = query.task_company_id {
        access::require_company_permission(
            &mut tx,
            SubjectKind::Agent,
            &agent.agent_id,
            &agent.wiki,
            company_id,
            query.task_project_id.as_deref(),
            CompanyAction::Read,
            None,
            now,
        )
        .await?;
    }
    let include_unscoped = if query.include_unscoped { 1_i64 } else { 0_i64 };
    let rows = sqlx::query(
        "SELECT * FROM private_experiences
         WHERE owner_agent_id = $1
           AND state = 'active'
           AND (
               ($2::text IS NOT NULL AND company_id = $2 AND ($3::text IS NULL OR project_id IS NULL OR project_id = $3))
               OR ($4 = 1 AND company_id IS NULL)
           )
           AND ($5::text IS NULL OR strpos(lower(title), lower($5)) > 0 OR strpos(lower(body_markdown), lower($5)) > 0)
         ORDER BY created_at, id",
    )
    .bind(&agent.agent_id)
    .bind(query.task_company_id.as_deref())
    .bind(query.task_project_id.as_deref())
    .bind(include_unscoped)
    .bind(query.q.as_deref())
    .fetch_all(&mut *tx)
    .await?;
    let items = rows
        .iter()
        .map(parse_private_experience)
        .collect::<Result<Vec<_>, _>>()?;
    tx.commit().await?;
    Ok(Items { items })
}

#[cfg(feature = "spec001-exchange-contract")]
pub async fn review_private_experience(
    pool: &PgPool,
    agent: Option<&crate::integrations::VerifiedAgent>,
    experience_id: &str,
    review_status: PrivateReviewStatus,
    state: Option<PrivateExperienceState>,
) -> Result<PrivateExperience, ApiError> {
    let agent = agent.ok_or(ApiError(ErrorCode::Unauthenticated))?;
    let owner_agent_id = agent.agent_id.clone();
    let wiki_id = agent.wiki.clone();
    let author_id = agent.contributor.clone();
    let experience_id = experience_id.to_owned();
    db::write(pool, move |conn| {
        let owner_agent_id = owner_agent_id.clone();
        let wiki_id = wiki_id.clone();
        let author_id = author_id.clone();
        let experience_id = experience_id.clone();
        Box::pin(async move {
            let binding = crate::integrations::VerifiedAgent::from_authenticated_adapter(
                &owner_agent_id,
                &wiki_id,
                &author_id,
            );
            verify_private_agent(conn, &binding).await?;
            let next_state = state.map(|s| enum_value(&s));
            let updated = sqlx::query(
                "UPDATE private_experiences
                 SET review_status = $1,
                     state = COALESCE($2, state)
                 WHERE id = $3 AND owner_agent_id = $4",
            )
            .bind(enum_value(&review_status))
            .bind(next_state)
            .bind(&experience_id)
            .bind(&owner_agent_id)
            .execute(&mut *conn)
            .await?;
            if updated.rows_affected() == 0 {
                return Err(ApiError(ErrorCode::NotFound));
            }
            let row = sqlx::query(
                "SELECT * FROM private_experiences WHERE id = $1 AND owner_agent_id = $2",
            )
            .bind(&experience_id)
            .bind(&owner_agent_id)
            .fetch_one(&mut *conn)
            .await?;
            parse_private_experience(&row)
        })
    })
    .await
}

pub async fn designate_global_publication_approver(
    pool: &PgPool,
    user_id: &str,
    designation_ref: &str,
) -> Result<(), ApiError> {
    let user_id = user_id.to_owned();
    let designation_ref = designation_ref.trim().to_owned();
    if designation_ref.is_empty() || designation_ref.len() > 128 || designation_ref.contains('\0') {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    db::write(pool, move |conn| {
        let user_id = user_id.clone();
        let designation_ref = designation_ref.clone();
        Box::pin(async move {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND active = true)",
            )
            .bind(&user_id)
            .fetch_one(&mut *conn)
            .await?;
            if !exists {
                return Err(ApiError(ErrorCode::NotFound));
            }
            sqlx::query(
                "INSERT INTO global_publication_approvers(user_id, designated_at, designation_ref, active)
                 VALUES($1, $2, $3, true)
                 ON CONFLICT(user_id) DO UPDATE SET
                   designated_at = excluded.designated_at,
                   designation_ref = excluded.designation_ref,
                   active = true",
            )
            .bind(&user_id)
            .bind(db::now())
            .bind(&designation_ref)
            .execute(&mut *conn)
            .await?;
            Ok(())
        })
    })
    .await
}

fn parse_epistemic(value: &str) -> Result<EpistemicKind, ApiError> {
    match value {
        "verified_fact" => Ok(EpistemicKind::VerifiedFact),
        "decision" => Ok(EpistemicKind::Decision),
        "assumption" => Ok(EpistemicKind::Assumption),
        _ => Err(ApiError(ErrorCode::InternalError)),
    }
}

fn parse_candidate_row(row: &sqlx::postgres::PgRow) -> Result<GlobalPatternCandidate, ApiError> {
    let status_str: String = row.try_get("status")?;
    let status = match status_str.as_str() {
        "pending_approval" => GlobalCandidateStatus::PendingApproval,
        "approved" => GlobalCandidateStatus::Approved,
        "rejected" => GlobalCandidateStatus::Rejected,
        "revoked" => GlobalCandidateStatus::Revoked,
        _ => return Err(ApiError(ErrorCode::InternalError)),
    };
    let flag: bool = row.try_get("contains_private_or_company_info")?;
    let epistemic_str: String = row.try_get("epistemic_kind")?;
    Ok(GlobalPatternCandidate {
        id: row.try_get("id")?,
        title: row.try_get("title")?,
        generalized_body: row.try_get("generalized_body")?,
        epistemic_kind: parse_epistemic(&epistemic_str)?,
        submitted_by: row.try_get("submitted_by")?,
        submitted_at: row.try_get("submitted_at")?,
        contains_private_or_company_info: flag,
        status,
        sanitization_note: row.try_get("sanitization_note")?,
    })
}

pub async fn submit_global_pattern_candidate(
    pool: &PgPool,
    user: &User,
    input: GlobalPatternCandidateInput,
) -> Result<GlobalPatternCandidate, ApiError> {
    if input.title.trim().is_empty()
        || input.generalized_body.trim().is_empty()
        || input.sanitization_note.trim().is_empty()
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let user = user.clone();
    db::write(pool, move |conn| {
        let user = user.clone();
        let input = input.clone();
        Box::pin(async move {
            let candidate = GlobalPatternCandidate {
                id: uuid::Uuid::new_v4().to_string(),
                title: input.title.trim().to_owned(),
                generalized_body: input.generalized_body,
                epistemic_kind: input.epistemic_kind,
                submitted_by: user.id,
                submitted_at: db::now(),
                contains_private_or_company_info: input.contains_private_or_company_info,
                status: GlobalCandidateStatus::PendingApproval,
                sanitization_note: input.sanitization_note.trim().to_owned(),
            };
            sqlx::query(
                "INSERT INTO global_pattern_candidates
                 (id, title, generalized_body, epistemic_kind, submitted_by, submitted_at,
                  contains_private_or_company_info, status, sanitization_note, published_pattern_id)
                 VALUES($1, $2, $3, $4, $5, $6, $7, 'pending_approval', $8, NULL)",
            )
            .bind(&candidate.id)
            .bind(&candidate.title)
            .bind(&candidate.generalized_body)
            .bind(enum_value(&candidate.epistemic_kind))
            .bind(&candidate.submitted_by)
            .bind(&candidate.submitted_at)
            .bind(candidate.contains_private_or_company_info)
            .bind(&candidate.sanitization_note)
            .execute(&mut *conn)
            .await?;
            Ok(candidate)
        })
    })
    .await
}

pub async fn list_global_pattern_candidates(
    pool: &PgPool,
    user: &User,
    query: GlobalCandidateQuery,
) -> Result<Items<GlobalPatternCandidate>, ApiError> {
    let mut tx = pool.begin().await?;
    access::require_global_publication_approver(&mut tx, &user.id).await?;
    let status_filter = query.status.map(|s| enum_value(&s));
    let rows = sqlx::query(
        "SELECT * FROM global_pattern_candidates
         WHERE ($1::text IS NULL OR status = $1)
         ORDER BY submitted_at, id",
    )
    .bind(status_filter)
    .fetch_all(&mut *tx)
    .await?;
    let items = rows
        .iter()
        .map(parse_candidate_row)
        .collect::<Result<Vec<_>, _>>()?;
    tx.commit().await?;
    Ok(Items { items })
}

pub async fn decide_global_pattern_candidate(
    pool: &PgPool,
    user: &User,
    candidate_id: &str,
    input: GlobalPublicationDecisionInput,
) -> Result<GlobalPublicationDecisionResult, ApiError> {
    if input.reason.trim().is_empty() {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let user = user.clone();
    let candidate_id = candidate_id.to_owned();
    db::write(pool, move |conn| {
        let user = user.clone();
        let candidate_id = candidate_id.clone();
        let input = input.clone();
        Box::pin(async move {
            access::require_global_publication_approver(conn, &user.id).await?;
            let row = sqlx::query("SELECT * FROM global_pattern_candidates WHERE id = $1")
                .bind(&candidate_id)
                .fetch_optional(&mut *conn)
                .await?
                .ok_or(ApiError(ErrorCode::NotFound))?;
            let candidate = parse_candidate_row(&row)?;
            let existing_pattern_id: Option<String> = row.try_get("published_pattern_id")?;
            let now = db::now();

            let pattern_id = match input.decision {
                GlobalDecisionKind::Approved => {
                    if candidate.status != GlobalCandidateStatus::PendingApproval {
                        return Err(ApiError(ErrorCode::ConflictChanged));
                    }
                    if candidate.contains_private_or_company_info || !input.confirmed_no_private_info
                    {
                        return Err(ApiError(ErrorCode::InvalidInput));
                    }
                    let new_pattern_id = uuid::Uuid::new_v4().to_string();
                    // Create a completely independent GlobalPattern entry with zero back-references.
                    sqlx::query(
                        "INSERT INTO global_patterns
                         (id, title, body_markdown, epistemic_kind, published_at, approved_by, status, version)
                         VALUES($1, $2, $3, $4, $5, $6, 'approved', 1)",
                    )
                    .bind(&new_pattern_id)
                    .bind(&candidate.title)
                    .bind(&candidate.generalized_body)
                    .bind(enum_value(&candidate.epistemic_kind))
                    .bind(&now)
                    .bind(&user.id)
                    .execute(&mut *conn)
                    .await?;
                    sqlx::query(
                        "UPDATE global_pattern_candidates
                         SET status = 'approved', published_pattern_id = $1
                         WHERE id = $2",
                    )
                    .bind(&new_pattern_id)
                    .bind(&candidate_id)
                    .execute(&mut *conn)
                    .await?;
                    Some(new_pattern_id)
                }
                GlobalDecisionKind::Rejected => {
                    if candidate.status != GlobalCandidateStatus::PendingApproval {
                        return Err(ApiError(ErrorCode::ConflictChanged));
                    }
                    sqlx::query(
                        "UPDATE global_pattern_candidates SET status = 'rejected' WHERE id = $1",
                    )
                    .bind(&candidate_id)
                    .execute(&mut *conn)
                    .await?;
                    None
                }
                GlobalDecisionKind::Revoked => {
                    if candidate.status != GlobalCandidateStatus::Approved {
                        return Err(ApiError(ErrorCode::ConflictChanged));
                    }
                    if let Some(ref pid) = existing_pattern_id {
                        sqlx::query("UPDATE global_patterns SET status = 'revoked' WHERE id = $1")
                            .bind(pid)
                            .execute(&mut *conn)
                            .await?;
                    }
                    sqlx::query(
                        "UPDATE global_pattern_candidates SET status = 'revoked' WHERE id = $1",
                    )
                    .bind(&candidate_id)
                    .execute(&mut *conn)
                    .await?;
                    existing_pattern_id
                }
            };

            let decision_id = uuid::Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO global_publication_decisions
                 (id, candidate_id, approver_id, decision, reason, decided_at)
                 VALUES($1, $2, $3, $4, $5, $6)",
            )
            .bind(&decision_id)
            .bind(&candidate_id)
            .bind(&user.id)
            .bind(enum_value(&input.decision))
            .bind(input.reason.trim())
            .bind(&now)
            .execute(&mut *conn)
            .await?;

            Ok(GlobalPublicationDecisionResult {
                decision_id,
                candidate_id,
                decision: input.decision,
                pattern_id,
                decided_at: now,
            })
        })
    })
    .await
}

pub async fn query_global_patterns(
    pool: &PgPool,
    query: GlobalPatternQuery,
) -> Result<Items<GlobalPattern>, ApiError> {
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let offset = query.offset.unwrap_or(0);
    let rows = sqlx::query(
        "SELECT id, title, body_markdown, epistemic_kind, published_at, version, status
         FROM global_patterns
         WHERE status = 'approved'
           AND ($1::text IS NULL OR strpos(lower(title), lower($1)) > 0 OR strpos(lower(body_markdown), lower($1)) > 0)
         ORDER BY published_at, id
         LIMIT $2 OFFSET $3",
    )
    .bind(query.q.as_deref())
    .bind(i64::from(limit))
    .bind(i64::from(offset))
    .fetch_all(pool)
    .await?;
    let items = rows
        .iter()
        .map(|row| -> Result<_, ApiError> {
            let epistemic_str: String = row.try_get("epistemic_kind")?;
            Ok(GlobalPattern {
                id: row.try_get("id")?,
                title: row.try_get("title")?,
                body_markdown: row.try_get("body_markdown")?,
                epistemic_kind: parse_epistemic(&epistemic_str)?,
                published_at: row.try_get("published_at")?,
                version: i64::from(row.try_get::<i32, _>("version")?),
                status: GlobalPatternStatus::Approved,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Items { items })
}

fn parse_layer_rule_row(row: &PgRow) -> Result<LayerGovernanceRule, ApiError> {
    let key_str: String = row.try_get("layer_key")?;
    let layer_key = LayerKey::from_str(&key_str).ok_or(ApiError(ErrorCode::InternalError))?;
    Ok(LayerGovernanceRule {
        layer_key,
        title: row.try_get("title")?,
        criteria_summary: row.try_get("criteria_summary")?,
        examples_text: row.try_get("examples_text")?,
        updated_by: row.try_get("updated_by")?,
        updated_at: row.try_get("updated_at")?,
    })
}

async fn layer_rules_on(
    conn: &mut PgConnection,
) -> Result<Vec<LayerGovernanceRule>, ApiError> {
    let rows = sqlx::query(
        "SELECT layer_key, title, criteria_summary, examples_text, updated_by, updated_at
         FROM layer_governance_rules
         ORDER BY CASE layer_key
             WHEN 'llmwiki_company' THEN 1
             WHEN 'depthwiki_private' THEN 2
             ELSE 3
         END",
    )
    .fetch_all(conn)
    .await?;
    rows.iter().map(parse_layer_rule_row).collect()
}

pub async fn memory_map(
    pool: &PgPool,
    user: &User,
    include_inactive: bool,
) -> Result<MemoryMapSnapshot, ApiError> {
    let mut nexus_sync_warning: Option<String> = None;
    let saved_config: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT nexus_root_path, nexus_data_dir FROM nexus_detection_config WHERE id = 1",
    )
    .fetch_optional(pool)
    .await?;

    if let Some((saved_root, saved_data_dir)) = saved_config {
        match crate::nexus_registry::read_local_registry(&saved_root, saved_data_dir.as_deref())
            .await
        {
            Ok((root_text, data_dir_text, read)) => {
                let root_clone = root_text.clone();
                let data_dir_clone = data_dir_text.clone();
                let read_clone = read.clone();
                db::write(pool, move |conn| {
                    let root_clone = root_clone.clone();
                    let data_dir_clone = data_dir_clone.clone();
                    let read_clone = read_clone.clone();
                    Box::pin(async move {
                        apply_nexus_registry_sync_on(
                            conn,
                            &root_clone,
                            data_dir_clone.as_deref(),
                            &read_clone,
                            None,
                        )
                        .await
                    })
                })
                .await?;
            }
            Err(err) => {
                let err_code = err.code().to_owned();
                nexus_sync_warning = Some(err.spanish_message().to_owned());
                let _ = db::write(pool, move |conn| {
                    let err_code = err_code.clone();
                    Box::pin(async move {
                        sqlx::query(
                            "UPDATE nexus_detection_config
                             SET last_status = 'error', last_error_code = $1, updated_at = $2
                             WHERE id = 1",
                        )
                        .bind(&err_code)
                        .bind(db::now())
                        .execute(&mut *conn)
                        .await?;
                        Ok(())
                    })
                })
                .await;
            }
        }
    }

    let now = now_unix();
    let mut tx = pool.begin().await?;
    let nexus_configured: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM nexus_detection_config WHERE id = 1)")
            .fetch_one(&mut *tx)
            .await?;

    let mut has_inactive_agents = false;
    let column_rows: Vec<(String, String, String, Option<i32>, String, String, bool)> =
        if nexus_configured {
            let user_active: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND active = true)")
                    .bind(&user.id)
                    .fetch_one(&mut *tx)
                    .await?;
            if !user_active {
                Vec::new()
            } else {
                has_inactive_agents = sqlx::query_scalar(
                    "SELECT EXISTS(
                         SELECT 1 FROM wikis w
                         JOIN agents g ON g.id = w.agent_id
                         WHERE (g.source_origin = 'sipi_nexus' AND g.nexus_status IN ('revoked', 'absent'))
                            OR (g.source_origin = 'local_seed' AND EXISTS(
                                SELECT 1 FROM wiki_assignments a
                                WHERE a.user_id = $1 AND a.wiki_id = w.id
                            ))
                     )",
                )
                .bind(&user.id)
                .fetch_one(&mut *tx)
                .await?;

                let raw_rows: Vec<(String, String, String, Option<i32>, String, String, String)> =
                    if include_inactive {
                        sqlx::query_as(
                            "SELECT w.id, w.agent_id, g.name, g.port, g.connection_type, g.nexus_status, g.source_origin
                             FROM wikis w
                             JOIN agents g ON g.id = w.agent_id
                             WHERE g.source_origin = 'sipi_nexus'
                                OR (g.source_origin = 'local_seed' AND EXISTS(
                                    SELECT 1 FROM wiki_assignments a
                                    WHERE a.user_id = $1 AND a.wiki_id = w.id
                                ))
                             ORDER BY
                               CASE
                                 WHEN g.source_origin = 'sipi_nexus' AND g.nexus_status IN ('active', 'unavailable') THEN 0
                                 ELSE 1
                               END,
                               w.agent_id, w.id",
                        )
                        .bind(&user.id)
                        .fetch_all(&mut *tx)
                        .await?
                    } else {
                        sqlx::query_as(
                            "SELECT w.id, w.agent_id, g.name, g.port, g.connection_type, g.nexus_status, g.source_origin
                             FROM wikis w
                             JOIN agents g ON g.id = w.agent_id
                             WHERE g.source_origin = 'sipi_nexus'
                               AND g.nexus_status IN ('active', 'unavailable')
                             ORDER BY w.agent_id, w.id",
                        )
                        .fetch_all(&mut *tx)
                        .await?
                    };

                raw_rows
                    .into_iter()
                    .map(
                        |(wiki_id, agent_id, agent_name, port, conn_type, status, origin)| {
                            if origin == "local_seed" {
                                (
                                    wiki_id,
                                    agent_id,
                                    agent_name,
                                    port,
                                    conn_type,
                                    "absent".to_owned(),
                                    true,
                                )
                            } else {
                                let read_only =
                                    matches!(status.as_str(), "revoked" | "absent");
                                (
                                    wiki_id,
                                    agent_id,
                                    agent_name,
                                    port,
                                    conn_type,
                                    status,
                                    read_only,
                                )
                            }
                        },
                    )
                    .collect()
            }
        } else {
            let legacy_rows: Vec<(String, String, String, Option<i32>, String, String)> =
                sqlx::query_as(
                    "SELECT w.id, w.agent_id, g.name, g.port, g.connection_type, g.nexus_status
                     FROM wikis w
                     JOIN wiki_assignments a ON a.wiki_id = w.id
                     JOIN users u ON u.id = a.user_id
                     JOIN agents g ON g.id = w.agent_id
                     WHERE a.user_id = $1 AND u.active = true AND g.active = true
                     ORDER BY w.agent_id, w.id",
                )
                .bind(&user.id)
                .fetch_all(&mut *tx)
                .await?;
            legacy_rows
                .into_iter()
                .map(|(wiki_id, agent_id, agent_name, port, conn_type, status)| {
                    (wiki_id, agent_id, agent_name, port, conn_type, status, false)
                })
                .collect()
        };

    let mut agents = Vec::with_capacity(column_rows.len());
    for (wiki_id, agent_id, agent_name, port, conn_type, status, read_only) in column_rows {
        let company_rows: Vec<(String, String, bool)> = sqlx::query_as(
            "SELECT c.company_id, c.display_name,
                    EXISTS(
                        SELECT 1 FROM company_permissions pw
                        WHERE pw.subject_kind = 'user'
                          AND pw.subject_id = $1
                          AND pw.wiki_id = c.wiki_id
                          AND pw.company_id = c.company_id
                          AND pw.action = 'write'
                          AND pw.revoked_at IS NULL
                          AND (pw.expires_at IS NULL OR pw.expires_at > $2)
                    ) AS can_write
             FROM company_compartments c
             WHERE c.wiki_id = $3
               AND EXISTS(
                   SELECT 1 FROM company_permissions pr
                   WHERE pr.subject_kind = 'user'
                     AND pr.subject_id = $1
                     AND pr.wiki_id = c.wiki_id
                     AND pr.company_id = c.company_id
                     AND pr.action = 'read'
                     AND pr.revoked_at IS NULL
                     AND (pr.expires_at IS NULL OR pr.expires_at > $2)
               )
             ORDER BY c.display_name, c.company_id",
        )
        .bind(&user.id)
        .bind(now)
        .bind(&wiki_id)
        .fetch_all(&mut *tx)
        .await?;

        let companies = company_rows
            .into_iter()
            .map(|(company_id, display_name, can_write)| CompanyCompartmentSummary {
                company_id,
                display_name,
                can_write: if read_only { false } else { can_write },
            })
            .collect();

        agents.push(AgentMapColumn {
            wiki_id,
            agent_id,
            agent_name,
            port: port.and_then(|value| u16::try_from(value).ok()),
            connection_type: parse_connection_type(&conn_type),
            nexus_status: parse_nexus_status(&status),
            read_only,
            companies,
        });
    }

    let layer_rules = layer_rules_on(&mut tx).await?;
    let approved_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM global_patterns WHERE status = 'approved'")
            .fetch_one(&mut *tx)
            .await?;
    let can_review_candidates: bool = sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM global_publication_approvers a
            JOIN users u ON u.id = a.user_id
            WHERE a.user_id = $1 AND a.active = true AND u.active = true
        )",
    )
    .bind(&user.id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(MemoryMapSnapshot {
        agents,
        layer_rules,
        global_summary: GlobalLayerSummary {
            approved_count,
            can_review_candidates,
        },
        nexus_boundary: NexusBoundaryInfo {
            mediation_mode: "manual_pilot_approval".into(),
            live_integration_enabled: false,
        },
        nexus_sync_warning,
        has_inactive_agents,
    })
}

pub async fn list_company_records(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    company_id: &str,
    query: CompanyRecordQuery,
) -> Result<Items<RecordSummary>, ApiError> {
    if !valid_company_id(company_id) {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let limit = match query.limit.unwrap_or(50) {
        limit @ 1..=100 => limit,
        _ => return Err(ApiError(ErrorCode::InvalidInput)),
    };
    let offset = query.offset.unwrap_or(0);
    let now = now_unix();
    let mut tx = pool.begin().await?;
    access::wiki_access_on(&mut tx, &user.id, wiki_id, false).await?;
    access::require_company_permission(
        &mut tx,
        SubjectKind::User,
        &user.id,
        wiki_id,
        company_id,
        query.project_id.as_deref(),
        CompanyAction::Read,
        None,
        now,
    )
    .await?;

    let rows = sqlx::query(
        "SELECT r.* FROM records r
         WHERE r.wiki_id = $1
           AND (
             r.company_id = $2
             OR EXISTS(
               SELECT 1 FROM company_fragments f
               WHERE f.wiki_id = $1 AND f.company_id = $2 AND f.record_id = r.id
             )
           )
           AND ($3::text IS NULL OR r.project_id = $3)
           AND ($4::text IS NULL OR strpos(lower(r.title), lower($4)) > 0 OR EXISTS(
               SELECT 1 FROM revisions v
               WHERE v.record_id = r.id AND v.id = r.head_revision_id
                 AND strpos(lower(v.body_markdown), lower($4)) > 0
           ))
         ORDER BY r.id COLLATE \"C\"
         LIMIT $5 OFFSET $6",
    )
    .bind(wiki_id)
    .bind(company_id)
    .bind(query.project_id.as_deref())
    .bind(query.q.as_deref())
    .bind(i64::from(limit))
    .bind(i64::from(offset))
    .fetch_all(&mut *tx)
    .await?;

    let items = rows.iter().map(summary).collect::<Result<Vec<_>, _>>()?;
    tx.commit().await?;
    Ok(Items { items })
}

pub async fn create_company_record(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    company_id: &str,
    input: RecordInput,
) -> Result<RecordDetail, ApiError> {
    if !valid_company_id(company_id) {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let contributor = user.id.clone();
    let wiki = wiki_id.to_owned();
    let company = company_id.to_owned();
    db::write(pool, move |conn| {
        let contributor = contributor.clone();
        let wiki = wiki.clone();
        let company = company.clone();
        let mut input = input.clone();
        Box::pin(async move {
            access::wiki_access_on(conn, &contributor, &wiki, true).await?;
            access::require_company_permission(
                conn,
                SubjectKind::User,
                &contributor,
                &wiki,
                &company,
                input.project_id.as_deref(),
                CompanyAction::Write,
                None,
                now_unix(),
            )
            .await?;
            let compartment_exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM company_compartments WHERE wiki_id = $1 AND company_id = $2)",
            )
            .bind(&wiki)
            .bind(&company)
            .fetch_one(&mut *conn)
            .await?;
            if !compartment_exists {
                return Err(ApiError(ErrorCode::NotFound));
            }
            input.submission_id = submission(&input.submission_id)?;
            text(&input.title)?;
            text(&input.body_markdown)?;
            let hash = fingerprint((&wiki, &company, &input))?;
            let previous: Option<(String, String, Option<String>)> = sqlx::query_as(
                "SELECT s.payload_hash, s.record_id, r.company_id
                 FROM record_submissions s
                 JOIN records r ON r.id = s.record_id
                 WHERE s.author_id = $1 AND s.submission_id = $2",
            )
            .bind(&contributor)
            .bind(&input.submission_id)
            .fetch_optional(&mut *conn)
            .await?;
            if let Some((previous_hash, record, previous_company)) = previous {
                if previous_hash != hash || previous_company.as_deref() != Some(company.as_str()) {
                    return Err(ApiError(ErrorCode::IdempotencyConflict));
                }
                return detail_on(conn, &wiki, &record).await;
            }
            if input.kind == RecordKind::Rfd && input.project_id.is_none() {
                return Err(ApiError(ErrorCode::InvalidInput));
            }
            project_on(conn, input.project_id.as_deref(), input.client_id.as_deref()).await?;
            source_ids_on(conn, &wiki, &input.source_ids).await?;
            let record = id();
            let revision = Revision {
                id: id(),
                record_id: record.clone(),
                parent_revision_id: None,
                body_markdown: input.body_markdown,
                author_id: contributor.clone(),
                author_agent_id: None,
                created_at: db::now(),
                epistemic_kind: input.epistemic_kind,
            };
            sqlx::query(
                "INSERT INTO records(id, wiki_id, company_id, kind, title, project_id, client_id, head_revision_id, generation, state)
                 VALUES($1, $2, $3, $4, $5, $6, $7, $8, 1, 'active')",
            )
            .bind(&record)
            .bind(&wiki)
            .bind(&company)
            .bind(enum_value(&input.kind))
            .bind(&input.title)
            .bind(&input.project_id)
            .bind(&input.client_id)
            .bind(&revision.id)
            .execute(&mut *conn)
            .await?;
            add_revision(conn, &revision, &input.source_ids).await?;
    crate::semantic_index::enqueue_revision_jobs_on(conn, &record, &revision.id).await?;
            sqlx::query(
                "INSERT INTO record_submissions(author_id, submission_id, payload_hash, record_id)
                 VALUES($1, $2, $3, $4)",
            )
            .bind(&contributor)
            .bind(&input.submission_id)
            .bind(hash)
            .bind(&record)
            .execute(&mut *conn)
            .await?;
            event(conn, &wiki, &contributor, "company_record_created", &record).await?;
            detail_on(conn, &wiki, &record).await
        })
    })
    .await
}

pub async fn list_ui_private_experiences(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    query: UiPrivateExperienceQuery,
) -> Result<Items<PrivateExperience>, ApiError> {
    let now = now_unix();
    let mut tx = pool.begin().await?;
    access::wiki_access_on(&mut tx, &user.id, wiki_id, false).await?;
    let owner_agent_id: String =
        sqlx::query_scalar("SELECT w.agent_id FROM wikis w WHERE w.id = $1")
            .bind(wiki_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ApiError(ErrorCode::NotFound))?;

    let rows = sqlx::query(
        "SELECT e.* FROM private_experiences e
         WHERE e.owner_agent_id = $1
           AND e.state = 'active'
           AND (
             e.company_id IS NULL
             OR EXISTS(
               SELECT 1 FROM company_permissions p
               WHERE p.subject_kind = 'user'
                 AND p.subject_id = $2
                 AND p.wiki_id = $3
                 AND p.company_id = e.company_id
                 AND p.action = 'read'
                 AND p.revoked_at IS NULL
                 AND (p.expires_at IS NULL OR p.expires_at > $4)
                 AND (p.project_id IS NULL OR p.project_id = e.project_id)
             )
           )
           AND ($5::text IS NULL OR strpos(lower(e.title), lower($5)) > 0 OR strpos(lower(e.body_markdown), lower($5)) > 0)
         ORDER BY e.created_at DESC, e.id",
    )
    .bind(&owner_agent_id)
    .bind(&user.id)
    .bind(wiki_id)
    .bind(now)
    .bind(query.q.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .fetch_all(&mut *tx)
    .await?;

    let items = rows
        .iter()
        .map(parse_private_experience)
        .collect::<Result<Vec<_>, _>>()?;
    tx.commit().await?;
    Ok(Items { items })
}

pub async fn create_ui_private_experience(
    pool: &PgPool,
    user: &User,
    wiki_id: &str,
    input: UiPrivateExperienceInput,
) -> Result<PrivateExperience, ApiError> {
    text(&input.title)?;
    text(&input.body_markdown)?;
    text(&input.origin_ref)?;
    let user = user.clone();
    let wiki = wiki_id.to_owned();
    db::write(pool, move |conn| {
        let user = user.clone();
        let wiki = wiki.clone();
        let input = input.clone();
        Box::pin(async move {
            access::wiki_access_on(conn, &user.id, &wiki, true).await?;
            let owner_agent_id: String = sqlx::query_scalar(
                "SELECT w.agent_id FROM wikis w JOIN agents g ON g.id = w.agent_id WHERE w.id = $1 AND g.active = true",
            )
            .bind(&wiki)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(ApiError(ErrorCode::NotFound))?;

            let entry = PrivateExperience {
                id: id(),
                owner_agent_id,
                company_id: None,
                project_id: None,
                title: input.title.trim().to_owned(),
                body_markdown: input.body_markdown.trim().to_owned(),
                epistemic_kind: input.epistemic_kind,
                origin_kind: "ui_contribution".into(),
                origin_ref: input.origin_ref.trim().to_owned(),
                author_id: user.id.clone(),
                created_at: db::now(),
                state: PrivateExperienceState::Active,
                review_status: PrivateReviewStatus::Unreviewed,
            };
            sqlx::query(
                "INSERT INTO private_experiences
                 (id, owner_agent_id, company_id, project_id, title, body_markdown, epistemic_kind,
                  origin_kind, origin_ref, author_id, created_at, state, review_status)
                 VALUES($1, $2, NULL, NULL, $3, $4, $5, $6, $7, $8, $9, 'active', 'unreviewed')",
            )
            .bind(&entry.id)
            .bind(&entry.owner_agent_id)
            .bind(&entry.title)
            .bind(&entry.body_markdown)
            .bind(enum_value(&entry.epistemic_kind))
            .bind(&entry.origin_kind)
            .bind(&entry.origin_ref)
            .bind(&entry.author_id)
            .bind(&entry.created_at)
            .execute(&mut *conn)
            .await?;
            Ok(entry)
        })
    })
    .await
}

pub async fn list_layer_rules(pool: &PgPool) -> Result<Items<LayerGovernanceRule>, ApiError> {
    let mut tx = pool.begin().await?;
    let items = layer_rules_on(&mut tx).await?;
    tx.commit().await?;
    Ok(Items { items })
}

pub async fn update_layer_rule(
    pool: &PgPool,
    user: &User,
    layer_key: &str,
    input: LayerRuleInput,
) -> Result<LayerGovernanceRule, ApiError> {
    let parsed_key = LayerKey::from_str(layer_key).ok_or(ApiError(ErrorCode::InvalidInput))?;
    let criteria = input.criteria_summary.trim().to_owned();
    let examples = input.examples_text.trim().to_owned();
    if !(1..=1000).contains(&criteria.chars().count())
        || !(1..=1000).contains(&examples.chars().count())
    {
        return Err(ApiError(ErrorCode::InvalidInput));
    }
    let user_id = user.id.clone();
    db::write(pool, move |conn| {
        let user_id = user_id.clone();
        let criteria = criteria.clone();
        let examples = examples.clone();
        Box::pin(async move {
            access::admin_on(conn, &user_id).await?;
            let now = db::now();
            let updated = sqlx::query(
                "UPDATE layer_governance_rules
                 SET criteria_summary = $1, examples_text = $2, updated_by = $3, updated_at = $4
                 WHERE layer_key = $5",
            )
            .bind(&criteria)
            .bind(&examples)
            .bind(&user_id)
            .bind(&now)
            .bind(parsed_key.as_str())
            .execute(&mut *conn)
            .await?;
            if updated.rows_affected() != 1 {
                return Err(ApiError(ErrorCode::NotFound));
            }
            let row = sqlx::query(
                "SELECT layer_key, title, criteria_summary, examples_text, updated_by, updated_at
                 FROM layer_governance_rules
                 WHERE layer_key = $1",
            )
            .bind(parsed_key.as_str())
            .fetch_one(&mut *conn)
            .await?;
            parse_layer_rule_row(&row)
        })
    })
    .await
}

fn connection_type_str(value: AgentConnectionType) -> &'static str {
    match value {
        AgentConnectionType::A2a => "a2a",
        AgentConnectionType::Cli => "cli",
        AgentConnectionType::Foundry => "foundry",
    }
}

fn parse_connection_type(value: &str) -> AgentConnectionType {
    match value {
        "cli" => AgentConnectionType::Cli,
        "foundry" => AgentConnectionType::Foundry,
        _ => AgentConnectionType::A2a,
    }
}

fn nexus_status_str(value: NexusAgentStatus) -> &'static str {
    match value {
        NexusAgentStatus::Active => "active",
        NexusAgentStatus::Unavailable => "unavailable",
        NexusAgentStatus::Revoked => "revoked",
        NexusAgentStatus::Absent => "absent",
    }
}

fn parse_nexus_status(value: &str) -> NexusAgentStatus {
    match value {
        "unavailable" => NexusAgentStatus::Unavailable,
        "revoked" => NexusAgentStatus::Revoked,
        "absent" => NexusAgentStatus::Absent,
        _ => NexusAgentStatus::Active,
    }
}

async fn apply_nexus_registry_sync_on(
    conn: &mut PgConnection,
    root_text: &str,
    data_dir_text: Option<&str>,
    read: &crate::nexus_registry::NexusRegistryRead,
    updated_by: Option<&str>,
) -> Result<(), ApiError> {
    use std::collections::{HashMap, HashSet};

    let now = db::now();
    let existing_rows: Vec<(
        String,
        String,
        String,
        Option<String>,
        Option<i32>,
        String,
        String,
        bool,
    )> = sqlx::query_as(
        "SELECT id, name, connection_type, ready_url, port, nexus_status, source_origin, active
         FROM agents",
    )
    .fetch_all(&mut *conn)
    .await?;

    let existing: HashMap<
        String,
        (
            String,
            String,
            Option<String>,
            Option<i32>,
            String,
            String,
            bool,
        ),
    > = existing_rows
        .into_iter()
        .map(
            |(id, name, conn_type, ready_url, port, status, origin, active)| {
                (id, (name, conn_type, ready_url, port, status, origin, active))
            },
        )
        .collect();

    let mut seen_ids = HashSet::with_capacity(read.agents.len());
    let mut added: i32 = 0;
    let mut updated: i32 = 0;
    let mut revoked_or_absent: i32 = 0;

    for agent in &read.agents {
        seen_ids.insert(agent.agent_id.clone());
        let active: bool = !matches!(
            agent.nexus_status,
            NexusAgentStatus::Revoked | NexusAgentStatus::Absent
        );
        let conn_str = connection_type_str(agent.connection_type);
        let status_str = nexus_status_str(agent.nexus_status);
        let port_i32 = agent.port.map(i32::from);

        if let Some((
            prev_name,
            prev_conn,
            prev_ready_url,
            prev_port,
            prev_status,
            prev_origin,
            prev_active,
        )) = existing.get(&agent.agent_id)
        {
            let changed = prev_name != &agent.name
                || prev_conn != conn_str
                || prev_ready_url != &agent.ready_url
                || prev_port != &port_i32
                || prev_status != status_str
                || prev_origin != "sipi_nexus"
                || *prev_active != active;
            if changed {
                updated += 1;
            }
            sqlx::query(
                "UPDATE agents
                 SET name = $1,
                     port = $2,
                     active = $3,
                     connection_type = $4,
                     ready_url = $5,
                     nexus_status = $6,
                     source_origin = 'sipi_nexus',
                     last_detected_at = $7
                 WHERE id = $8",
            )
            .bind(&agent.name)
            .bind(port_i32)
            .bind(active)
            .bind(conn_str)
            .bind(&agent.ready_url)
            .bind(status_str)
            .bind(&now)
            .bind(&agent.agent_id)
            .execute(&mut *conn)
            .await?;

            let existing_wiki: Option<String> =
                sqlx::query_scalar("SELECT id FROM wikis WHERE agent_id = $1")
                    .bind(&agent.agent_id)
                    .fetch_optional(&mut *conn)
                    .await?;
            if existing_wiki.is_some() {
                sqlx::query("UPDATE wikis SET name = $1 WHERE agent_id = $2")
                    .bind(&agent.name)
                    .bind(&agent.agent_id)
                    .execute(&mut *conn)
                    .await?;
            } else {
                sqlx::query("INSERT INTO wikis(id, agent_id, name) VALUES($1, $2, $3)")
                    .bind(&agent.agent_id)
                    .bind(&agent.agent_id)
                    .bind(&agent.name)
                    .execute(&mut *conn)
                    .await?;
            }
        } else {
            added += 1;
            sqlx::query(
                "INSERT INTO agents(id, name, port, active, connection_type, ready_url, nexus_status, source_origin, last_detected_at)
                 VALUES($1, $2, $3, $4, $5, $6, $7, 'sipi_nexus', $8)",
            )
            .bind(&agent.agent_id)
            .bind(&agent.name)
            .bind(port_i32)
            .bind(active)
            .bind(conn_str)
            .bind(&agent.ready_url)
            .bind(status_str)
            .bind(&now)
            .execute(&mut *conn)
            .await?;
            sqlx::query("INSERT INTO wikis(id, agent_id, name) VALUES($1, $2, $3)")
                .bind(&agent.agent_id)
                .bind(&agent.agent_id)
                .bind(&agent.name)
                .execute(&mut *conn)
                .await?;
        }

        if matches!(
            agent.nexus_status,
            NexusAgentStatus::Revoked | NexusAgentStatus::Absent
        ) {
            revoked_or_absent += 1;
        }
    }

    for (agent_id, (_name, _conn, _url, _port, prev_status, prev_origin, prev_active)) in &existing
    {
        if prev_origin == "sipi_nexus" && !seen_ids.contains(agent_id) {
            if prev_status != "absent" || *prev_active {
                updated += 1;
            }
            revoked_or_absent += 1;
            sqlx::query(
                "UPDATE agents
                 SET nexus_status = 'absent', active = false, last_detected_at = $1
                 WHERE id = $2",
            )
            .bind(&now)
            .bind(agent_id)
            .execute(&mut *conn)
            .await?;
        }
    }

    let total: i32 = i32::try_from(
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM agents WHERE source_origin = 'sipi_nexus'",
        )
        .fetch_one(&mut *conn)
        .await?,
    )
    .map_err(|_| ApiError(ErrorCode::InternalError))?;

    let resolved_path_str = read.resolved_registry_path.to_string_lossy().into_owned();
    sqlx::query(
        "INSERT INTO nexus_detection_config(
             id, nexus_root_path, nexus_data_dir, resolved_registry_path,
             last_detected_at, last_status, last_error_code,
             last_summary_added, last_summary_updated, last_summary_revoked, last_summary_total,
             updated_by, updated_at
         )
         VALUES(1, $1, $2, $3, $4, 'ok', NULL, $5, $6, $7, $8, $9, $4)
         ON CONFLICT(id) DO UPDATE SET
             nexus_root_path = excluded.nexus_root_path,
             nexus_data_dir = excluded.nexus_data_dir,
             resolved_registry_path = excluded.resolved_registry_path,
             last_detected_at = excluded.last_detected_at,
             last_status = 'ok',
             last_error_code = NULL,
             last_summary_added = excluded.last_summary_added,
             last_summary_updated = excluded.last_summary_updated,
             last_summary_revoked = excluded.last_summary_revoked,
             last_summary_total = excluded.last_summary_total,
             updated_by = COALESCE(excluded.updated_by, nexus_detection_config.updated_by),
             updated_at = excluded.updated_at",
    )
    .bind(root_text)
    .bind(data_dir_text)
    .bind(&resolved_path_str)
    .bind(&now)
    .bind(added)
    .bind(updated)
    .bind(revoked_or_absent)
    .bind(total)
    .bind(updated_by)
    .execute(&mut *conn)
    .await?;

    Ok(())
}

async fn load_nexus_detection_state_on(
    conn: &mut PgConnection,
    user: &User,
) -> Result<NexusDetectionState, ApiError> {
    let config_row: Option<(
        String,
        Option<String>,
        Option<String>,
        String,
        Option<String>,
        i32,
        i32,
        i32,
        i32,
    )> = sqlx::query_as(
        "SELECT nexus_root_path, nexus_data_dir, last_detected_at, last_status, last_error_code,
                last_summary_added, last_summary_updated, last_summary_revoked, last_summary_total
         FROM nexus_detection_config
         WHERE id = 1",
    )
    .fetch_optional(&mut *conn)
    .await?;

    let agent_rows: Vec<(String, String, String, String, Option<i32>, String, Option<String>)> =
        sqlx::query_as(
            "SELECT g.id, w.id, g.name, g.connection_type, g.port, g.nexus_status, g.last_detected_at
             FROM agents g
             JOIN wikis w ON w.agent_id = g.id
             WHERE g.source_origin = 'sipi_nexus'
             ORDER BY g.id",
        )
        .fetch_all(&mut *conn)
        .await?;

    let agents = agent_rows
        .into_iter()
        .map(
            |(agent_id, wiki_id, name, conn_type, port, status, last_detected_at)| {
                let nexus_status = parse_nexus_status(&status);
                DetectedNexusAgent {
                    agent_id,
                    wiki_id,
                    name,
                    connection_type: parse_connection_type(&conn_type),
                    port: port.and_then(|value| u16::try_from(value).ok()),
                    read_only: matches!(
                        nexus_status,
                        NexusAgentStatus::Revoked | NexusAgentStatus::Absent
                    ),
                    nexus_status,
                    last_detected_at,
                }
            },
        )
        .collect();

    let is_admin = user.role == Role::Admin;
    if let Some((
        root_path,
        data_dir,
        last_detected_at,
        last_status,
        last_error_code,
        added,
        updated,
        revoked_or_absent,
        total,
    )) = config_row
    {
        Ok(NexusDetectionState {
            configured: true,
            nexus_root_path: if is_admin { Some(root_path) } else { None },
            nexus_data_dir: if is_admin { data_dir } else { None },
            last_detected_at,
            last_status,
            last_error_message: last_error_code
                .as_deref()
                .map(|code| crate::nexus_registry::spanish_error_for_code(code).to_owned()),
            summary: NexusDetectionSummary {
                added: added.into(),
                updated: updated.into(),
                revoked_or_absent: revoked_or_absent.into(),
                total: total.into(),
            },
            agents,
        })
    } else {
        Ok(NexusDetectionState {
            configured: false,
            nexus_root_path: None,
            nexus_data_dir: None,
            last_detected_at: None,
            last_status: "unconfigured".into(),
            last_error_message: None,
            summary: NexusDetectionSummary {
                added: 0,
                updated: 0,
                revoked_or_absent: 0,
                total: 0,
            },
            agents,
        })
    }
}

pub async fn nexus_detection_state(
    pool: &PgPool,
    user: &User,
) -> Result<NexusDetectionState, ApiError> {
    let mut tx = pool.begin().await?;
    let state = load_nexus_detection_state_on(&mut tx, user).await?;
    tx.commit().await?;
    Ok(state)
}

pub async fn configure_and_detect_nexus(
    pool: &PgPool,
    user: &User,
    input: NexusDetectionConfigInput,
) -> Result<NexusDetectionState, ApiError> {
    {
        let mut conn = pool.acquire().await?;
        access::admin_on(&mut conn, &user.id).await?;
    }

    let (root_text, data_dir_text, read) = crate::nexus_registry::read_local_registry(
        &input.nexus_root_path,
        input.nexus_data_dir.as_deref(),
    )
    .await
    .map_err(|_| ApiError(ErrorCode::InvalidInput))?;

    let user_clone = user.clone();
    db::write(pool, move |conn| {
        let user_clone = user_clone.clone();
        let root_text = root_text.clone();
        let data_dir_text = data_dir_text.clone();
        let read = read.clone();
        Box::pin(async move {
            access::admin_on(conn, &user_clone.id).await?;
            apply_nexus_registry_sync_on(
                conn,
                &root_text,
                data_dir_text.as_deref(),
                &read,
                Some(&user_clone.id),
            )
            .await?;
            load_nexus_detection_state_on(conn, &user_clone).await
        })
    })
    .await
}

pub async fn detect_nexus_agents(
    pool: &PgPool,
    user: &User,
) -> Result<NexusDetectionState, ApiError> {
    let saved_config: Option<(String, Option<String>)> = {
        let mut conn = pool.acquire().await?;
        access::admin_on(&mut conn, &user.id).await?;
        sqlx::query_as(
            "SELECT nexus_root_path, nexus_data_dir FROM nexus_detection_config WHERE id = 1",
        )
        .fetch_optional(&mut *conn)
        .await?
    };

    let Some((saved_root, saved_data_dir)) = saved_config else {
        return Err(ApiError(ErrorCode::InvalidInput));
    };

    let read_result =
        crate::nexus_registry::read_local_registry(&saved_root, saved_data_dir.as_deref()).await;

    match read_result {
        Ok((root_text, data_dir_text, read)) => {
            let user_clone = user.clone();
            db::write(pool, move |conn| {
                let user_clone = user_clone.clone();
                let root_text = root_text.clone();
                let data_dir_text = data_dir_text.clone();
                let read = read.clone();
                Box::pin(async move {
                    access::admin_on(conn, &user_clone.id).await?;
                    apply_nexus_registry_sync_on(
                        conn,
                        &root_text,
                        data_dir_text.as_deref(),
                        &read,
                        Some(&user_clone.id),
                    )
                    .await?;
                    load_nexus_detection_state_on(conn, &user_clone).await
                })
            })
            .await
        }
        Err(err) => {
            let err_code = err.code().to_owned();
            let user_id = user.id.clone();
            let _ = db::write(pool, move |conn| {
                let err_code = err_code.clone();
                let user_id = user_id.clone();
                Box::pin(async move {
                    access::admin_on(conn, &user_id).await?;
                    sqlx::query(
                        "UPDATE nexus_detection_config
                         SET last_status = 'error', last_error_code = $1, updated_by = $2, updated_at = $3
                         WHERE id = 1",
                    )
                    .bind(&err_code)
                    .bind(&user_id)
                    .bind(db::now())
                    .execute(&mut *conn)
                    .await?;
                    Ok(())
                })
            })
            .await;
            Err(ApiError(ErrorCode::InvalidInput))
        }
    }
}

/// Stores a summary captured by Nexus as new, unreviewed company knowledge, visible to
/// people (record) and to agents (fragment) in the same transaction.
// shortcut: new records only; editing an existing one is T020.
pub async fn save_contribution(
    pool: &PgPool,
    input: ContributionInput,
) -> Result<StoredContribution, ApiError> {
    let invalid = || ApiError(ErrorCode::InvalidInput);
    let kind = match input.kind.as_str() {
        "decision" => RecordKind::Decision,
        "note" => RecordKind::Note,
        _ => return Err(invalid()),
    };
    let key = &input.idempotency_key;
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    if !valid_company_id(&input.company_id)
        || input.text.chars().count() > crate::nexus_exchange::MAX_CONTRIBUTION_CHARS
        || input.title.chars().count() > 200
        || crate::secret_filter::looks_like_secret(&input.title)
        || crate::secret_filter::looks_like_secret(&input.text)
    {
        return Err(invalid());
    }
    text(&input.title)?;
    text(&input.text)?;
    text(&input.author)?;
    let email = crate::cli_people::normalize_email(&input.person_email).ok_or_else(invalid)?;
    // Kept even when the contribution is refused, so an administrator can see who is waiting.
    let (seen_email, tool) = (email.clone(), input.author.clone());
    db::write(pool, move |conn| {
        let (email, tool) = (seen_email.clone(), tool.clone());
        Box::pin(async move { crate::cli_people::record_usage(conn, &email, &tool).await })
    })
    .await?;
    db::write(pool, move |conn| {
        let email = email.clone();
        let input = input.clone();
        let kind = kind.clone();
        Box::pin(async move {
            let user = crate::cli_people::user_for_email(conn, &email)
                .await?
                .ok_or(ApiError(ErrorCode::Forbidden))?;
            let wiki: String = sqlx::query_scalar(
                "SELECT wiki_id FROM company_compartments WHERE company_id=$1 AND receives_contributions",
            )
            .bind(&input.company_id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(ApiError(ErrorCode::NotFound))?;
            access::require_company_permission(
                conn,
                SubjectKind::User,
                &user,
                &wiki,
                &input.company_id,
                Some(&input.project_id),
                CompanyAction::Write,
                None,
                now_unix(),
            )
            .await
            .map_err(|_| ApiError(ErrorCode::Forbidden))?;
            let belongs: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id=$1 AND client_id=$2)",
            )
            .bind(&input.project_id)
            .bind(&input.client_id)
            .fetch_one(&mut *conn)
            .await?;
            if !belongs {
                return Err(ApiError(ErrorCode::NotFound));
            }
            let repeated: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM record_submissions WHERE author_id=$1 AND submission_id=$2)",
            )
            .bind(&user)
            .bind(&input.idempotency_key)
            .fetch_one(&mut *conn)
            .await?;
            if repeated {
                return Err(ApiError(ErrorCode::IdempotencyConflict));
            }

            let record = id();
            let source = id();
            let now = db::now();
            let revision = Revision {
                id: id(),
                record_id: record.clone(),
                parent_revision_id: None,
                body_markdown: input.text.clone(),
                author_id: user.clone(),
                author_agent_id: None,
                created_at: now.clone(),
                epistemic_kind: EpistemicKind::Assumption,
            };
            let hash = format!("{:x}", Sha256::digest(input.text.as_bytes()));
            sqlx::query("INSERT INTO original_sources(id,wiki_id,body,content_hash,origin_kind,origin_ref,project_id,contributor_id,received_at) VALUES($1,$2,$3,$4,'nexus_cli',$5,$6,$7,$8)")
                .bind(&source).bind(&wiki).bind(&input.text).bind(&hash).bind(&input.author).bind(&input.project_id).bind(&user).bind(&now)
                .execute(&mut *conn).await?;
            sqlx::query("INSERT INTO records(id,wiki_id,company_id,kind,title,project_id,client_id,head_revision_id,generation,state) VALUES($1,$2,$3,$4,$5,$6,$7,$8,1,'active')")
                .bind(&record).bind(&wiki).bind(&input.company_id).bind(enum_value(&kind)).bind(&input.title).bind(&input.project_id).bind(&input.client_id).bind(&revision.id)
                .execute(&mut *conn).await?;
            add_revision(conn, &revision, std::slice::from_ref(&source)).await?;
            crate::semantic_index::enqueue_revision_jobs_on(conn, &record, &revision.id).await?;
            sqlx::query("INSERT INTO record_submissions(author_id,submission_id,payload_hash,record_id) VALUES($1,$2,$3,$4)")
                .bind(&user).bind(&input.idempotency_key).bind(&hash).bind(&record)
                .execute(&mut *conn).await?;
            let projected = format!("{}\n\n{}", input.title, input.text);
            sqlx::query("INSERT INTO company_fragments(id,wiki_id,company_id,project_id,record_id,revision_id,projected_text,projection_hash,classification,created_by,created_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,'enterprise_llmwiki',$9,$10)")
                .bind(id()).bind(&wiki).bind(&input.company_id).bind(&input.project_id).bind(&record).bind(&revision.id).bind(&projected)
                .bind(format!("{:x}", Sha256::digest(projected.as_bytes()))).bind(&user).bind(&now)
                .execute(&mut *conn).await?;
            event(conn, &wiki, &user, "record_created", &record).await?;
            Ok(StoredContribution {
                status: "stored",
                record_id: record,
                revision_id: revision.id,
            })
        })
    })
    .await
}

/// Moves the contribution destination of a company to this wiki. Operator command only.
pub async fn set_receiving_compartment(
    pool: &PgPool,
    wiki_id: &str,
    company_id: &str,
) -> Result<(), ApiError> {
    let wiki = wiki_id.to_owned();
    let company = company_id.to_owned();
    db::write(pool, move |conn| {
        let wiki = wiki.clone();
        let company = company.clone();
        Box::pin(async move {
            sqlx::query("UPDATE company_compartments SET receives_contributions=false WHERE company_id=$1")
                .bind(&company)
                .execute(&mut *conn)
                .await?;
            let updated = sqlx::query("UPDATE company_compartments SET receives_contributions=true WHERE company_id=$1 AND wiki_id=$2")
                .bind(&company)
                .bind(&wiki)
                .execute(&mut *conn)
                .await?;
            if updated.rows_affected() != 1 {
                return Err(ApiError(ErrorCode::NotFound));
            }
            Ok(())
        })
    })
    .await
}
