//! Live three-process acceptance test for Spec 001 T085 (SC-008):
//! Runs REAL SIPI-brain (Rust), REAL SIPI Nexus (Python/A2A), and REAL SIPI Estimador (Python/FastAPI)
//! on loopback (127.0.0.1) with disposable PostgreSQL 18, disposable Ed25519 keys, and synthetic data only.

mod common;

use common::postgres::IsolatedTestDb;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

struct KillOnDrop(Child);
impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_loopback_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn sha256_hex(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn decode_chunked(mut body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let Some(pos) = body.windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_str = std::str::from_utf8(&body[..pos])
            .unwrap_or("0")
            .split(';')
            .next()
            .unwrap_or("0")
            .trim();
        let Ok(len) = usize::from_str_radix(size_str, 16) else {
            break;
        };
        body = &body[pos + 2..];
        if len == 0 || body.len() < len {
            break;
        }
        out.extend_from_slice(&body[..len]);
        body = &body[len..];
        if body.starts_with(b"\r\n") {
            body = &body[2..];
        }
    }
    out
}

async fn http_json(
    port: u16,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    body: Option<&Value>,
) -> Result<(u16, Value), String> {
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .map_err(|e| format!("connect 127.0.0.1:{port} failed: {e}"))?;
    let payload = body.map(|v| v.to_string()).unwrap_or_default();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n"
    );
    if let Some(tok) = bearer {
        req.push_str(&format!("Authorization: Bearer {tok}\r\n"));
        req.push_str("A2A-Version: 1.0\r\n");
    }
    if body.is_some() {
        req.push_str("Content-Type: application/json\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", payload.len()));
    }
    req.push_str("\r\n");
    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| format!("write headers: {e}"))?;
    if !payload.is_empty() {
        stream
            .write_all(payload.as_bytes())
            .await
            .map_err(|e| format!("write body: {e}"))?;
    }
    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .await
        .map_err(|e| format!("read response: {e}"))?;
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response".to_owned())?;
    let head = String::from_utf8_lossy(&raw[..sep]);
    let status: u16 = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("invalid status line: {head}"))?;
    let is_chunked = head
        .lines()
        .any(|l| l.to_ascii_lowercase().starts_with("transfer-encoding:") && l.to_ascii_lowercase().contains("chunked"));
    let body_bytes = if is_chunked {
        decode_chunked(&raw[sep + 4..])
    } else {
        raw[sep + 4..].to_vec()
    };
    let json_val = serde_json::from_slice(&body_bytes)
        .unwrap_or_else(|_| json!({"raw": String::from_utf8_lossy(&body_bytes)}));
    Ok((status, json_val))
}

async fn wait_until_ready(port: u16, path: &str, name: &str) {
    for _ in 0..100 {
        if let Ok((status, _)) = http_json(port, "GET", path, None, None).await {
            if (200..500).contains(&status) {
                return;
            }
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    panic!("{name} on 127.0.0.1:{port}{path} did not become ready in time");
}

fn nexus_repo_root() -> PathBuf {
    std::env::var_os("SIPI_NEXUS_REPO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\kfernandez\projects\sipe-sipi-nexus"))
}

fn estimador_repo_root() -> PathBuf {
    std::env::var_os("SIPI_ESTIMADOR_REPO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\kfernandez\projects\sipe-sipi-estimador"))
}

fn write_whitelist(path: &Path, authorizations: Value) {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(
        &tmp,
        serde_json::to_string_pretty(&json!({ "authorizations": authorizations })).unwrap(),
    )
    .unwrap();
    std::fs::rename(&tmp, path).unwrap();
}

