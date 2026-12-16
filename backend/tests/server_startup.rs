mod common;

use common::postgres::IsolatedTestDb;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn fixture() -> PathBuf {
    let root = tempfile::Builder::new()
        .prefix("sipibrain-startup-")
        .tempdir()
        .unwrap()
        .keep();
    std::fs::create_dir(root.join("assets")).unwrap();
    std::fs::write(root.join("index.html"), "<div id=app>startup fixture</div>").unwrap();
    std::fs::write(root.join("assets/app.js"), "console.log('fixture')").unwrap();
    root
}

fn http(address: &str, path: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut output = String::new();
    stream.read_to_string(&mut output).unwrap();
    output
}

fn assert_no_sqlite_files(dir: &std::path::Path) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_lowercase();
        assert!(
            !name.ends_with(".db") && !name.contains(".sqlite"),
            "Unexpected SQLite file created during PostgreSQL startup: {}",
            path.display()
        );
    }
}

#[tokio::test]
async fn serve_starts_listener_serves_bundle_and_keeps_unknown_api_json() {
    let root = fixture();
    let (db, pool) = IsolatedTestDb::new_migrated().await;
    db.grant_runtime_writes(&pool).await;
    // Brain only serves its API once Nexus answers (spec 017).
    let nexus = common::FakeNexus::start().await;
    sqlx::query("UPDATE nexus_connection SET url = $1, status = 'unreachable' WHERE id = 1")
        .bind(&nexus.url)
        .execute(&pool)
        .await
        .unwrap();
    let reserved = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = reserved.local_addr().unwrap().to_string();
    drop(reserved);

    // Run HTTP server using the non-DDL runtime role to prove runtime never requires DDL.
    let child = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .args(["serve", "--bind", &address, "--static-dir"])
        .arg(&root)
        .env("SIPIBRAIN_DATABASE_URL", &db.runtime_dsn)
        .env_remove("SIPIBRAIN_DATA_DIR")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut server = Server(child);
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if TcpStream::connect(&address).is_ok() {
            break;
        }
        assert!(
            server.0.try_wait().unwrap().is_none(),
            "serve exited before opening its loopback listener"
        );
        assert!(
            Instant::now() < deadline,
            "serve did not open a loopback listener"
        );
        std::thread::sleep(Duration::from_millis(30));
    }
    let index = http(&address, "/");
    assert!(index.starts_with("HTTP/1.1 200"));
    assert!(index.contains("startup fixture"));
    let asset = http(&address, "/assets/app.js");
    assert!(asset.starts_with("HTTP/1.1 200"));
    assert!(asset.contains("console.log('fixture')"));
    for _ in 0..40 {
        let status: String = sqlx::query_scalar("SELECT status FROM nexus_connection WHERE id = 1")
            .fetch_one(&pool)
            .await
            .unwrap();
        if status == "connected" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let unknown = http(&address, "/api/unknown");
    assert!(unknown.starts_with("HTTP/1.1 404"));
    assert!(unknown.contains("application/json"));
    assert!(!unknown.contains("startup fixture"));
    let traversal = http(&address, "/../Cargo.toml");
    assert!(!traversal.contains("[package]"));
    assert_no_sqlite_files(&root);
}

#[tokio::test]
async fn serve_invalid_bundle_directory_fails_without_creating_data() {
    let root = fixture();
    let db = IsolatedTestDb::new_uninitialized(true).await;
    let result = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .args(["serve", "--bind", "127.0.0.1:0", "--static-dir"])
        .arg(root.join("absent"))
        .env("SIPIBRAIN_DATABASE_URL", &db.dsn)
        .output()
        .unwrap();
    assert!(
        !result.status.success(),
        "invalid static-dir must exit unsuccessfully"
    );
    assert_no_sqlite_files(&root);
}

#[tokio::test]
async fn cli_initializes_once_and_refuses_password_flags_and_non_loopback() {
    let root = fixture();
    let db = IsolatedTestDb::new_uninitialized(true).await;

    // Serve before init-db must fail cleanly without creating tables.
    let early = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .args(["serve", "--bind", "127.0.0.1:0", "--static-dir"])
        .arg(&root)
        .env("SIPIBRAIN_DATABASE_URL", &db.dsn)
        .output()
        .unwrap();
    assert!(!early.status.success());
    let early_stderr = String::from_utf8_lossy(&early.stderr);
    assert!(early_stderr.contains("init-db"));
    assert!(!early_stderr.contains(db.migrator_password()));

    // init-db is idempotent and creates PG schema + tower_sessions without any SQLite file.
    for _ in 0..2 {
        let output = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
            .arg("init-db")
            .env("SIPIBRAIN_DATABASE_URL", &db.dsn)
            .env_remove("SIPIBRAIN_DATA_DIR")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("Database initialized."));
    }
    assert_no_sqlite_files(&root);

    let pool = db.open_pool().await;
    let sessions_exists: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.tower_sessions')::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(sessions_exists.is_some());
    pool.close().await;

    let output = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .args([
            "create-user",
            "--username",
            "example",
            "--password",
            "fake-test-value",
        ])
        .env("SIPIBRAIN_DATABASE_URL", &db.dsn)
        .output()
        .unwrap();
    assert!(!output.status.success());

    let output = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .args(["serve", "--bind", "0.0.0.0:8080", "--static-dir"])
        .arg(&root)
        .env("SIPIBRAIN_DATABASE_URL", &db.dsn)
        .output()
        .unwrap();
    assert!(!output.status.success());
}

#[tokio::test]
async fn missing_dsn_and_missing_pgvector_fail_without_leaking_secrets() {
    let root = fixture();
    let secret = "SyntheticSuperSecretPw987654";

    // 1. Missing SIPIBRAIN_DATABASE_URL
    let missing = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .arg("init-db")
        .env_remove("SIPIBRAIN_DATABASE_URL")
        .output()
        .unwrap();
    assert!(!missing.status.success());
    let missing_err = String::from_utf8_lossy(&missing.stderr);
    assert!(missing_err.contains("SIPIBRAIN_DATABASE_URL"));

    // 2. Invalid / unreachable DSN containing a secret must never echo the password or DSN.
    let bad_dsn = format!("postgresql://user:{secret}@127.0.0.1:1/sipibrain_test");
    let bad = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .arg("init-db")
        .env("SIPIBRAIN_DATABASE_URL", &bad_dsn)
        .output()
        .unwrap();
    assert!(!bad.status.success());
    let bad_err = format!(
        "{}{}",
        String::from_utf8_lossy(&bad.stdout),
        String::from_utf8_lossy(&bad.stderr)
    );
    assert!(!bad_err.contains(secret));
    assert!(!bad_err.contains("postgresql://"));

    // 3. PostgreSQL 18 database WITHOUT pgvector extension installed -> rejected cleanly without secrets.
    let no_vector_db = IsolatedTestDb::new_uninitialized(false).await;
    let no_vec = Command::new(env!("CARGO_BIN_EXE_sipibrain"))
        .arg("init-db")
        .env("SIPIBRAIN_DATABASE_URL", &no_vector_db.dsn)
        .output()
        .unwrap();
    assert!(!no_vec.status.success());
    let no_vec_err = format!(
        "{}{}",
        String::from_utf8_lossy(&no_vec.stdout),
        String::from_utf8_lossy(&no_vec.stderr)
    );
    assert!(no_vec_err.contains("vector"));
    assert!(!no_vec_err.contains(no_vector_db.migrator_password()));
    assert!(!no_vec_err.contains("postgresql://"));
    assert_no_sqlite_files(&root);
}
