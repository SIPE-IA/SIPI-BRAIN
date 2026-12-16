use crate::{
    config,
    models::{ApiError, ErrorCode, RecordQuery},
};
use sqlx::{
    PgConnection, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgRow},
};
use std::time::Duration;
use tower_sessions_sqlx_store::PostgresStore;

pub const BUSINESS_WRITE_LOCK_KEY: i64 = 5_999_416_288_937_836_545;
static PG_MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations/postgres");

pub fn session_store(pool: &PgPool) -> PostgresStore {
    PostgresStore::new(pool.clone())
        .with_schema_name("public")
        .expect("valid public schema name")
        .with_table_name("tower_sessions")
        .expect("valid tower_sessions table name")
}

async fn connect_pool(dsn: &str) -> Result<PgPool, String> {
    let valid = config::validate_database_url(dsn)?;
    let options = valid
        .parse::<PgConnectOptions>()
        .map_err(|_| "SIPIBRAIN_DATABASE_URL is not a valid PostgreSQL connection string.".to_owned())?;
    PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(options)
        .await
        .map_err(|_| "Could not connect to PostgreSQL configured in SIPIBRAIN_DATABASE_URL.".to_owned())
}

pub async fn verify_pg_and_pgvector(pool: &PgPool) -> Result<(), String> {
    let version_num: String = sqlx::query_scalar("SELECT current_setting('server_version_num')::text")
        .fetch_one(pool)
        .await
        .map_err(|_| "Failed verifying PostgreSQL server version.".to_owned())?;
    let major = version_num.parse::<i64>().unwrap_or(0) / 10_000;
    if major < 18 {
        return Err("PostgreSQL 18 or newer is required.".into());
    }
    let ext: Option<(String, f64)> = sqlx::query_as(
        "SELECT extversion::text, ('[1,0]'::vector <-> '[0,0]'::vector)::double precision
         FROM pg_extension
         WHERE extname = 'vector'",
    )
    .fetch_optional(pool)
    .await
    .map_err(|_| "Failed verifying pgvector extension in PostgreSQL.".to_owned())?;
    let Some((ver, dist)) = ext else {
        return Err("Required PostgreSQL extension 'vector' (pgvector 0.8.x) is not installed.".into());
    };
    if !ver.starts_with("0.8.") || (dist - 1.0).abs() > f64::EPSILON {
        return Err("PostgreSQL extension 'vector' must be a functional 0.8.x version.".into());
    }
    Ok(())
}

/// Initialization-only connection: verifies PostgreSQL 18 + pgvector and applies
/// business migrations and the `public.tower_sessions` store schema.
pub async fn init_db(dsn: &str) -> Result<PgPool, String> {
    let pool = connect_pool(dsn).await?;
    verify_pg_and_pgvector(&pool).await?;
    migrate(&pool)
        .await
        .map_err(|_| "Database schema initialization failed.".to_owned())?;
    Ok(pool)
}

/// Runtime-only connection: verifies PostgreSQL 18, pgvector, and initialized schema
/// without running any DDL, allowing non-DDL runtime roles to operate cleanly.
pub async fn open_runtime(dsn: &str) -> Result<PgPool, String> {
    let pool = connect_pool(dsn).await?;
    verify_pg_and_pgvector(&pool).await?;
    verify_runtime_schema(&pool).await?;
    Ok(pool)
}

pub async fn verify_runtime_schema(pool: &PgPool) -> Result<(), String> {
    let (users_reg, sessions_reg): (Option<String>, Option<String>) = sqlx::query_as(
        "SELECT to_regclass('public.users')::text, to_regclass('public.tower_sessions')::text",
    )
    .fetch_one(pool)
    .await
    .map_err(|_| "Failed verifying initialized PostgreSQL schema.".to_owned())?;
    let nexus_reg: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.nexus_connection')::text")
            .fetch_one(pool)
            .await
            .map_err(|_| "Failed verifying initialized PostgreSQL schema.".to_owned())?;
    if users_reg.is_none() || sessions_reg.is_none() || nexus_reg.is_none() {
        return Err("PostgreSQL schema is not initialized; run `sipibrain init-db` first.".into());
    }
    Ok(())
}

/// Runs PostgreSQL business migrations and installs the `public.tower_sessions` table.
/// Intended exclusively for `init-db` and isolated test setup (never normal HTTP runtime).
pub async fn migrate(pool: &PgPool) -> Result<(), ApiError> {
    PG_MIGRATOR
        .run(pool)
        .await
        .map_err(|_| ApiError(ErrorCode::InternalError))?;
    // Install the tower-sessions-sqlx-store table directly in `public` without issuing
    // `CREATE SCHEMA`, which least-privilege migrator roles are not granted on the database.
    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS "public"."tower_sessions" (
            id TEXT PRIMARY KEY NOT NULL,
            data BYTEA NOT NULL,
            expiry_date TIMESTAMPTZ NOT NULL
        )"#,
    )
    .execute(pool)
    .await
    .map_err(|_| ApiError(ErrorCode::InternalError))?;
    Ok(())
}

pub fn now() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .expect("UTC timestamp is representable")
}

