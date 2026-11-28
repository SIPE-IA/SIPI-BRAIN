mod common;

use common::{ORIGIN, TestClient};
use serde_json::json;
use sipibrain::{agent_connection::Catalog, api::application_with_catalog};
use std::{fs, path::Path, process::Command};

const CONNECTION: &str = "/api/admin/agents/insight/connection";
const VERIFY: &str = "/api/admin/agents/insight/connection/test";
const DESTINATIONS: &str = "/api/admin/connection-destinations";

fn python() -> std::path::PathBuf {
    let executable = std::env::var_os("SIPIBRAIN_TEST_PYTHON").unwrap_or_else(|| "python".into());
    let path = Command::new(executable)
        .args(["-I", "-B", "-c", "import sys; print(sys.executable)"])
        .output()
        .expect("Python is required for the approved local mTLS adapter");
    assert!(path.status.success(), "Python must be available");
    Path::new(std::str::from_utf8(&path.stdout).unwrap().trim()).to_path_buf()
}

fn publish(path: &Path, version: u64, approved: bool) {
    let destinations = if approved {
        json!([{
            "id": "insight-local", "label": "Approved Insight", "port": 19382,
            "version": "approval-1", "identity": "insight-local", "fingerprint": "a".repeat(64)
        }])
    } else {
        json!([])
    };
    fs::write(
        path,
        json!({"version": version, "destinations": destinations}).to_string(),
    )
    .unwrap();
}

#[tokio::test]
async fn approved_mtls_probe_results_do_not_read_content_or_change_permissions() {
    let mut client = TestClient::knowledge().await;
    client.login("admin").await;
    let root = client.root.clone();
    let catalog_path = root.join("catalog.json");
    let config_path = root.join("mtls.json");
    let probe_path = root.join("probe.py");
    let material = root.join("dummy-local-material");
    let contacts = root.join("contacts");
    let mode = root.join("mode");
    // This double fixes the probe exit contract and records contacts. The
    // separate TLS identity test exercises actual certificate verification.
    fs::write(
        &probe_path,
        r#"from pathlib import Path
import sys

root = Path(__file__).parent
with (root / "contacts").open("a", encoding="utf-8") as trace:
    trace.write(sys.argv[1] + "\n")
raise SystemExit(int((root / "mode").read_text(encoding="utf-8")))
"#,
    )
    .unwrap();
    fs::write(&material, "not a certificate or a secret").unwrap();
    publish(&catalog_path, 1, true);
    fs::write(
        &config_path,
        json!({
            "catalog": catalog_path, "python": python(), "probe": probe_path,
            "ca": material, "client_cert": material, "client_key": material
        })
        .to_string(),
    )
    .unwrap();

    client.router = application_with_catalog(
        client.pool.clone(),
        ORIGIN,
        &root,
        Catalog::local_mtls(&config_path).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        client.get(DESTINATIONS).await.body,
        json!({"items":[{"id":"insight-local","label":"Approved Insight","port":19382}]})
    );
    let before = client.business_snapshot().await;
    let mut revision = String::new();
    for expected in ["other-identity", "insight-local"] {
        let saved = client
            .request(
                "PUT",
                CONNECTION,
                json!({"destination_id":"insight-local","expected_identity":expected}),
                Some(ORIGIN),
                true,
            )
            .await;
        assert_eq!(saved.status, 200);
        revision = saved.body["revision"].as_str().unwrap().to_owned();
        assert!(
            !contacts.exists(),
            "saving settings must not contact Insight"
        );
        if expected == "other-identity" {
            let reply = client.post(VERIFY, json!({"revision":revision})).await;
            assert_eq!(reply.status, 200);
            assert_eq!(
                reply.body,
                json!({"status":"identity_unverified","revision":revision})
            );
            assert!(
                !contacts.exists(),
                "identity mismatch must not contact Insight"
            );
        }
    }

    for (i, (probe_exit, outcome)) in [
        ("0", "verified"),
        ("2", "unreachable"),
        ("3", "identity_unverified"),
        ("4", "not_testable"),
    ]
    .into_iter()
    .enumerate()
    {
        fs::write(&mode, probe_exit).unwrap();
        let reply = client.post(VERIFY, json!({"revision":revision})).await;
        assert_eq!(reply.status, 200);
        assert_eq!(reply.body, json!({"status":outcome,"revision":revision}));
        assert_eq!(
            fs::read_to_string(&contacts)
                .unwrap()
                .lines()
                .collect::<Vec<_>>(),
            vec!["19382"; i + 1],
        );
    }

    publish(&catalog_path, 2, false);
    assert_eq!(client.get(DESTINATIONS).await.body, json!({"items":[]}));
    let reply = client.post(VERIFY, json!({"revision":revision})).await;
    assert_eq!(reply.status, 200);
    assert_eq!(
        reply.body,
        json!({"status":"not_testable","revision":revision})
    );
    assert_eq!(fs::read_to_string(&contacts).unwrap().lines().count(), 4);
    assert_eq!(client.business_snapshot().await, before);
}
