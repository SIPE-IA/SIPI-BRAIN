mod common;

use common::TestClient;
use serde_json::json;
use sipibrain::{
    models::{CompanyAction, CompanyCompartmentInput, CompanyPermissionInput, Role, SubjectKind, User},
    services,
};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::path::{Path, PathBuf};

fn admin_user() -> User {
    User {
        id: "admin".into(),
        username: "admin".into(),
        role: Role::Admin,
    }
}

async fn create_nexus_fixture(root: &Path) -> PathBuf {
    std::fs::create_dir_all(root.join("packages").join("nexus-registry")).unwrap();
    // Place a decoy .env file to ensure SIPI-brain never reads or leaks it.
    std::fs::write(
        root.join(".env"),
        "NEXUS_MASTER_SECRET=do-not-read-env-secret-999\n",
    )
    .unwrap();
    let db_path = root.join("registry.db");
    let options = SqliteConnectOptions::new()
        .filename(&db_path)
        .create_if_missing(true);
    let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS agents (
            agent_id,
            name,
            connection_type,
            role_id,
            secret_sha256,
            ready_url,
            revoked,
            PRIMARY KEY (agent_id),
            UNIQUE (secret_sha256)
        )",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    conn.close().await.unwrap();
    db_path
}

async fn insert_nexus_agent(
    db_path: &Path,
    agent_id: &str,
    name: &str,
    connection_type: &str,
    secret_sha256: &str,
    ready_url: Option<&str>,
    revoked: i64,
) {
    let options = SqliteConnectOptions::new().filename(db_path);
    let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
    sqlx::query(
        "INSERT INTO agents(agent_id, name, connection_type, role_id, secret_sha256, ready_url, revoked)
         VALUES(?1, ?2, ?3, 'default-role', ?4, ?5, ?6)",
    )
    .bind(agent_id)
    .bind(name)
    .bind(connection_type)
    .bind(secret_sha256)
    .bind(ready_url)
    .bind(revoked)
    .execute(&mut conn)
    .await
    .unwrap();
    conn.close().await.unwrap();
}

