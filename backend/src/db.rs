use crate::models::{ApiError, ErrorCode, RecordQuery};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use std::{path::Path, time::Duration};

pub async fn open(path: &Path) -> Result<SqlitePool, ApiError> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_millis(150));
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;
    migrate(&pool).await?;
    Ok(pool)
}
pub async fn migrate(pool: &SqlitePool) -> Result<(), ApiError> {
    sqlx::migrate!()
        .run(pool)
        .await
        .map_err(|_| ApiError(ErrorCode::InternalError))
}
pub fn now() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .expect("UTC timestamp is representable")
}

/// The caller must authorize the wiki in this same transaction before searching.
#[cfg(feature = "spec001-exchange-contract")]
pub(crate) async fn search_records(
    conn: &mut sqlx::SqliteConnection,
    wiki: &str,
    filters: &RecordQuery,
    limit: u32,
) -> Result<Vec<sqlx::sqlite::SqliteRow>, sqlx::Error> {
    sqlx::query(
        "SELECT r.* FROM records r JOIN wikis w ON w.id = r.wiki_id
         WHERE r.wiki_id = ?1
           AND (?2 IS NULL OR w.agent_id = ?2)
           AND (?3 IS NULL OR r.client_id = ?3)
           AND (?4 IS NULL OR r.project_id = ?4)
           AND (?5 IS NULL OR instr(lower(r.title), lower(?5)) > 0 OR EXISTS (
                 SELECT 1 FROM revisions v WHERE v.record_id = r.id
                   AND v.id = r.head_revision_id AND instr(lower(v.body_markdown), lower(?5)) > 0
           ))
         ORDER BY r.id LIMIT ?6 OFFSET ?7",
    )
    .bind(wiki)
    .bind(filters.agent_id.as_deref())
    .bind(filters.client_id.as_deref())
    .bind(filters.project_id.as_deref())
    .bind(filters.q.as_deref())
    .bind(limit)
    .bind(filters.offset.unwrap_or(0))
    .fetch_all(conn)
    .await
}

/// The caller must authorize the wiki in this same transaction before searching.
/// Excludes company-scoped records when the user lacks an active read permission.
pub(crate) async fn search_records_for_user(
    conn: &mut sqlx::SqliteConnection,
    wiki: &str,
    user_id: &str,
    now: i64,
    filters: &RecordQuery,
    limit: u32,
) -> Result<Vec<sqlx::sqlite::SqliteRow>, sqlx::Error> {
    sqlx::query(
        "SELECT r.* FROM records r JOIN wikis w ON w.id = r.wiki_id
         WHERE r.wiki_id = ?1
           AND (?2 IS NULL OR w.agent_id = ?2)
           AND (?3 IS NULL OR r.client_id = ?3)
           AND (?4 IS NULL OR r.project_id = ?4)
           AND (?5 IS NULL OR instr(lower(r.title), lower(?5)) > 0 OR EXISTS (
                 SELECT 1 FROM revisions v WHERE v.record_id = r.id
                   AND v.id = r.head_revision_id AND instr(lower(v.body_markdown), lower(?5)) > 0
           ))
           AND (
             r.company_id IS NULL OR EXISTS (
               SELECT 1 FROM company_permissions p
               WHERE p.subject_kind = 'user'
                 AND p.subject_id = ?8
                 AND p.wiki_id = r.wiki_id
                 AND p.company_id = r.company_id
                 AND p.action = 'read'
                 AND p.revoked_at IS NULL
                 AND (p.expires_at IS NULL OR p.expires_at > ?9)
                 AND (p.project_id IS NULL OR p.project_id = r.project_id)
             )
           )
         ORDER BY r.id LIMIT ?6 OFFSET ?7",
    )
    .bind(wiki)
    .bind(filters.agent_id.as_deref())
    .bind(filters.client_id.as_deref())
    .bind(filters.project_id.as_deref())
    .bind(filters.q.as_deref())
    .bind(limit)
    .bind(filters.offset.unwrap_or(0))
    .bind(user_id)
    .bind(now)
    .fetch_all(conn)
    .await
}

type WriteFuture<'a, T> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, ApiError>> + Send + 'a>>;

pub async fn write<T, F>(pool: &SqlitePool, mut operation: F) -> Result<T, ApiError>
where
    F: for<'a> FnMut(&'a mut sqlx::SqliteConnection) -> WriteFuture<'a, T>,
{
    for attempt in 0..3 {
        let result = match pool.begin_with("BEGIN IMMEDIATE").await {
            Ok(mut tx) => match operation(&mut tx).await {
                Ok(value) => tx.commit().await.map(|_| value).map_err(ApiError::from),
                Err(error) => {
                    let _ = tx.rollback().await;
                    Err(error)
                }
            },
            Err(error) => Err(ApiError::from(error)),
        };
        match result {
            Err(ApiError(ErrorCode::StorageBusy)) if attempt < 2 => {
                tokio::time::sleep(Duration::from_millis(30)).await
            }
            other => return other,
        }
    }
    Err(ApiError(ErrorCode::StorageBusy))
}
impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        let code = match &error {
            sqlx::Error::Database(e)
                if matches!(e.code().as_deref(), Some("5" | "6" | "261" | "517")) =>
            {
                ErrorCode::StorageBusy
            }
            sqlx::Error::PoolTimedOut => ErrorCode::StorageBusy,
            _ => ErrorCode::InternalError,
        };
        Self(code)
    }
}
