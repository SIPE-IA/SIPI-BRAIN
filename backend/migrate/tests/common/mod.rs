#![allow(dead_code)]

use sqlx::{
    PgPool, SqlitePool,
    postgres::{PgConnectOptions, PgPoolOptions},
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tempfile::TempDir;

const DOCKER_HOST: &str = "npipe:////./pipe/dockerDesktopLinuxEngine";
const PG_IMAGE: &str = "pgvector/pgvector:0.8.7-pg18-trixie@sha256:ab49524d18df7200b74ac9a475e1db6297fc1eb57da4c214c63d10ecc4b754fa";

fn docker(args: &[&str]) -> Result<String, String> {
    let output = Command::new("docker")
        .arg("--host")
        .arg(DOCKER_HOST)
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

pub struct DisposableTarget {
    id: String,
    token: String,
    port: u16,
    migrator_password: String,
    migrator_dsn: String,
    migrator: Option<PgPool>,
    runtime: Option<PgPool>,
    provision: Option<PgPool>,
}

impl DisposableTarget {
    pub async fn start() -> Result<Self, String> {
        let nonce = || uuid::Uuid::new_v4().simple().to_string();
        let token = nonce();
        let label = format!("sipibrain.test.owner={token}");
        let name = format!("sipi006-migrate-{token}");
        let provision_pw = nonce();
        let migrator_pw = nonce();
        let runtime_pw = nonce();
        let init = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/postgres-test-init.sql");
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
            PG_IMAGE,
        ])?;

        let mut instance = Self {
            id,
            token,
            port: 0,
            migrator_password: migrator_pw.clone(),
            migrator_dsn: String::new(),
            migrator: None,
            runtime: None,
            provision: None,
        };
        instance.verify()?;

        for _ in 0..90 {
            instance.verify()?;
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
                instance.migrator_dsn = format!(
                    "postgresql://sipibrain_test_migrator:{migrator_pw}@127.0.0.1:{port}/sipibrain_test?sslmode=disable"
                );
                instance.migrator = Some(
                    connect_pool("sipibrain_test_migrator", &migrator_pw, port).await?,
                );
                instance.runtime = Some(
                    connect_pool("sipibrain_test_runtime", &runtime_pw, port).await?,
                );
                instance.provision = Some(
                    connect_pool("sipibrain_test_provision", &provision_pw, port).await?,
                );
                return Ok(instance);
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        Err("Disposable PostgreSQL did not become ready".into())
    }

    pub fn verify(&self) -> Result<(), String> {
        if self.id.len() != 64 || !self.id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid container identity".into());
        }
        let fmt = r#"{{.Id}}|{{index .Config.Labels "sipibrain.test.owner"}}|{{.Config.Image}}"#;
        let actual = docker(&["inspect", "--format", fmt, &self.id])?;
        if actual != format!("{}|{}|{}", self.id, self.token, PG_IMAGE) {
            return Err("Disposable container identity mismatch".into());
        }
        Ok(())
    }

    pub fn migrator_dsn(&self) -> &str {
        &self.migrator_dsn
    }

    pub fn migrator_password(&self) -> &str {
        &self.migrator_password
    }

    pub fn migrator_pool(&self) -> &PgPool {
        self.migrator.as_ref().expect("migrator pool connected")
    }

    pub fn runtime_pool(&self) -> &PgPool {
        self.runtime.as_ref().expect("runtime pool connected")
    }

    pub fn provision_pool(&self) -> &PgPool {
        self.provision.as_ref().expect("provision pool connected")
    }

    pub fn cleanup(mut self) -> Result<(), String> {
        self.verify()?;
        docker(&["rm", "-f", &self.id])?;
        self.id.clear();
        Ok(())
    }
}

impl Drop for DisposableTarget {
    fn drop(&mut self) {
        if !self.id.is_empty() && self.verify().is_ok() {
            let _ = docker(&["rm", "-f", &self.id]);
        }
    }
}

async fn connect_pool(role: &str, password: &str, port: u16) -> Result<PgPool, String> {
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
        .map_err(|_| "Could not connect to owned disposable PostgreSQL".into())
}

pub struct FixtureSources {
    _tempdir: TempDir,
    pub dir: PathBuf,
}

