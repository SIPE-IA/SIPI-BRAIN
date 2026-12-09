mod common;
use common::postgres;

#[tokio::test]
async fn isolated_sqlx_connections_and_drop_cleanup() {
    assert!(postgres::DisposablePostgres::from_dsn("postgres://localhost/production").is_err());
    let first = postgres::DisposablePostgres::start().await.unwrap();
    let second = postgres::DisposablePostgres::start().await.unwrap();
    let id = first.id().to_owned();
    let version: String = sqlx::query_scalar("SELECT extversion FROM pg_extension WHERE extname = 'vector'")
        .fetch_one(first.runtime_pool()).await.unwrap();
    assert_eq!(version, "0.8.7");
    let denied = sqlx::query("CREATE TABLE public.forbidden_probe (id INTEGER)")
        .execute(first.runtime_pool()).await.unwrap_err();
    assert_eq!(denied.as_database_error().unwrap().code().as_deref(), Some("42501"));
    sqlx::query("CREATE TABLE synthetic_probe (id INTEGER)").execute(first.pool()).await.unwrap();
    let exists: Option<String> = sqlx::query_scalar("SELECT to_regclass('public.synthetic_probe')::text")
        .fetch_one(second.pool()).await.unwrap();
    assert!(exists.is_none());
    drop(first);
    assert!(!postgres::container_exists(&id).unwrap());
    second.verify().unwrap();
    second.cleanup().unwrap();
}

#[test]
fn failures_release_owned_container() {
    let id = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let copy = id.clone();
    let _ = std::panic::catch_unwind(|| {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let target = postgres::DisposablePostgres::start().await.unwrap();
            *copy.lock().unwrap() = target.id().to_owned();
            panic!("synthetic failure");
        });
    });
    assert!(!postgres::container_exists(&id.lock().unwrap()).unwrap());
}

#[tokio::test]
async fn startup_error_releases_only_the_owned_container() {
    let sibling = postgres::DisposablePostgres::start().await.unwrap();
    let mut id = String::new();
    let failure = postgres::DisposablePostgres::start_with(|created| {
        id = created.to_owned();
        Err("synthetic startup failure".into())
    }).await;
    assert_eq!(failure.err().as_deref(), Some("synthetic startup failure"));
    assert!(!postgres::container_exists(&id).unwrap());
    sibling.verify().unwrap();
    sibling.cleanup().unwrap();
}