/// The caller must authorize the wiki in this same transaction before searching.
pub(crate) async fn search_records(
    conn: &mut PgConnection,
    wiki: &str,
    filters: &RecordQuery,
    limit: u32,
) -> Result<Vec<PgRow>, sqlx::Error> {
    sqlx::query(
        "SELECT r.* FROM records r JOIN wikis w ON w.id = r.wiki_id
         WHERE r.wiki_id = $1
           AND ($2::text IS NULL OR w.agent_id = $2)
           AND ($3::text IS NULL OR r.client_id = $3)
           AND ($4::text IS NULL OR r.project_id = $4)
           AND ($5::text IS NULL OR strpos(lower(r.title), lower($5)) > 0 OR EXISTS (
                 SELECT 1 FROM revisions v WHERE v.record_id = r.id
                   AND v.id = r.head_revision_id AND strpos(lower(v.body_markdown), lower($5)) > 0
           ))
         ORDER BY r.id COLLATE \"C\" LIMIT $6 OFFSET $7",
    )
    .bind(wiki)
    .bind(filters.agent_id.as_deref())
    .bind(filters.client_id.as_deref())
    .bind(filters.project_id.as_deref())
    .bind(filters.q.as_deref())
    .bind(i64::from(limit))
    .bind(i64::from(filters.offset.unwrap_or(0)))
    .fetch_all(conn)
    .await
}

/// The caller must authorize the wiki in this same transaction before searching.
/// Excludes company-scoped records when the user lacks an active read permission.
pub(crate) async fn search_records_for_user(
    conn: &mut PgConnection,
    wiki: &str,
    user_id: &str,
    now: i64,
    filters: &RecordQuery,
    limit: u32,
) -> Result<Vec<PgRow>, sqlx::Error> {
    sqlx::query(
        "SELECT r.* FROM records r JOIN wikis w ON w.id = r.wiki_id
         WHERE r.wiki_id = $1
           AND ($2::text IS NULL OR w.agent_id = $2)
           AND ($3::text IS NULL OR r.client_id = $3)
           AND ($4::text IS NULL OR r.project_id = $4)
           AND ($5::text IS NULL OR strpos(lower(r.title), lower($5)) > 0 OR EXISTS (
                 SELECT 1 FROM revisions v WHERE v.record_id = r.id
                   AND v.id = r.head_revision_id AND strpos(lower(v.body_markdown), lower($5)) > 0
           ))
           AND (
             r.company_id IS NULL OR EXISTS (
               SELECT 1 FROM company_permissions p
               WHERE p.subject_kind = 'user'
                 AND p.subject_id = $8
                 AND p.wiki_id = r.wiki_id
                 AND p.company_id = r.company_id
                 AND p.action = 'read'
                 AND p.revoked_at IS NULL
                 AND (p.expires_at IS NULL OR p.expires_at > $9)
                 AND (p.project_id IS NULL OR p.project_id = r.project_id)
             )
           )
         ORDER BY r.id COLLATE \"C\" LIMIT $6 OFFSET $7",
    )
    .bind(wiki)
    .bind(filters.agent_id.as_deref())
    .bind(filters.client_id.as_deref())
    .bind(filters.project_id.as_deref())
    .bind(filters.q.as_deref())
    .bind(i64::from(limit))
    .bind(i64::from(filters.offset.unwrap_or(0)))
    .bind(user_id)
    .bind(now)
    .fetch_all(conn)
    .await
}

type WriteFuture<'a, T> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, ApiError>> + Send + 'a>>;

/// Serializes all business writers with a PostgreSQL transaction-scoped advisory lock.
/// Retries only pre-commit lock/contention failures; never blindly retries an uncertain COMMIT.
pub async fn write<T, F>(pool: &PgPool, mut operation: F) -> Result<T, ApiError>
where
    F: for<'a> FnMut(&'a mut PgConnection) -> WriteFuture<'a, T>,
{
    for attempt in 0..3 {
        let mut tx = match pool.begin().await {
            Ok(tx) => tx,
            Err(error) => {
                let api_err = ApiError::from(error);
                if matches!(api_err, ApiError(ErrorCode::StorageBusy)) && attempt < 2 {
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    continue;
                }
                return Err(api_err);
            }
        };

        let lock_res: Result<(), sqlx::Error> = async {
            sqlx::query("SET LOCAL lock_timeout = '400ms'")
                .execute(&mut *tx)
                .await?;
            sqlx::query("SELECT pg_advisory_xact_lock($1)")
                .bind(BUSINESS_WRITE_LOCK_KEY)
                .execute(&mut *tx)
                .await?;
            Ok(())
        }
        .await;

        if let Err(error) = lock_res {
            let _ = tx.rollback().await;
            let api_err = ApiError::from(error);
            if matches!(api_err, ApiError(ErrorCode::StorageBusy)) && attempt < 2 {
                tokio::time::sleep(Duration::from_millis(30)).await;
                continue;
            }
            return Err(api_err);
        }

        match operation(&mut tx).await {
            Ok(value) => {
                // Never retry on uncertain commit failure.
                return tx.commit().await.map(|_| value).map_err(ApiError::from);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                if matches!(error, ApiError(ErrorCode::StorageBusy)) && attempt < 2 {
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    continue;
                }
                return Err(error);
            }
        }
    }
    Err(ApiError(ErrorCode::StorageBusy))
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        let code = match &error {
            sqlx::Error::Database(e)
                if matches!(e.code().as_deref(), Some("55P03" | "40P01" | "40001" | "53300")) =>
            {
                ErrorCode::StorageBusy
            }
            sqlx::Error::PoolTimedOut => ErrorCode::StorageBusy,
            _ => ErrorCode::InternalError,
        };
        Self(code)
    }
}
