#![allow(dead_code)]
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use std::{
    process::Command,
    sync::{Arc, Mutex, OnceLock, Weak},
    time::Duration,
};

const HOST: &str = "npipe:////./pipe/dockerDesktopLinuxEngine";
const IMAGE: &str = "pgvector/pgvector:0.8.7-pg18-trixie@sha256:ab49524d18df7200b74ac9a475e1db6297fc1eb57da4c214c63d10ecc4b754fa";

fn docker(args: &[&str]) -> Result<String, String> {
    let output = Command::new("docker")
        .arg("--host")
        .arg(HOST)
        .args(args)
        .env_remove("DOCKER_CONTEXT")
        .env_remove("DOCKER_HOST")
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub struct DisposablePostgres {
    id: String,
    token: String,
    port: u16,
    provision_pw: String,
    migrator_pw: String,
    runtime_pw: String,
    provision: Option<PgPool>,
    migrator: Option<PgPool>,
    runtime: Option<PgPool>,
}

impl DisposablePostgres {
    pub fn from_dsn(_: &str) -> Result<Self, String> {
        Err("External database targets are not accepted".into())
    }

    pub async fn start() -> Result<Self, String> {
        Self::start_with(|_| Ok(())).await
    }

    pub async fn start_with(
        after_create: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<Self, String> {
        let nonce = || uuid::Uuid::new_v4().simple().to_string();
        let token = nonce();
        let label = format!("sipibrain.test.owner={token}");
        let name = format!("sipi006-t003-{token}");
        let provision_pw = nonce();
        let migrator_pw = nonce();
        let runtime_pw = nonce();
        let init = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../scripts/postgres-test-init.sql");
        let mount = format!(
            "type=bind,source={},target=/docker-entrypoint-initdb.d/10-sipibrain-test.sql,readonly",
            init.display()
        );
        let id = docker(&[
            "run",
            "-d",
            "--rm",
            "--pull=never",
            "--name",
            &name,
            "--label",
            &label,
            "-p",
            "127.0.0.1::5432",
            "--mount",
            &mount,
            "-e",
            &format!("POSTGRES_PASSWORD={provision_pw}"),
            "-e",
            &format!("SIPIBRAIN_TEST_PG_MIGRATOR_PASSWORD={migrator_pw}"),
            "-e",
            &format!("SIPIBRAIN_TEST_PG_RUNTIME_PASSWORD={runtime_pw}"),
            "-e",
            "POSTGRES_USER=sipibrain_test_provision",
            "-e",
            "POSTGRES_DB=sipibrain_test",
            IMAGE,
        ])?;
        let mut instance = Self {
            id,
            token,
            port: 0,
            provision_pw: provision_pw.clone(),
            migrator_pw: migrator_pw.clone(),
            runtime_pw: runtime_pw.clone(),
            provision: None,
            migrator: None,
            runtime: None,
        };
        instance.verify()?;
        after_create(&instance.id)?;
        for _ in 0..90 {
            instance.verify()?;
            // TCP becomes available only after the socket-only initialization server stops.
            if docker(&[
                "exec",
                &instance.id,
                "pg_isready",
                "-h",
                "127.0.0.1",
                "-U",
                "sipibrain_test_provision",
                "-d",
                "sipibrain_test",
            ])
            .is_ok()
            {
                let binding = docker(&["port", &instance.id, "5432/tcp"])?;
                let port: u16 = binding
                    .strip_prefix("127.0.0.1:")
                    .ok_or("Container port is not exclusively loopback")?
                    .parse()
                    .map_err(|_| "Invalid container port")?;
                instance.port = port;
                instance.provision = Some(
                    instance
                        .connect_db("sipibrain_test_provision", &provision_pw, "sipibrain_test")
                        .await?,
                );
                instance.migrator = Some(
                    instance
                        .connect_db("sipibrain_test_migrator", &migrator_pw, "sipibrain_test")
                        .await?,
                );
                instance.runtime = Some(
                    instance
                        .connect_db("sipibrain_test_runtime", &runtime_pw, "sipibrain_test")
                        .await?,
                );
                return Ok(instance);
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        Err("Disposable PostgreSQL did not become ready".into())
    }

    pub fn dsn_for(&self, role: &str, password: &str, database: &str) -> String {
        format!(
            "postgresql://{role}:{password}@127.0.0.1:{}/{database}?sslmode=disable",
            self.port
        )
    }

    pub fn migrator_dsn(&self) -> String {
        self.dsn_for(
            "sipibrain_test_migrator",
            &self.migrator_pw,
            "sipibrain_test",
        )
    }

    pub fn runtime_dsn(&self) -> String {
        self.dsn_for("sipibrain_test_runtime", &self.runtime_pw, "sipibrain_test")
    }

    pub fn migrator_password(&self) -> &str {
        &self.migrator_pw
    }

    pub fn runtime_password(&self) -> &str {
        &self.runtime_pw
    }

    async fn connect_db(
        &self,
        role: &str,
        password: &str,
        database: &str,
    ) -> Result<PgPool, String> {
        self.verify()?;
        let options = self
            .dsn_for(role, password, database)
            .parse::<PgConnectOptions>()
            .map_err(|_| "Invalid fixture connection options")?;
        PgPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(options)
            .await
            .map_err(|_| "Could not connect to the owned fixture".into())
    }

    pub async fn create_database(
        &self,
        with_pgvector: bool,
    ) -> Result<(String, String, String), String> {
        let db_name = format!("sipi_t_{}", uuid::Uuid::new_v4().simple());
        // Connect on the caller's live Tokio runtime so concurrent #[tokio::test] runtimes
        // never reuse a pool owned by an earlier test's shut-down runtime.
        let provision = self
            .connect_db(
                "sipibrain_test_provision",
                &self.provision_pw,
                "sipibrain_test",
            )
            .await?;
        let create_res = sqlx::query(&format!("CREATE DATABASE \"{db_name}\""))
            .execute(&provision)
            .await
            .map_err(|e| format!("Failed creating isolated test DB: {e}"));
        provision.close().await;
        create_res?;

        let db_prov = self
            .connect_db("sipibrain_test_provision", &self.provision_pw, &db_name)
            .await?;
        sqlx::raw_sql(&format!(
            "REVOKE ALL ON DATABASE \"{db_name}\" FROM PUBLIC;
             REVOKE ALL ON SCHEMA public FROM PUBLIC;
             GRANT CONNECT ON DATABASE \"{db_name}\" TO sipibrain_test_migrator, sipibrain_test_runtime;
             GRANT USAGE ON SCHEMA public TO sipibrain_test_migrator, sipibrain_test_runtime;
             GRANT CREATE ON SCHEMA public TO sipibrain_test_migrator;"
        ))
        .execute(&db_prov)
        .await
        .map_err(|e| format!("Failed configuring isolated test DB permissions: {e}"))?;
        if with_pgvector {
            sqlx::query("CREATE EXTENSION vector WITH SCHEMA public VERSION '0.8.7'")
                .execute(&db_prov)
                .await
                .map_err(|e| format!("Failed installing pgvector in isolated test DB: {e}"))?;
        }
        db_prov.close().await;

        let migrator_dsn = self.dsn_for("sipibrain_test_migrator", &self.migrator_pw, &db_name);
        let runtime_dsn = self.dsn_for("sipibrain_test_runtime", &self.runtime_pw, &db_name);
        Ok((db_name, migrator_dsn, runtime_dsn))
    }

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn provision_pool(&self) -> &PgPool {
        self.provision
            .as_ref()
            .expect("provision pool is connected")
    }
    pub fn pool(&self) -> &PgPool {
        self.migrator.as_ref().expect("fixture is connected")
    }
    pub fn runtime_pool(&self) -> &PgPool {
        self.runtime.as_ref().expect("fixture is connected")
    }

    pub fn verify(&self) -> Result<(), String> {
        if self.id.len() != 64 || !self.id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid container identity".into());
        }
        let format = r#"{{.Id}}|{{index .Config.Labels "sipibrain.test.owner"}}|{{.Config.Image}}"#;
        let actual = docker(&["inspect", "--format", format, &self.id])?;
        if actual != format!("{}|{}|{}", self.id, self.token, IMAGE) {
            return Err("Disposable container identity mismatch".into());
        }
        Ok(())
    }

    pub fn cleanup(mut self) -> Result<(), String> {
        self.verify()?;
        docker(&["rm", "-f", &self.id])?;
        self.id.clear();
        Ok(())
    }
}

impl Drop for DisposablePostgres {
    fn drop(&mut self) {
        if !self.id.is_empty() && self.verify().is_ok() {
            if let Err(error) = docker(&["rm", "-f", &self.id]) {
                eprintln!("Fixture cleanup failed for {}: {error}", self.id);
            }
        }
    }
}

pub fn container_exists(id: &str) -> Result<bool, String> {
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid container identity".into());
    }
    Ok(docker(&["ps", "-aq", "--no-trunc"])?
        .lines()
        .any(|line| line == id))
}

static SHARED_CLUSTER: OnceLock<Mutex<Weak<DisposablePostgres>>> = OnceLock::new();
static START_GATE: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn shared_cluster() -> Result<Arc<DisposablePostgres>, String> {
    let slot = SHARED_CLUSTER.get_or_init(|| Mutex::new(Weak::new()));
    if let Some(existing) = slot.lock().unwrap().upgrade() {
        return Ok(existing);
    }
    let gate = START_GATE.get_or_init(|| tokio::sync::Mutex::new(()));
    let _guard = gate.lock().await;
    if let Some(existing) = slot.lock().unwrap().upgrade() {
        return Ok(existing);
    }
    let started = Arc::new(DisposablePostgres::start().await?);
    *slot.lock().unwrap() = Arc::downgrade(&started);
    Ok(started)
}

/// An isolated PostgreSQL database inside a process-scoped disposable Docker container.
/// Automatically tears down the container when the last active `IsolatedTestDb` in the process drops.
#[derive(Clone)]
pub struct IsolatedTestDb {
    _cluster: Arc<DisposablePostgres>,
    pub db_name: String,
    pub dsn: String,
    pub runtime_dsn: String,
}

impl IsolatedTestDb {
    pub async fn new_migrated() -> (Self, PgPool) {
        let cluster = shared_cluster()
            .await
            .expect("start disposable PostgreSQL cluster");
        let (db_name, dsn, runtime_dsn) = cluster
            .create_database(true)
            .await
            .expect("create isolated test database");
        let pool = sipibrain::db::init_db(&dsn)
            .await
            .expect("initialize isolated test database");
        (
            Self {
                _cluster: cluster,
                db_name,
                dsn,
                runtime_dsn,
            },
            pool,
        )
    }

    pub async fn new_uninitialized(with_pgvector: bool) -> Self {
        let cluster = shared_cluster()
            .await
            .expect("start disposable PostgreSQL cluster");
        let (db_name, dsn, runtime_dsn) = cluster
            .create_database(with_pgvector)
            .await
            .expect("create isolated test database");
        Self {
            _cluster: cluster,
            db_name,
            dsn,
            runtime_dsn,
        }
    }

    pub async fn open_pool(&self) -> PgPool {
        sipibrain::db::open_runtime(&self.dsn)
            .await
            .expect("reopen isolated test database")
    }

    pub async fn grant_runtime_writes(&self, migrator_pool: &PgPool) {
        sqlx::raw_sql(
            "GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO sipibrain_test_runtime;
             GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO sipibrain_test_runtime;
             REVOKE ALL ON TABLE migration_cutover_state FROM sipibrain_test_runtime;
             REVOKE ALL ON TABLE _sqlx_migrations FROM sipibrain_test_runtime;",
        )
        .execute(migrator_pool)
        .await
        .expect("grant runtime privileges on isolated test database");
    }

    pub fn migrator_password(&self) -> &str {
        self._cluster.migrator_password()
    }
}
