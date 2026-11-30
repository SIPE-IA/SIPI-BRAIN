#![allow(dead_code)]
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use std::{process::Command, time::Duration};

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
        let migrator = nonce();
        let runtime = nonce();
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
            &format!("POSTGRES_PASSWORD={}", nonce()),
            "-e",
            &format!("SIPIBRAIN_TEST_PG_MIGRATOR_PASSWORD={migrator}"),
            "-e",
            &format!("SIPIBRAIN_TEST_PG_RUNTIME_PASSWORD={runtime}"),
            "-e",
            "POSTGRES_USER=sipibrain_test_provision",
            "-e",
            "POSTGRES_DB=sipibrain_test",
            IMAGE,
        ])?;
        let mut instance = Self {
            id,
            token,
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
                instance.migrator = Some(
                    instance
                        .connect("sipibrain_test_migrator", &migrator)
                        .await?,
                );
                instance.runtime =
                    Some(instance.connect("sipibrain_test_runtime", &runtime).await?);
                return Ok(instance);
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        Err("Disposable PostgreSQL did not become ready".into())
    }

    async fn connect(&self, role: &str, password: &str) -> Result<PgPool, String> {
        self.verify()?;
        let binding = docker(&["port", &self.id, "5432/tcp"])?;
        let port: u16 = binding
            .strip_prefix("127.0.0.1:")
            .ok_or("Container port is not exclusively loopback")?
            .parse()
            .map_err(|_| "Invalid container port")?;
        self.verify()?;
        let options = format!(
            "postgresql://{role}:{password}@127.0.0.1:{port}/sipibrain_test?sslmode=disable"
        )
        .parse::<PgConnectOptions>()
        .map_err(|_| "Invalid fixture connection options")?;
        PgPoolOptions::new()
            .max_connections(2)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(options)
            .await
            .map_err(|_| "Could not connect to the owned fixture".into())
    }

    pub fn id(&self) -> &str {
        &self.id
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
