mod common;

use common::TestClient;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const INDEX: &str = "/api/wikis/insight/records";

fn ids(body: &Value) -> BTreeSet<String> {
    body["items"]
        .as_array()
        .expect("search must return an items array")
        .iter()
        .map(|item| item["id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn filters_combine_for_every_record_kind_without_crossing_project_or_wiki() {
    let mut c = TestClient::knowledge().await;
    sqlx::raw_sql(
        "INSERT INTO clients VALUES ('client-same', 'Shared');
         INSERT INTO projects VALUES ('project-a', 'Same name', 'client-same'),
             ('project-b', 'Same name', 'client-same');",
    )
    .execute(&c.pool)
    .await
    .unwrap();
    let source = c.source("unchanged provenance").await;
    let mut expected = BTreeSet::new();
    let mut rfd_a = String::new();
    for project in ["project-a", "project-b"] {
        for kind in ["prompt", "decision", "note", "rfd"] {
            let record = c
                .post(
                    INDEX,
                    json!({
                        "submission_id": uuid::Uuid::new_v4().to_string(),
                        "kind": kind,
                        "title": "Homonymous record",
                        "body_markdown": "Shared literal 100% and needle",
                        "project_id": project,
                        "client_id": "client-same",
                        "epistemic_kind": "assumption",
                        "source_ids": [source["id"]],
                    }),
                )
                .await;
            assert_eq!(record.status, 201, "{}", record.body);
            if project == "project-a" {
                let id = record.body["id"].as_str().unwrap().to_owned();
                expected.insert(id.clone());
                if kind == "rfd" {
                    rfd_a = id;
                }
            }
        }
    }
    let agent: String = sqlx::query_scalar("SELECT agent_id FROM wikis WHERE id='insight'")
        .fetch_one(&c.pool)
        .await
        .unwrap();
    let before = c.business_snapshot().await;
    for filter in [
        "project_id=project-a".to_owned(),
        "project_id=project-a&q=needle&client_id=client-same".to_owned(),
        format!("project_id=project-a&agent_id={agent}&q=100%25&client_id=client-same"),
    ] {
        let result = c.get(&format!("{INDEX}?{filter}")).await;
        assert_eq!(result.status, 200);
        assert_eq!(ids(&result.body), expected);
        let record = c.get(&format!("{INDEX}/{rfd_a}")).await;
        assert_eq!(record.status, 200);
        assert_eq!(record.body["kind"], "rfd");
        assert_eq!(record.body["sources"][0]["id"], source["id"]);
    }
    assert_eq!(
        ids(&c.get(&format!("{INDEX}?client_id=client-same")).await.body).len(),
        8
    );
    assert_eq!(
        ids(&c
            .get(&format!("{INDEX}?project_id=project-a&limit=1&offset=3"))
            .await
            .body)
        .len(),
        1
    );
    for filter in [
        "project_id=missing",
        "agent_id=other",
        "q=%25missing%25",
        "q=%27%20OR%201%3D1",
    ] {
        let result = c.get(&format!("{INDEX}?{filter}")).await;
        assert_eq!((result.status, result.body), (200, json!({"items": []})));
    }
    let denied = c
        .get("/api/wikis/estimator/records?project_id=project-a")
        .await;
    let absent = c.get("/api/wikis/missing/records?project_id=missing").await;
    assert_eq!(denied.status, 404);
    assert_eq!(denied.body, absent.body);
    assert_eq!(c.business_snapshot().await, before);
}