impl FixtureSources {
    pub fn generate() -> Self {
        let tempdir = TempDir::new().expect("tempdir");
        let dir = tempdir.path().join("sources");
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/fixtures/sqlite-006/generate.py");
        let output = Command::new("python")
            .arg(&script)
            .arg(&dir)
            .output()
            .expect("run sqlite-006 generate.py");
        assert!(
            output.status.success(),
            "generate.py failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Self {
            _tempdir: tempdir,
            dir,
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
}

/// Builds a synthetic SQLite database migrated through `0021` (current `main` schema),
/// populated across both legacy 0001-0013 and extended 0014-0021 tables plus an excluded
/// `tower_sessions` table to verify full migration fidelity and session exclusion.
pub async fn build_full_0021_sqlite_source() -> (TempDir, PathBuf) {
    let tempdir = TempDir::new().expect("tempdir");
    let db_path = tempdir.path().join("full-0021.db");

    let opts = SqliteConnectOptions::new()
        .filename(&db_path)
        .create_if_missing(true);
    let pool: SqlitePool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await
        .expect("connect sqlite 0021");

    let migrations_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../migrations");
    let migrator = sqlx::migrate::Migrator::new(migrations_dir.as_path())
        .await
        .expect("load sqlite migrations 0001-0021");
    migrator.run(&pool).await.expect("apply sqlite 0001-0021");

    // Seed legacy 0001-0013 fixture data (explicit columns for records/revisions) plus 0014-0021 data.
    sqlx::raw_sql(
        r#"
        PRAGMA foreign_keys = ON;
        BEGIN;
        INSERT INTO users(id,username,password_hash,active,role,insight_technical_author) VALUES
            ('admin','synthetic-admin','not-a-password-hash',1,'admin',0),
            ('editor-a','synthetic-editor-a','not-a-password-hash',1,'programmer',0),
            ('editor-b','synthetic-editor-b','not-a-password-hash',1,'programmer',0),
            ('technical-a','synthetic-technical-a','not-a-password-hash',0,'programmer',1);
        INSERT INTO agents(id,name,port,connection_type,ready_url,nexus_status,source_origin,last_detected_at) VALUES
            ('agent-a','Synthetic A',8091,'a2a','http://127.0.0.1:8091/ready','active','sipi_nexus','2026-12-08T01:00:00Z'),
            ('agent-b','Synthetic B',NULL,'cli',NULL,'active','local_seed',NULL);
        INSERT INTO wikis(id,agent_id,name) VALUES
            ('wiki-a','agent-a','Synthetic wiki A'),
            ('wiki-b','agent-b','Synthetic wiki B');
        INSERT INTO wiki_assignments VALUES
            ('editor-a','wiki-a','admin','2026-01-01T00:00:00Z'),
            ('editor-b','wiki-b','admin','2026-01-01T00:00:00Z');
        INSERT INTO clients VALUES ('client-a','Synthetic client A'), ('client-b','Synthetic client B');
        INSERT INTO projects VALUES
            ('project-a','Synthetic project A','client-a'),
            ('project-b','Synthetic project B','client-b');

        INSERT INTO company_permission_managers VALUES
            ('admin','2026-01-01T00:00:00Z','desig-001',1);
        INSERT INTO company_compartments VALUES
            ('comp-a','wiki-a','acme','Acme Synthetic','2026-01-01T00:00:00Z');

        INSERT INTO records(id,wiki_id,kind,title,project_id,client_id,head_revision_id,generation,state,company_id) VALUES
            ('r-020','wiki-a','rfd','Synthetic requisito: sofá','project-a','client-a','rev-020-2',2,'active','acme'),
            ('r-010','wiki-a','note','Synthetic note',NULL,NULL,'rev-010-1',1,'active',NULL);
        INSERT INTO revisions(id,record_id,parent_revision_id,body_markdown,author_id,created_at,epistemic_kind,author_agent_id) VALUES
            ('rev-010-1','r-010',NULL,'Synthetic note body','editor-a','2026-01-01T00:01:00Z','assumption',NULL),
            ('rev-020-1','r-020',NULL,'Synthetic RFD v1','editor-a','2026-01-01T00:01:00Z','verified_fact','agent-a'),
            ('rev-020-2','r-020','rev-020-1','Synthetic RFD v2','technical-a','2026-01-01T00:02:00Z','verified_fact','agent-a');

        INSERT INTO original_sources VALUES
            ('src-a','wiki-a','Synthetic source body','508fa1f582e5d1bf16df2a005a5b2d5e76f7f114e7dae9291499786efad72841','document','fixture:doc-a','project-a','editor-a','2026-01-01T00:00:00Z');
        INSERT INTO source_references VALUES ('rev-020-2','src-a',NULL);
        INSERT INTO knowledge_reviews VALUES (6,'rev-020-2','verified','editor-a','2026-01-01T00:04:00Z','');
        INSERT INTO wiki_events VALUES (23,'ev-023','wiki-a','editor-a','record_created','r-020','2026-01-01T00:01:00Z');

        INSERT INTO insight_principals VALUES ('agent-a','technical-a');
        INSERT INTO insight_grants VALUES ('agent-a','client-a','project-a',1,1);
        INSERT INTO insight_tasks VALUES ('task-a','agent-a','wiki-a','client-a','project-a','["synthetic-model"]',42);
        INSERT INTO insight_record_tasks VALUES ('r-020','task-a','rev-020-2');

        INSERT INTO secret_reservations VALUES ('admin','sec-1','target-ref-1','created');
        INSERT INTO company_permissions VALUES
            ('cperm-1','agent','agent-a','wiki-a','acme','project-a','export','audit','admin',100,200,NULL);
        INSERT INTO company_fragments VALUES
            ('frag-1','wiki-a','acme','project-a','r-020','rev-020-2','Projected fragment','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','enterprise_llmwiki','editor-a','2026-01-01T00:05:00Z');
        INSERT INTO nexus_exchange_decisions VALUES
            ('dec-1','req-1','ctx-1','agent-a','wiki-a','agent-b','acme','project-a','sync','["frag-1"]','bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb','auth-1',100,200,NULL);
        INSERT INTO nexus_deliveries VALUES
            ('del-1','req-1','ctx-1','dec-1','agent-b','bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb','confirmed','evt-1','conv-1','sig-1',150,150);
        INSERT INTO private_experiences VALUES
            ('exp-1','agent-a','acme','project-a','Synthetic exp','Operational guideline','decision','local','ref-exp-1','editor-a','2026-01-01T00:06:00Z','active','verified');
        INSERT INTO global_publication_approvers VALUES
            ('admin','2026-01-01T00:00:00Z','gpa-1',1);
        INSERT INTO global_pattern_candidates VALUES
            ('cand-1','Pattern 1','Generalized body','verified_fact','editor-a','2026-01-01T00:07:00Z',0,'approved','Sanitized','pat-1');
        INSERT INTO global_publication_decisions VALUES
            ('gdec-1','cand-1','admin','approved','Looks clean','2026-01-01T00:08:00Z');
        INSERT INTO global_patterns VALUES
            ('pat-1','Pattern 1','Generalized body','verified_fact','2026-01-01T00:08:00Z','admin','approved',1);
        UPDATE layer_governance_rules
            SET criteria_summary = 'Customized governance rule', updated_by = 'admin', updated_at = '2026-12-08T02:00:00Z'
            WHERE layer_key = 'llmwiki_company';
        INSERT INTO nexus_detection_config VALUES
            (1,'C:/synthetic/nexus','C:/synthetic/nexus/data','C:/synthetic/nexus/data/registry.db','2026-12-08T01:00:00Z','ok',NULL,1,0,0,1,'admin','2026-12-08T01:00:00Z');
        INSERT INTO insight_human_project_permissions VALUES
            ('editor-a','wiki-a','client-a','project-a','admin','2026-01-01T00:00:00Z',NULL,1);
        INSERT INTO insight_pending_questions VALUES
            ('pq-1','task-a','wiki-a','client-a','project-a','technical-a','sub-pq-1','cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc','Pending clarification?','rfd:sec-1','2026-01-01T00:09:00Z','pending');
        INSERT INTO insight_decision_disputes VALUES
            ('disp-1','r-020','rev-020-2','task-a','wiki-a','client-a','project-a','technical-a','sub-disp-1','dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd','["src-a"]','["src-a"]','Synthetic dispute note','2026-01-01T00:10:00Z','open');
        INSERT INTO insight_revision_submissions VALUES
            ('technical-a','sub-rev-1','eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee','r-020','dispute_recorded',NULL,'disp-1','task-a');

        -- Excluded transient session table: must NOT be rejected and must NOT be imported.
        CREATE TABLE tower_sessions (
            id TEXT PRIMARY KEY,
            data BLOB NOT NULL,
            expiry_date INTEGER NOT NULL
        );
        INSERT INTO tower_sessions VALUES ('old-session-id', X'AABB', 9999999999);
        COMMIT;
        "#,
    )
    .execute(&pool)
    .await
    .expect("seed 0021 sqlite source");

    pool.close().await;
    (tempdir, db_path)
}