#[tokio::test]
async fn us1_configure_detect_zero_and_three_types_role_privacy_and_validation() {
    let mut one = TestClient::knowledge().await;
    let mut admin = one.fork("admin").await;

    let nexus_dir = one.root.join("fake-sipi-nexus");
    let registry_db = create_nexus_fixture(&nexus_dir).await;

    // Initial unconfigured state
    let initial = admin.get("/api/nexus-detection").await;
    assert_eq!(initial.status, 200);
    assert_eq!(initial.body["configured"], false);
    assert_eq!(initial.body["last_status"], "unconfigured");
    assert_eq!(initial.body["agents"].as_array().unwrap().len(), 0);

    // Calling /detect before config fails with 400
    let pre_detect = admin
        .post("/api/admin/nexus-detection/detect", json!({}))
        .await;
    assert_eq!(pre_detect.status, 400);
    assert_eq!(pre_detect.body["code"], "invalid_input");

    // Case C1: Valid Nexus installation with 0 registered agents -> succeeds with 0 agents
    let zero_cfg = admin
        .post(
            "/api/admin/nexus-detection/config",
            json!({
                "nexus_root_path": nexus_dir.to_string_lossy(),
                "nexus_data_dir": null
            }),
        )
        .await;
    assert_eq!(zero_cfg.status, 200);
    assert_eq!(zero_cfg.body["configured"], true);
    assert_eq!(zero_cfg.body["last_status"], "ok");
    assert_eq!(zero_cfg.body["summary"]["total"], 0);
    assert_eq!(zero_cfg.body["agents"].as_array().unwrap().len(), 0);

    // Register 3 Nexus entities (a2a with ready_url port, cli, foundry) with decoy secret_sha256 values
    insert_nexus_agent(
        &registry_db,
        "agent-a2a",
        "Agente A2A Local",
        "a2a",
        "deadbeef-secret-hash-a2a-001",
        Some("http://127.0.0.1:8123/ready"),
        0,
    )
    .await;
    insert_nexus_agent(
        &registry_db,
        "cli-dev",
        "CLI de Programador",
        "cli",
        "deadbeef-secret-hash-cli-002",
        None,
        0,
    )
    .await;
    insert_nexus_agent(
        &registry_db,
        "foundry-cloud",
        "Agente Foundry",
        "foundry",
        "deadbeef-secret-hash-foundry-003",
        None,
        0,
    )
    .await;

    let detected = admin
        .post("/api/admin/nexus-detection/detect", json!({}))
        .await;
    assert_eq!(detected.status, 200);
    assert_eq!(detected.body["last_status"], "ok");
    assert_eq!(detected.body["summary"]["added"], 3);
    assert_eq!(detected.body["summary"]["updated"], 0);
    assert_eq!(detected.body["summary"]["revoked_or_absent"], 0);
    assert_eq!(detected.body["summary"]["total"], 3);

    let agents = detected.body["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 3);

    let a2a = agents.iter().find(|a| a["agent_id"] == "agent-a2a").unwrap();
    assert_eq!(a2a["connection_type"], "a2a");
    assert_eq!(a2a["port"], 8123);
    assert_eq!(a2a["nexus_status"], "active");
    assert_eq!(a2a["read_only"], false);

    let cli = agents.iter().find(|a| a["agent_id"] == "cli-dev").unwrap();
    assert_eq!(cli["connection_type"], "cli");
    assert!(cli["port"].is_null());
    assert_eq!(cli["nexus_status"], "active");
    assert_eq!(cli["read_only"], false);

    let foundry = agents
        .iter()
        .find(|a| a["agent_id"] == "foundry-cloud")
        .unwrap();
    assert_eq!(foundry["connection_type"], "foundry");
    assert!(foundry["port"].is_null());
    assert_eq!(foundry["nexus_status"], "unavailable");
    assert_eq!(foundry["read_only"], false);

    // Zero secret/credential/.env leaks in API response
    let serialized = detected.body.to_string();
    assert!(!serialized.contains("deadbeef-secret-hash"));
    assert!(!serialized.contains("secret_sha256"));
    assert!(!serialized.contains("do-not-read-env-secret"));

    // Programmer role: read-only without filesystem paths, 403 on mutations
    let prog_state = one.get("/api/nexus-detection").await;
    assert_eq!(prog_state.status, 200);
    assert_eq!(prog_state.body["configured"], true);
    assert!(prog_state.body["nexus_root_path"].is_null());
    assert!(prog_state.body["nexus_data_dir"].is_null());
    assert_eq!(prog_state.body["agents"].as_array().unwrap().len(), 3);

    let prog_cfg = one
        .post(
            "/api/admin/nexus-detection/config",
            json!({
                "nexus_root_path": nexus_dir.to_string_lossy(),
                "nexus_data_dir": null
            }),
        )
        .await;
    assert_eq!(prog_cfg.status, 403);
    assert_eq!(prog_cfg.body["code"], "forbidden");

    let prog_detect = one
        .post("/api/admin/nexus-detection/detect", json!({}))
        .await;
    assert_eq!(prog_detect.status, 403);
    assert_eq!(prog_detect.body["code"], "forbidden");

    // Validation errors (UNC, nonexistent, non-Nexus dir, missing registry.db) return 400
    // WITHOUT overwriting prior valid configuration or agents.
    let non_nexus_dir = one.root.join("plain-folder");
    std::fs::create_dir_all(&non_nexus_dir).unwrap();
    let missing_db_dir = one.root.join("nexus-without-db");
    std::fs::create_dir_all(missing_db_dir.join("packages").join("nexus-registry")).unwrap();

    for invalid_payload in [
        json!({"nexus_root_path": "\\\\server\\share\\sipi-nexus", "nexus_data_dir": null}),
        json!({"nexus_root_path": one.root.join("does-not-exist").to_string_lossy(), "nexus_data_dir": null}),
        json!({"nexus_root_path": non_nexus_dir.to_string_lossy(), "nexus_data_dir": null}),
        json!({
            "nexus_root_path": missing_db_dir.to_string_lossy(),
            "nexus_data_dir": missing_db_dir.to_string_lossy()
        }),
    ] {
        let res = admin
            .post("/api/admin/nexus-detection/config", invalid_payload)
            .await;
        assert_eq!(res.status, 400);
        assert_eq!(res.body["code"], "invalid_input");
    }

    // Strict empty object check on /detect
    let bad_detect_body = admin
        .post(
            "/api/admin/nexus-detection/detect",
            json!({"unexpected": true}),
        )
        .await;
    assert_eq!(bad_detect_body.status, 400);

    // Prior valid config and 3 agents remain intact
    let after_invalid = admin.get("/api/nexus-detection").await;
    assert_eq!(after_invalid.status, 200);
    assert_eq!(after_invalid.body["configured"], true);
    assert_eq!(
        after_invalid.body["nexus_root_path"],
        nexus_dir.to_string_lossy().as_ref()
    );
    assert_eq!(after_invalid.body["agents"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn us2_memory_map_auto_sync_three_types_company_isolation_and_outage_warning() {
    let one = TestClient::knowledge().await;
    let mut admin = one.fork("admin").await;
    let mut two = one.fork("two").await;

    let nexus_dir = one.root.join("fake-sipi-nexus-us2");
    let registry_db = create_nexus_fixture(&nexus_dir).await;
    insert_nexus_agent(
        &registry_db,
        "agent-a2a",
        "SIPI Local A2A",
        "a2a",
        "hash-us2-a2a",
        Some("http://127.0.0.1:8150/ready"),
        0,
    )
    .await;
    insert_nexus_agent(
        &registry_db,
        "cli-user",
        "SIPI CLI",
        "cli",
        "hash-us2-cli",
        None,
        0,
    )
    .await;

    let cfg = admin
        .post(
            "/api/admin/nexus-detection/config",
            json!({
                "nexus_root_path": nexus_dir.to_string_lossy(),
                "nexus_data_dir": nexus_dir.to_string_lossy()
            }),
        )
        .await;
    assert_eq!(cfg.status, 200);

    // Add a 3rd agent (foundry) directly into registry.db WITHOUT calling /detect manually.
    // Opening GET /api/memory-map must auto-sync it (FR-007).
    insert_nexus_agent(
        &registry_db,
        "foundry-agent",
        "SIPI Foundry",
        "foundry",
        "hash-us2-foundry",
        None,
        0,
    )
    .await;

    // Programmer `two` has ZERO wiki_assignments to these Nexus agents, yet sees all 3 automatically.
    let map = two.get("/api/memory-map").await;
    assert_eq!(map.status, 200);
    assert!(map.body["nexus_sync_warning"].is_null());
    let map_agents = map.body["agents"].as_array().unwrap();
    assert_eq!(map_agents.len(), 3);

    let col_a2a = map_agents
        .iter()
        .find(|a| a["agent_id"] == "agent-a2a")
        .unwrap();
    assert_eq!(col_a2a["connection_type"], "a2a");
    assert_eq!(col_a2a["port"], 8150);
    assert_eq!(col_a2a["nexus_status"], "active");
    assert_eq!(col_a2a["read_only"], false);
    assert_eq!(col_a2a["companies"].as_array().unwrap().len(), 0);

    let col_cli = map_agents
        .iter()
        .find(|a| a["agent_id"] == "cli-user")
        .unwrap();
    assert_eq!(col_cli["connection_type"], "cli");
    assert!(col_cli["port"].is_null());
    assert_eq!(col_cli["nexus_status"], "active");

    let col_foundry = map_agents
        .iter()
        .find(|a| a["agent_id"] == "foundry-agent")
        .unwrap();
    assert_eq!(col_foundry["connection_type"], "foundry");
    assert!(col_foundry["port"].is_null());
    assert_eq!(col_foundry["nexus_status"], "unavailable");
    assert_eq!(col_foundry["read_only"], false);

    // U1: GET /api/wikis also returns the detected Nexus wikis for `two`
    let wikis_reply = two.get("/api/wikis").await;
    assert_eq!(wikis_reply.status, 200);
    let wiki_ids: Vec<&str> = wikis_reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| w["id"].as_str())
        .collect();
    assert!(wiki_ids.contains(&"agent-a2a"));
    assert!(wiki_ids.contains(&"cli-user"));
    assert!(wiki_ids.contains(&"foundry-agent"));

    // Zero automatic company permissions created on detection (FR-005, FR-008)
    let perm_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM company_permissions")
        .fetch_one(&one.pool)
        .await
        .unwrap();
    assert_eq!(perm_count, 0);

    // Create company compartment inside detected agent `agent-a2a`; `two` cannot read it without grant
    services::designate_company_permission_manager(&one.pool, "admin", "mgr-nexus-01")
        .await
        .unwrap();
    let mgr = admin_user();
    services::create_company_compartment(
        &one.pool,
        &mgr,
        CompanyCompartmentInput {
            wiki_id: "agent-a2a".into(),
            company_id: "empresa-alfa".into(),
            display_name: "Empresa Alfa".into(),
        },
    )
    .await
    .unwrap();
    let denied_company = two
        .get("/api/wikis/agent-a2a/companies/empresa-alfa/records")
        .await;
    assert_eq!(denied_company.status, 403);

    // Grant read only to `two` -> appears in map with can_write: false
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    services::grant_company_permission(
        &one.pool,
        &mgr,
        CompanyPermissionInput {
            subject_kind: SubjectKind::User,
            subject_id: "two".into(),
            wiki_id: "agent-a2a".into(),
            company_id: "empresa-alfa".into(),
            project_id: None,
            action: CompanyAction::Read,
            purpose: None,
            expires_at: None,
        },
        now,
    )
    .await
    .unwrap();

    let map_with_company = two.get("/api/memory-map").await;
    assert_eq!(map_with_company.status, 200);
    let col_a2a = map_with_company.body["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["agent_id"] == "agent-a2a")
        .unwrap();
    assert_eq!(col_a2a["companies"].as_array().unwrap().len(), 1);
    assert_eq!(col_a2a["companies"][0]["company_id"], "empresa-alfa");
    assert_eq!(col_a2a["companies"][0]["can_write"], false);

    // `two` CAN write to DepthWiki privado of a detected agent without company permissions
    let priv_create = two
        .post(
            "/api/wikis/cli-user/private-experiences",
            json!({
                "title": "Flujo operativo CLI",
                "body_markdown": "Usar pruebas unitarias antes del despliegue.",
                "epistemic_kind": "decision",
                "origin_ref": "sesion-cli-01"
            }),
        )
        .await;
    assert_eq!(priv_create.status, 201);

    // Temporary outage of registry.db -> map returns 200 with Spanish warning and zero data loss
    let backup_db = nexus_dir.join("registry.db.bak");
    std::fs::rename(&registry_db, &backup_db).unwrap();

    let map_outage = two.get("/api/memory-map").await;
    assert_eq!(map_outage.status, 200);
    assert!(
        map_outage.body["nexus_sync_warning"]
            .as_str()
            .is_some_and(|msg| msg.contains("registry.db"))
    );
    assert_eq!(map_outage.body["agents"].as_array().unwrap().len(), 3);

    let priv_list = two.get("/api/wikis/cli-user/private-experiences").await;
    assert_eq!(priv_list.status, 200);
    assert_eq!(priv_list.body["items"].as_array().unwrap().len(), 1);

    // Restore registry.db -> warning disappears
    std::fs::rename(&backup_db, &registry_db).unwrap();
    let map_recovered = two.get("/api/memory-map").await;
    assert_eq!(map_recovered.status, 200);
    assert!(map_recovered.body["nexus_sync_warning"].is_null());
}

#[tokio::test]
async fn us3_metadata_updates_idempotency_revoked_absent_and_legacy_read_only_preservation() {
    let mut one = TestClient::knowledge().await;
    let mut admin = one.fork("admin").await;

    // Seed historical data on legacy local_seed agent `insight` BEFORE configuring Nexus
    let legacy_src = one.source("Fuente histórica del agente legado").await;
    let legacy_rec = one
        .record(
            "Registro histórico legado",
            vec![legacy_src["id"].as_str().unwrap().to_owned()],
        )
        .await;
    assert_eq!(legacy_rec["wiki_id"], "insight");

    let nexus_dir = one.root.join("fake-sipi-nexus-us3");
    let registry_db = create_nexus_fixture(&nexus_dir).await;
    insert_nexus_agent(
        &registry_db,
        "agent-a2a",
        "Agente A2A Original",
        "a2a",
        "hash-us3-a2a",
        Some("http://127.0.0.1:8123/ready"),
        0,
    )
    .await;
    insert_nexus_agent(
        &registry_db,
        "cli-worker",
        "CLI Worker",
        "cli",
        "hash-us3-cli",
        None,
        0,
    )
    .await;

    let cfg = admin
        .post(
            "/api/admin/nexus-detection/config",
            json!({
                "nexus_root_path": nexus_dir.to_string_lossy(),
                "nexus_data_dir": nexus_dir.to_string_lossy()
            }),
        )
        .await;
    assert_eq!(cfg.status, 200);
    assert_eq!(cfg.body["summary"]["added"], 2);

    // Repeated detection without changes is strictly idempotent
    let repeat = admin
        .post("/api/admin/nexus-detection/detect", json!({}))
        .await;
    assert_eq!(repeat.status, 200);
    assert_eq!(repeat.body["summary"]["added"], 0);
    assert_eq!(repeat.body["summary"]["updated"], 0);
    assert_eq!(repeat.body["summary"]["total"], 2);

    // Persist private experience + original source + record on `cli-worker` and `agent-a2a`
    let cli_exp = one
        .post(
            "/api/wikis/cli-worker/private-experiences",
            json!({
                "title": "Experiencia histórica CLI",
                "body_markdown": "Conservar siempre tras revocación.",
                "epistemic_kind": "verified_fact",
                "origin_ref": "cli-history-01"
            }),
        )
        .await;
    assert_eq!(cli_exp.status, 201);

    let a2a_src = one
        .post(
            "/api/wikis/agent-a2a/sources",
            json!({
                "body": "Fuente original del agente A2A",
                "origin_kind": "selected_text",
                "origin_ref": "a2a-src-01",
                "project_id": null
            }),
        )
        .await;
    assert_eq!(a2a_src.status, 201);
    let a2a_src_id = a2a_src.body["id"].as_str().unwrap().to_owned();

    let a2a_rec = one
        .post(
            "/api/wikis/agent-a2a/records",
            json!({
                "submission_id": uuid::Uuid::new_v4().to_string(),
                "kind": "note",
                "title": "Nota histórica A2A",
                "body_markdown": "Contenido histórico preservado.",
                "project_id": null,
                "client_id": null,
                "epistemic_kind": "verified_fact",
                "source_ids": [a2a_src_id]
            }),
        )
        .await;
    assert_eq!(a2a_rec.status, 201);

    // Update name & ready_url port of `agent-a2a` in registry.db -> updated == 1, added == 0, history preserved
    {
        let options = SqliteConnectOptions::new().filename(&registry_db);
        let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::query(
            "UPDATE agents SET name = 'Agente A2A Renombrado', ready_url = 'http://127.0.0.1:8222/ready' WHERE agent_id = 'agent-a2a'",
        )
        .execute(&mut conn)
        .await
        .unwrap();
        conn.close().await.unwrap();
    }
    let after_meta = admin
        .post("/api/admin/nexus-detection/detect", json!({}))
        .await;
    assert_eq!(after_meta.status, 200);
    assert_eq!(after_meta.body["summary"]["added"], 0);
    assert_eq!(after_meta.body["summary"]["updated"], 1);
    let updated_a2a = after_meta.body["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["agent_id"] == "agent-a2a")
        .unwrap();
    assert_eq!(updated_a2a["name"], "Agente A2A Renombrado");
    assert_eq!(updated_a2a["port"], 8222);

    // Now revoke `cli-worker` and remove `agent-a2a` from registry.db
    {
        let options = SqliteConnectOptions::new().filename(&registry_db);
        let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::query("UPDATE agents SET revoked = 1 WHERE agent_id = 'cli-worker'")
            .execute(&mut conn)
            .await
            .unwrap();
        sqlx::query("DELETE FROM agents WHERE agent_id = 'agent-a2a'")
            .execute(&mut conn)
            .await
            .unwrap();
        conn.close().await.unwrap();
    }

    // Default map hides revoked, absent, and legacy local_seed agents
    let default_map = one.get("/api/memory-map").await;
    assert_eq!(default_map.status, 200);
    assert_eq!(default_map.body["agents"].as_array().unwrap().len(), 0);
    assert_eq!(default_map.body["has_inactive_agents"], true);

    // Map with ?include_inactive=true shows revoked, absent, and assigned legacy `insight` as read_only
    let inactive_map = one.get("/api/memory-map?include_inactive=true").await;
    assert_eq!(inactive_map.status, 200);
    let cols = inactive_map.body["agents"].as_array().unwrap();
    assert!(cols.len() >= 3);

    let revoked_col = cols.iter().find(|a| a["agent_id"] == "cli-worker").unwrap();
    assert_eq!(revoked_col["nexus_status"], "revoked");
    assert_eq!(revoked_col["read_only"], true);

    let absent_col = cols.iter().find(|a| a["agent_id"] == "agent-a2a").unwrap();
    assert_eq!(absent_col["nexus_status"], "absent");
    assert_eq!(absent_col["read_only"], true);

    let legacy_col = cols.iter().find(|a| a["agent_id"] == "insight").unwrap();
    assert_eq!(legacy_col["nexus_status"], "absent");
    assert_eq!(legacy_col["read_only"], true);

    // Historical consultation succeeds (read-only mode) with zero data loss
    let cli_history = one.get("/api/wikis/cli-worker/private-experiences").await;
    assert_eq!(cli_history.status, 200);
    assert_eq!(cli_history.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        cli_history.body["items"][0]["title"],
        "Experiencia histórica CLI"
    );

    let a2a_records = one.get("/api/wikis/agent-a2a/records").await;
    assert_eq!(a2a_records.status, 200);
    assert_eq!(a2a_records.body["items"].as_array().unwrap().len(), 1);

    let a2a_src_read = one
        .get(&format!("/api/wikis/agent-a2a/sources/{a2a_src_id}"))
        .await;
    assert_eq!(a2a_src_read.status, 200);

    let legacy_records = one.get("/api/wikis/insight/records").await;
    assert_eq!(legacy_records.status, 200);
    assert_eq!(legacy_records.body["items"].as_array().unwrap().len(), 1);

    // All write operations on revoked, absent, and legacy agents return 403 forbidden
    for wiki_id in ["cli-worker", "agent-a2a", "insight"] {
        let priv_write = one
            .post(
                &format!("/api/wikis/{wiki_id}/private-experiences"),
                json!({
                    "title": "Debe fallar",
                    "body_markdown": "Agente inactivo en solo lectura.",
                    "epistemic_kind": "decision",
                    "origin_ref": "blocked-write"
                }),
            )
            .await;
        assert_eq!(
            priv_write.status, 403,
            "private experience write on inactive {wiki_id} must be forbidden"
        );
        assert_eq!(priv_write.body["code"], "forbidden");

        let src_write = one
            .post(
                &format!("/api/wikis/{wiki_id}/sources"),
                json!({
                    "body": "No permitido",
                    "origin_kind": "manual",
                    "origin_ref": "blocked-src",
                    "project_id": null
                }),
            )
            .await;
        assert_eq!(
            src_write.status, 403,
            "source write on inactive {wiki_id} must be forbidden"
        );
        assert_eq!(src_write.body["code"], "forbidden");
    }
}