#[tokio::test]
async fn sc008_live_three_process_enterprise_exchange_brain_nexus_estimador() {
    let nexus_root = nexus_repo_root();
    let estimador_root = estimador_repo_root();
    let nexus_python = nexus_root.join(r".venv\Scripts\python.exe");
    let estimador_python = estimador_root.join(r".venv\Scripts\python.exe");
    assert!(
        nexus_python.is_file(),
        "sipe-sipi-nexus venv missing at {}",
        nexus_python.display()
    );
    assert!(
        estimador_python.is_file(),
        "sipe-sipi-estimador venv missing at {}",
        estimador_python.display()
    );

    let temp = tempfile::tempdir().unwrap();
    let static_dir = temp.path().join("static");
    std::fs::create_dir_all(&static_dir).unwrap();
    std::fs::write(static_dir.join("index.html"), "<div id=app>sc008</div>").unwrap();

    // 1. Provision isolated PostgreSQL 18 + pgvector and seed synthetic enterprise data:
    //    Company A (frag-a1, frag-a2), Company B (frag-b1), Company C (frag-c1), private experience.
    let (db, pool) = IsolatedTestDb::new_migrated().await;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let expires_far = now + 7200;

    let text_a1 = "Enterprise A1 approved architecture projection for Project Alfa.";
    let text_a2 = "Enterprise A2 unapproved confidential fragment for Project Alfa.";
    let text_b1 = "Enterprise B1 foreign company fragment.";
    let text_c1 = "Enterprise C1 foreign company fragment.";
    let hash_a1 = sha256_hex(text_a1);
    let hash_a2 = sha256_hex(text_a2);
    let hash_b1 = sha256_hex(text_b1);
    let hash_c1 = sha256_hex(text_c1);

    let mut tx = pool.begin().await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO users(id, username, password_hash, active, role)
             VALUES ('kevin-mgr', 'kevin', '$argon2id$v=19$m=19456,t=2,p=1$synthetic$synthetic', true, 'admin'),
                    ('author-1', 'author1', '$argon2id$v=19$m=19456,t=2,p=1$synthetic$synthetic', true, 'programmer');
         INSERT INTO company_permission_managers(user_id, designated_at, designation_ref, active)
             VALUES ('kevin-mgr', '2026-12-09T00:00:00Z', 'AI-SIPECOM-KEVIN-T084', true);
         INSERT INTO agents(id, name, active)
             VALUES ('insight', 'SIPI Insight', true),
                    ('sipi-estimador', 'SIPI Estimador', true),
                    ('other-agent', 'Other Agent', true);
         INSERT INTO wikis(id, agent_id, name)
             VALUES ('insight', 'insight', 'SIPI Insight Wiki');
         INSERT INTO clients(id, display_name)
             VALUES ('client-a', 'Client Alfa'), ('client-b', 'Client Beta');
         INSERT INTO projects(id, name, client_id)
             VALUES ('project-a', 'Project Alfa', 'client-a'), ('project-b', 'Project Beta', 'client-b');
         INSERT INTO company_compartments(id, wiki_id, company_id, display_name, created_at)
             VALUES ('cc-a', 'insight', 'company-a', 'Company A', '2026-12-09T00:00:00Z'),
                    ('cc-b', 'insight', 'company-b', 'Company B', '2026-12-09T00:00:00Z'),
                    ('cc-c', 'insight', 'company-c', 'Company C', '2026-12-09T00:00:00Z');
         INSERT INTO original_sources(id, wiki_id, body, content_hash, origin_kind, origin_ref, project_id, contributor_id, received_at)
             VALUES ('src-a1', 'insight', 'Original source A1', 'h-src-a1', 'fixture', 'sc008', 'project-a', 'author-1', '2026-12-09'),
                    ('src-a2', 'insight', 'Original source A2', 'h-src-a2', 'fixture', 'sc008', 'project-a', 'author-1', '2026-12-09'),
                    ('src-b1', 'insight', 'Original source B1', 'h-src-b1', 'fixture', 'sc008', 'project-b', 'author-1', '2026-12-09'),
                    ('src-c1', 'insight', 'Original source C1', 'h-src-c1', 'fixture', 'sc008', 'project-b', 'author-1', '2026-12-09');
         INSERT INTO records(id, wiki_id, title, kind, project_id, client_id, head_revision_id, generation, state, company_id)
             VALUES ('rec-a1', 'insight', 'RFD A1', 'rfd', 'project-a', 'client-a', 'rev-a1', 1, 'active', 'company-a'),
                    ('rec-a2', 'insight', 'RFD A2', 'rfd', 'project-a', 'client-a', 'rev-a2', 1, 'active', 'company-a'),
                    ('rec-b1', 'insight', 'RFD B1', 'rfd', 'project-b', 'client-b', 'rev-b1', 1, 'active', 'company-b'),
                    ('rec-c1', 'insight', 'RFD C1', 'rfd', 'project-b', 'client-b', 'rev-c1', 1, 'active', 'company-c');
         INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
             VALUES ('rev-a1', 'rec-a1', NULL, 'RFD A1 body', 'author-1', '2026-12-09', 'verified_fact'),
                    ('rev-a2', 'rec-a2', NULL, 'RFD A2 body', 'author-1', '2026-12-09', 'verified_fact'),
                    ('rev-b1', 'rec-b1', NULL, 'RFD B1 body', 'author-1', '2026-12-09', 'verified_fact'),
                    ('rev-c1', 'rec-c1', NULL, 'RFD C1 body', 'author-1', '2026-12-09', 'verified_fact');
         INSERT INTO private_experiences(id, owner_agent_id, company_id, project_id, title, body_markdown, epistemic_kind, origin_kind, origin_ref, author_id, created_at, state, review_status)
             VALUES ('priv-1', 'insight', 'company-a', 'project-a', 'Private DepthWiki note', 'PRIVATE_DEPTHWIKI_SECRET_DO_NOT_LEAK', 'verified_fact', 'fixture', 'sc008', 'author-1', '2026-12-09', 'active', 'verified');",
    )
    .execute(&mut *tx)
    .await
    .unwrap();

    for (fid, cid, pid, rid, rev, text, hash) in [
        ("frag-a1", "company-a", "project-a", "rec-a1", "rev-a1", text_a1, &hash_a1),
        ("frag-a2", "company-a", "project-a", "rec-a2", "rev-a2", text_a2, &hash_a2),
        ("frag-b1", "company-b", "project-b", "rec-b1", "rev-b1", text_b1, &hash_b1),
        ("frag-c1", "company-c", "project-b", "rec-c1", "rev-c1", text_c1, &hash_c1),
    ] {
        sqlx::query(
            "INSERT INTO company_fragments(id, wiki_id, company_id, project_id, record_id, revision_id, projected_text, projection_hash, classification, created_by, created_at)
             VALUES ($1, 'insight', $2, $3, $4, $5, $6, $7, 'enterprise_llmwiki', 'author-1', '2026-12-09')",
        )
        .bind(fid)
        .bind(cid)
        .bind(pid)
        .bind(rid)
        .bind(rev)
        .bind(text)
        .bind(hash)
        .execute(&mut *tx)
        .await
        .unwrap();
    }

    // Grant Export (insight) and Receive (sipi-estimador) on company-a / project-a for purpose "estimate_rfd".
    sqlx::query(
        "INSERT INTO company_permissions(id, subject_kind, subject_id, wiki_id, company_id, project_id, action, purpose, granted_by, granted_at, expires_at)
         VALUES ('perm-exp', 'agent', 'insight', 'insight', 'company-a', 'project-a', 'export', 'estimate_rfd', 'kevin-mgr', $1, $2),
                ('perm-rec', 'agent', 'sipi-estimador', 'insight', 'company-a', 'project-a', 'receive', 'estimate_rfd', 'kevin-mgr', $1, $2)",
    )
    .bind(now - 60)
    .bind(expires_far)
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    db.grant_runtime_writes(&pool).await;

    // 2. Generate disposable Ed25519 keypairs for Brain & Estimador (never in repo).
    let brain_seed: [u8; 32] = [0x11; 32];
    let brain_signing = SigningKey::from_bytes(&brain_seed);
    let brain_pub_hex = hex_encode(brain_signing.verifying_key().as_bytes());
    let est_seed: [u8; 32] = [0x22; 32];
    let est_signing = SigningKey::from_bytes(&est_seed);
    let est_pub_hex = hex_encode(est_signing.verifying_key().as_bytes());

    let brain_seed_path = temp.path().join("brain.seed.hex");
    let brain_pub_path = temp.path().join("brain.pub.hex");
    let est_seed_path = temp.path().join("estimador.seed.hex");
    let est_pub_path = temp.path().join("estimador.pub.hex");
    std::fs::write(&brain_seed_path, hex_encode(&brain_seed)).unwrap();
    std::fs::write(&brain_pub_path, &brain_pub_hex).unwrap();
    std::fs::write(&est_seed_path, hex_encode(&est_seed)).unwrap();
    std::fs::write(&est_pub_path, &est_pub_hex).unwrap();

    let brain_port = free_loopback_port();
    let nexus_port = free_loopback_port();
    let est_port = free_loopback_port();

    let connector_token = "ephemeral-nexus-brain-connector-token-sc008";
    let est_bearer = "ephemeral-estimador-a2a-bearer-sc008";
    let other_bearer = "ephemeral-other-agent-a2a-bearer-sc008";

    // Write Brain Nexus Exchange config.
    let brain_cfg_path = temp.path().join("brain-nexus-exchange.json");
    std::fs::write(
        &brain_cfg_path,
        serde_json::to_string_pretty(&json!({
            "issuer": "sipi-brain",
            "audience": "sipi-brain",
            "connector_token": connector_token,
            "manifest_signing_key_file": brain_seed_path,
            "recipient_public_keys": {
                "sipi-estimador": est_pub_path
            }
        }))
        .unwrap(),
    )
    .unwrap();

    // 3. Prepare disposable SIPI Nexus data dir (registry.db + authority + whitelist + vault with global pattern).
    let nexus_data_dir = temp.path().join("nexus-data");
    std::fs::create_dir_all(&nexus_data_dir).unwrap();
    let authority_path = temp.path().join("nexus-authority.json");
    let whitelist_path = temp.path().join("nexus-whitelist.json");
    let vault_path = temp.path().join("nexus-vault.json");

    let global_pattern_text = "GLOBAL_PATTERN_MUST_NOT_TRAVEL_IN_ENTERPRISE_ONLY";
    let global_pattern_sha = sha256_hex(global_pattern_text);
    std::fs::write(
        &authority_path,
        serde_json::to_string_pretty(&json!({
            "roles": [
                {"level": "agent", "role_id": "role-agent", "email": "kevin@sipecom.com"},
                {"level": "company", "role_id": "role-company-a", "email": "kevin@sipecom.com", "company_id": "company-a"},
                {"level": "global", "role_id": "role-global", "email": "kevin@sipecom.com"},
                {"level": "private", "role_id": "role-private", "email": "kevin@sipecom.com"}
            ],
            "purposes": ["estimate_rfd"],
            "companies": [
                {"company_id": "company-a", "clients": [{"client_id": "client-a", "project_ids": ["project-a"]}]},
                {"company_id": "company-b", "clients": [{"client_id": "client-b", "project_ids": ["project-b"]}]}
            ],
            "patterns": [
                {"pattern_id": "gp-1", "content_sha256": global_pattern_sha, "role_id": "role-global", "approved": true, "withdrawn": false}
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    std::fs::write(
        &vault_path,
        serde_json::to_string_pretty(&json!({
            "fragments": [],
            "experiences": [
                {"experience_id": "exp-1", "agent_id": "sipi-estimador", "text": "PRIVATE_EXP_MUST_NOT_LEAK"}
            ],
            "patterns": [
                {"pattern_id": "gp-1", "text": global_pattern_text}
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    write_whitelist(
        &whitelist_path,
        json!([
            {
                "authorization_id": "auth-a1-only",
                "role_id": "role-company-a",
                "agent_id": "sipi-estimador",
                "company_id": "company-a",
                "client_id": "client-a",
                "project_id": "project-a",
                "purpose": "estimate_rfd",
                "fragment_ids": ["frag-a1"],
                "decision": "approved",
                "expires_at": "2030-01-01T00:00:00+00:00",
                "revoked": false,
                "access": "read",
                "decided_by": "kevin@sipecom.com"
            }
        ]),
    );

    // Seed disposable Nexus registry.db via Nexus's own Registry class.
    let seed_registry_script = format!(
        "import os; from nexus_registry import Registry; \
         r = Registry(); \
         r.add_agent({{'agent_id':'sipi-estimador','name':'SIPI Estimador','connection_type':'a2a','role_id':'role-agent','secret_sha256':'{}','ready_url':'http://127.0.0.1:{}/api/nexus-exchange/ready-signal'}}, by='kevin'); \
         r.add_agent({{'agent_id':'other-agent','name':'Other Agent','connection_type':'a2a','role_id':'role-agent','secret_sha256':'{}','ready_url':'http://127.0.0.1:{}/api/nexus-exchange/ready-signal'}}, by='kevin')",
        sha256_hex(est_bearer),
        est_port,
        sha256_hex(other_bearer),
        est_port
    );
    let reg_out = Command::new(&nexus_python)
        .env("DATA_DIR", &nexus_data_dir)
        .args(["-c", &seed_registry_script])
        .output()
        .expect("seed nexus registry.db");
    assert!(
        reg_out.status.success(),
        "failed seeding nexus registry.db: {}",
        String::from_utf8_lossy(&reg_out.stderr)
    );

    // Write Estimador Nexus Exchange config.
    let est_cfg_path = temp.path().join("estimador-nexus-exchange.json");
    std::fs::write(
        &est_cfg_path,
        serde_json::to_string_pretty(&json!({
            "agent_id": "sipi-estimador",
            "issuer": "sipi-estimador",
            "brain_audience": "sipi-brain",
            "expected_manifest_issuer": "sipi-brain",
            "nexus_a2a_url": format!("http://127.0.0.1:{nexus_port}/a2a/jsonrpc"),
            "nexus_bearer_token": est_bearer,
            "brain_base_url": format!("http://127.0.0.1:{brain_port}"),
            "brain_manifest_public_key_file": brain_pub_path,
            "receipt_signing_key_file": est_seed_path
        }))
        .unwrap(),
    )
    .unwrap();

    // Brain serves nothing until it is told where Nexus is (spec 017).
    sqlx::query("UPDATE nexus_connection SET url = $1, status = 'unreachable' WHERE id = 1")
        .bind(format!("http://127.0.0.1:{nexus_port}/"))
        .execute(&pool)
        .await
        .unwrap();

    // 4. Launch ALL THREE REAL PROCESSES on loopback (auto-killed on drop).
    let _brain_proc = KillOnDrop(
        Command::new(env!("CARGO_BIN_EXE_sipibrain"))
            .env("SIPIBRAIN_DATABASE_URL", &db.runtime_dsn)
            .env("SIPIBRAIN_NEXUS_EXCHANGE_CONFIG", &brain_cfg_path)
            .args([
                "serve",
                "--bind",
                &format!("127.0.0.1:{brain_port}"),
                "--static-dir",
                static_dir.to_str().unwrap(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn real sipibrain"),
    );

    let _nexus_proc = KillOnDrop(
        Command::new(&nexus_python)
            .current_dir(&nexus_root)
            .env("DATA_DIR", &nexus_data_dir)
            .env("NEXUS_A2A_PORT", nexus_port.to_string())
            .env("NEXUS_PUBLIC_URL", format!("http://127.0.0.1:{nexus_port}"))
            .env("NEXUS_AUTHORITY_FILE", &authority_path)
            .env("NEXUS_WHITELIST_FILE", &whitelist_path)
            .env("NEXUS_VAULT_FILE", &vault_path)
            .env("NEXUS_ALLOWED_EMAIL_DOMAINS", "sipecom.com")
            .env("NEXUS_BRAIN_VAULT_URL", format!("http://127.0.0.1:{brain_port}"))
            .env("NEXUS_BRAIN_CONNECTOR_TOKEN", connector_token)
            .env("NEXUS_ORIGIN_WIKI_ID", "insight")
            .env("NEXUS_MAIL_ENABLED", "0")
            .env("NEXUS_EMBEDDED_WORKER", "1")
            .env("NEXUS_WORKER_INTERVAL_SECONDS", "0.2")
            .env("BRAIN_BASE_URL", format!("http://127.0.0.1:{brain_port}"))
            .args(["-m", "nexus.infrastructure.server"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn real sipe-sipi-nexus"),
    );

    let _est_proc = KillOnDrop(
        Command::new(&estimador_python)
            .current_dir(&estimador_root)
            .env("ESTIMADOR_NEXUS_EXCHANGE_CONFIG", &est_cfg_path)
            .args([
                "-m",
                "uvicorn",
                "generador_tiempos.server:app",
                "--host",
                "127.0.0.1",
                "--port",
                &est_port.to_string(),
                "--log-level",
                "warning",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn real sipe-sipi-estimador"),
    );

    wait_until_ready(brain_port, "/api/session", "SIPI-brain").await;
    wait_until_ready(nexus_port, "/health/ready", "SIPI Nexus").await;
    wait_until_ready(est_port, "/api/health", "SIPI Estimador").await;
    for _ in 0..40 {
        let status: String = sqlx::query_scalar("SELECT status FROM nexus_connection WHERE id = 1")
            .fetch_one(&pool)
            .await
            .unwrap();
        if status == "connected" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }

    // -----------------------------------------------------------------------
    // SCENARIO 1: Only `frag-a1` approved -> ONLY `frag-a1` travels (zero a2, B, C, private, global_patterns).
    // Mixed response with global_patterns is rejected by Estimador without incorporation.
    // -----------------------------------------------------------------------
    let (st_open1, conv1) = http_json(
        est_port,
        "POST",
        "/api/nexus-exchange/conversations",
        None,
        Some(&json!({"company_id": "company-a", "client_id": "client-a", "project_id": "project-a"})),
    )
    .await
    .unwrap();
    assert_eq!(st_open1, 200);
    let conv1_ref = conv1["conversation_ref"].as_str().unwrap().to_owned();

    let (st_req1, res1) = http_json(
        est_port,
        "POST",
        &format!("/api/nexus-exchange/conversations/{conv1_ref}/request-context"),
        None,
        Some(&json!({"purpose": "estimate_rfd", "person_email": "kevin@sipecom.com", "submit_receipt": true})),
    )
    .await
    .unwrap();
    assert_eq!(st_req1, 200, "Scenario 1 failed: {res1}");
    assert_eq!(res1["status"], "incorporated");
    let frags1 = res1["fragments"].as_array().unwrap();
    assert_eq!(frags1.len(), 1);
    assert_eq!(frags1[0]["fragment_id"], "frag-a1");
    assert_eq!(frags1[0]["text"], text_a1);
    let res1_str = res1.to_string();
    assert!(!res1_str.contains("frag-a2"));
    assert!(!res1_str.contains("frag-b1"));
    assert!(!res1_str.contains("frag-c1"));
    assert!(!res1_str.contains("PRIVATE_DEPTHWIKI"));
    assert!(!res1_str.contains("GLOBAL_PATTERN_MUST_NOT_TRAVEL"));
    assert_eq!(res1["brain_delivery"]["state"], "confirmed");

    // Probe mixed response rejection on Estimador: non-empty global_patterns MUST return 403!
    let (st_mixed, _) = http_json(
        est_port,
        "POST",
        &format!("/api/nexus-exchange/conversations/{conv1_ref}/incorporate-bundle"),
        None,
        Some(&json!({
            "request_id": res1["request_id"],
            "company_context": [{"fragment_id": "frag-a1", "text": text_a1}],
            "global_patterns": [{"pattern_id": "gp-1", "text": global_pattern_text}],
            "manifest": {}
        })),
    )
    .await
    .unwrap();
    assert_eq!(st_mixed, 403, "Estimador MUST reject mixed global_patterns bundle");

    // -----------------------------------------------------------------------
    // SCENARIO 2: Pending -> approval -> ready signal (no body) -> collect -> awaiting_receipt
    // -> signed receipt confirms Brain; querying delivery/receipt does NOT re-send content.
    // -----------------------------------------------------------------------
    write_whitelist(&whitelist_path, json!([]));
    let (_, conv2) = http_json(
        est_port,
        "POST",
        "/api/nexus-exchange/conversations",
        None,
        Some(&json!({"company_id": "company-a", "client_id": "client-a", "project_id": "project-a"})),
    )
    .await
    .unwrap();
    let conv2_ref = conv2["conversation_ref"].as_str().unwrap().to_owned();

    let (st_pend, pend) = http_json(
        est_port,
        "POST",
        &format!("/api/nexus-exchange/conversations/{conv2_ref}/request-context"),
        None,
        Some(&json!({"purpose": "estimate_rfd", "person_email": "kevin@sipecom.com", "submit_receipt": false})),
    )
    .await
    .unwrap();
    assert_eq!(st_pend, 200);
    assert_eq!(pend["status"], "pending");
    let req2_id = pend["request_id"].as_str().unwrap().to_owned();
    assert!(pend.get("fragments").is_none(), "pending reply must contain zero content");

    // Approve frag-a1 in whitelist; wait for Nexus's real Worker to push ready signal to Estimador.
    write_whitelist(
        &whitelist_path,
        json!([
            {
                "authorization_id": "auth-a1-delayed",
                "role_id": "role-company-a",
                "agent_id": "sipi-estimador",
                "company_id": "company-a",
                "client_id": "client-a",
                "project_id": "project-a",
                "purpose": "estimate_rfd",
                "fragment_ids": ["frag-a1"],
                "decision": "approved",
                "expires_at": "2030-01-01T00:00:00+00:00",
                "revoked": false,
                "access": "read",
                "decided_by": "kevin@sipecom.com"
            }
        ]),
    );
    let mut got_signal = false;
    for _ in 0..40 {
        let (_, c2_state) = http_json(
            est_port,
            "GET",
            &format!("/api/nexus-exchange/conversations/{conv2_ref}/context"),
            None,
            None,
        )
        .await
        .unwrap();
        if c2_state["ready_signals"]
            .as_array()
            .is_some_and(|arr| arr.iter().any(|v| v == &req2_id))
        {
            assert!(
                c2_state["incorporated"].as_object().unwrap().is_empty(),
                "ready signal alone MUST NOT incorporate content"
            );
            got_signal = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    assert!(got_signal, "Nexus worker must push ready signal to Estimador");

    // Scenario 3a: Foreign credential (`other-agent`) trying to collect req2_id directly from Nexus -> denied/unavailable!
    let (st_foreign, foreign_rpc) = http_json(
        nexus_port,
        "POST",
        "/a2a/jsonrpc",
        Some(other_bearer),
        Some(&json!({
            "jsonrpc": "2.0",
            "id": "foreign-1",
            "method": "SendMessage",
            "params": {
                "message": {
                    "messageId": "m-foreign",
                    "contextId": conv2["context_id"],
                    "role": "ROLE_USER",
                    "parts": [{"text": serde_json::to_string(&json!({
                        "skill": "collect_context",
                        "request_id": req2_id,
                        "enterprise_only": true
                    })).unwrap()}]
                }
            }
        })),
    )
    .await
    .unwrap();
    assert_eq!(st_foreign, 200);
    assert!(
        !foreign_rpc.to_string().contains(text_a1),
        "foreign credential MUST NEVER collect req2_id"
    );

    // Now authorized Estimador collects req2_id WITHOUT submitting receipt yet.
    let (st_col, col2) = http_json(
        est_port,
        "POST",
        &format!("/api/nexus-exchange/conversations/{conv2_ref}/collect-context"),
        None,
        Some(&json!({"request_id": req2_id, "submit_receipt": false})),
    )
    .await
    .unwrap();
    assert_eq!(st_col, 200, "collect failed: {col2}");
    assert_eq!(col2["status"], "incorporated");
    assert_eq!(col2["fragments"].as_array().unwrap().len(), 1);
    assert_eq!(col2["fragments"][0]["fragment_id"], "frag-a1");

    // Scenario 4a: Nexus `delivered` alone MUST leave Brain in `awaiting_receipt` (NOT `confirmed`!).
    let (st_del_before, del_before) = http_json(
        brain_port,
        "GET",
        &format!("/api/nexus-exchange/v1/deliveries/{req2_id}"),
        Some(connector_token),
        None,
    )
    .await
    .unwrap();
    assert_eq!(st_del_before, 200);
    assert_eq!(del_before["state"], "awaiting_receipt");
    assert!(!del_before.to_string().contains(text_a1), "delivery query must not carry body text");

    // Scenario 4b: Tampered receipt (altered manifest_hash / bad signature) MUST be rejected by Brain (403)!
    let mut bad_receipt = col2["receipt"].clone();
    bad_receipt["manifest_hash"] = json!("0000000000000000000000000000000000000000000000000000000000000000");
    let (st_bad_rcpt, _) = http_json(
        brain_port,
        "POST",
        "/api/nexus-exchange/v1/receipts",
        None,
        Some(&bad_receipt),
    )
    .await
    .unwrap();
    assert_eq!(st_bad_rcpt, 403);

    // Submit the authentic Ed25519-signed receipt via Estimador's receipt-resubmit (no second content transfer!).
    let (st_resub, confirmed) = http_json(
        est_port,
        "POST",
        &format!("/api/nexus-exchange/conversations/{conv2_ref}/receipts/{req2_id}/resubmit"),
        None,
        None,
    )
    .await
    .unwrap();
    assert_eq!(st_resub, 200);
    assert_eq!(confirmed["state"], "confirmed");

    // Re-submitting the SAME receipt is idempotent (200 confirmed); conflicting event_id -> 409!
    let (st_idem, idem) = http_json(
        est_port,
        "POST",
        &format!("/api/nexus-exchange/conversations/{conv2_ref}/receipts/{req2_id}/resubmit"),
        None,
        None,
    )
    .await
    .unwrap();
    assert_eq!(st_idem, 200);
    assert_eq!(idem["state"], "confirmed");

    let mut conflict_receipt = col2["receipt"].clone();
    conflict_receipt["incorporation_event_id"] = json!("different-event-id");
    let conflict_payload = format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}",
        conflict_receipt["version"].as_u64().unwrap(),
        conflict_receipt["issuer"].as_str().unwrap(),
        conflict_receipt["audience"].as_str().unwrap(),
        conflict_receipt["request_id"].as_str().unwrap(),
        conflict_receipt["context_id"].as_str().unwrap(),
        conflict_receipt["conversation_ref"].as_str().unwrap(),
        conflict_receipt["manifest_hash"].as_str().unwrap(),
        conflict_receipt["incorporation_event_id"].as_str().unwrap(),
        conflict_receipt["confirmed_at"].as_i64().unwrap(),
    );
    conflict_receipt["signature"] = json!(hex_encode(
        &est_signing.sign(conflict_payload.as_bytes()).to_bytes()
    ));
    let (st_conflict, _) = http_json(
        brain_port,
        "POST",
        "/api/nexus-exchange/v1/receipts",
        None,
        Some(&conflict_receipt),
    )
    .await
    .unwrap();
    assert_eq!(st_conflict, 409);

    // -----------------------------------------------------------------------
    // SCENARIO 3b: Revoked authorization before collect -> zero content!
    // -----------------------------------------------------------------------
    write_whitelist(&whitelist_path, json!([]));
    let (_, conv3) = http_json(
        est_port,
        "POST",
        "/api/nexus-exchange/conversations",
        None,
        Some(&json!({"company_id": "company-a", "client_id": "client-a", "project_id": "project-a"})),
    )
    .await
    .unwrap();
    let conv3_ref = conv3["conversation_ref"].as_str().unwrap().to_owned();
    let (_, pend3) = http_json(
        est_port,
        "POST",
        &format!("/api/nexus-exchange/conversations/{conv3_ref}/request-context"),
        None,
        Some(&json!({"purpose": "estimate_rfd", "person_email": "kevin@sipecom.com", "submit_receipt": false})),
    )
    .await
    .unwrap();
    let req3_id = pend3["request_id"].as_str().unwrap().to_owned();
    // Approve then immediately revoke before collect.
    write_whitelist(
        &whitelist_path,
        json!([
            {
                "authorization_id": "auth-a1-revoked",
                "role_id": "role-company-a",
                "agent_id": "sipi-estimador",
                "company_id": "company-a",
                "client_id": "client-a",
                "project_id": "project-a",
                "purpose": "estimate_rfd",
                "fragment_ids": ["frag-a1"],
                "decision": "approved",
                "expires_at": "2030-01-01T00:00:00+00:00",
                "revoked": false,
                "access": "read",
                "decided_by": "kevin@sipecom.com"
            }
        ]),
    );
    tokio::time::sleep(Duration::from_millis(600)).await;
    write_whitelist(
        &whitelist_path,
        json!([
            {
                "authorization_id": "auth-a1-revoked",
                "role_id": "role-company-a",
                "agent_id": "sipi-estimador",
                "company_id": "company-a",
                "client_id": "client-a",
                "project_id": "project-a",
                "purpose": "estimate_rfd",
                "fragment_ids": ["frag-a1"],
                "decision": "approved",
                "expires_at": "2030-01-01T00:00:00+00:00",
                "revoked": true,
                "access": "read",
                "decided_by": "kevin@sipecom.com"
            }
        ]),
    );
    let (_, col3) = http_json(
        est_port,
        "POST",
        &format!("/api/nexus-exchange/conversations/{conv3_ref}/collect-context"),
        None,
        Some(&json!({"request_id": req3_id, "submit_receipt": true})),
    )
    .await
    .unwrap();
    assert_eq!(col3["status"], "revoked");
    assert!(!col3.to_string().contains(text_a1));

    // -----------------------------------------------------------------------
    // SCENARIO 3c: Changed revision in Brain invalidates stale fragment;
    // Closed conversation rejects signal/collect; Second fresh conversation gets ZERO context!
    // -----------------------------------------------------------------------
    write_whitelist(
        &whitelist_path,
        json!([
            {
                "authorization_id": "auth-a1-stale",
                "role_id": "role-company-a",
                "agent_id": "sipi-estimador",
                "company_id": "company-a",
                "client_id": "client-a",
                "project_id": "project-a",
                "purpose": "estimate_rfd",
                "fragment_ids": ["frag-a1"],
                "decision": "approved",
                "expires_at": "2030-01-01T00:00:00+00:00",
                "revoked": false,
                "access": "read",
                "decided_by": "kevin@sipecom.com"
            }
        ]),
    );
    // Advance rec-a1 head_revision_id to rev-a1-v2 so frag-a1 (rev-a1) is now stale.
    let mut tx_stale = pool.begin().await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO revisions(id, record_id, parent_revision_id, body_markdown, author_id, created_at, epistemic_kind)
             VALUES ('rev-a1-v2', 'rec-a1', 'rev-a1', 'Updated RFD A1 v2', 'author-1', '2026-12-09', 'verified_fact');
         UPDATE records SET head_revision_id = 'rev-a1-v2', generation = 2 WHERE id = 'rec-a1';",
    )
    .execute(&mut *tx_stale)
    .await
    .unwrap();
    tx_stale.commit().await.unwrap();

    let (_, conv4) = http_json(
        est_port,
        "POST",
        "/api/nexus-exchange/conversations",
        None,
        Some(&json!({"company_id": "company-a", "client_id": "client-a", "project_id": "project-a"})),
    )
    .await
    .unwrap();
    let conv4_ref = conv4["conversation_ref"].as_str().unwrap().to_owned();
    let (_, stale_res) = http_json(
        est_port,
        "POST",
        &format!("/api/nexus-exchange/conversations/{conv4_ref}/request-context"),
        None,
        Some(&json!({"purpose": "estimate_rfd", "person_email": "kevin@sipecom.com", "submit_receipt": true})),
    )
    .await
    .unwrap();
    assert_eq!(stale_res["status"], "unavailable");
    assert!(!stale_res.to_string().contains(text_a1));

    // Close conv4 -> further requests rejected with 403.
    let (st_close, _) = http_json(
        est_port,
        "POST",
        &format!("/api/nexus-exchange/conversations/{conv4_ref}/close"),
        None,
        None,
    )
    .await
    .unwrap();
    assert_eq!(st_close, 200);
    let (st_closed_req, _) = http_json(
        est_port,
        "POST",
        &format!("/api/nexus-exchange/conversations/{conv4_ref}/request-context"),
        None,
        Some(&json!({"purpose": "estimate_rfd", "person_email": "kevin@sipecom.com", "submit_receipt": true})),
    )
    .await
    .unwrap();
    assert_eq!(st_closed_req, 403);

    // Second fresh conversation conv5 has ZERO inherited context from conv1/conv2!
    let (_, conv5) = http_json(
        est_port,
        "POST",
        "/api/nexus-exchange/conversations",
        None,
        Some(&json!({"company_id": "company-a", "client_id": "client-a", "project_id": "project-a"})),
    )
    .await
    .unwrap();
    let conv5_ref = conv5["conversation_ref"].as_str().unwrap();
    let (_, c5_ctx) = http_json(
        est_port,
        "GET",
        &format!("/api/nexus-exchange/conversations/{conv5_ref}/context"),
        None,
        None,
    )
    .await
    .unwrap();
    assert!(c5_ctx["incorporated"].as_object().unwrap().is_empty());
    assert!(!c5_ctx.to_string().contains(text_a1));
}
