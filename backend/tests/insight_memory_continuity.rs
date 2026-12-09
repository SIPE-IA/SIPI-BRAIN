mod common;
#[path = "common/insight_memory.rs"]
mod fixture;

use axum::{body::Body, http::Request};
use fixture::Fixture;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sipibrain::insight_memory::VerifiedInsightAgent;
use tower::ServiceExt;

fn verified(request: &mut Request<Body>) {
    request
        .extensions_mut()
        .insert(VerifiedInsightAgent("insight".into()));
}

async fn context(fixture: &Fixture, query: &str, verify: bool) -> (u16, Value) {
    let mut request = Request::get(format!("/api/agent-memory/v1/context?{query}"))
        .body(Body::empty())
        .unwrap();
    if verify {
        verified(&mut request);
    }
    let response = fixture
        .client
        .router
        .clone()
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status().as_u16();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

const SCOPE: &str = "client_id=client-a&project_id=project-a";
const OTHER: &str = "client_id=client-a&project_id=project-other";
const HOMONYM: &str = "client_id=client-b&project_id=project-b";

#[tokio::test]
async fn confirmed_context_persists_after_reopen_and_excludes_other_scopes() {
    let mut f = Fixture::new().await;
    let saved = f.post(Fixture::payload(), verified).await;
    assert_eq!(saved.status, 201);
    assert_eq!(f.receipt_count().await, 1);
    sqlx::raw_sql(
        "
        UPDATE insight_grants SET can_read=true;
        INSERT INTO insight_grants (agent_id,client_id,project_id,can_read) VALUES
            ('insight','client-a','project-other',true), ('insight','client-b','project-b',true);
    ",
    )
    .execute(&f.client.pool)
    .await
    .unwrap();

    // These rows model old human writes that HU2 must not treat as confirmed context.
    let mut tx = f.client.pool.begin().await.unwrap();
    for (id, wiki, client, project, state, kind, source) in [
        (
            "other",
            "insight",
            "client-a",
            "project-other",
            "active",
            "decision",
            "source-other",
        ),
        (
            "homonym",
            "insight",
            "client-b",
            "project-b",
            "active",
            "decision",
            "source-b",
        ),
        (
            "foreign",
            "estimator",
            "client-a",
            "project-a",
            "active",
            "decision",
            "source-foreign",
        ),
        (
            "wrong-source",
            "insight",
            "client-a",
            "project-a",
            "active",
            "decision",
            "source-other",
        ),
        (
            "conflicted",
            "insight",
            "client-a",
            "project-a",
            "conflicted",
            "decision",
            "source-a",
        ),
        (
            "assumption",
            "insight",
            "client-a",
            "project-a",
            "active",
            "assumption",
            "source-a",
        ),
    ] {
        let revision = format!("v-{id}");
        sqlx::query("INSERT INTO records(id,wiki_id,kind,title,project_id,client_id,head_revision_id,generation,state) VALUES ($1,$2,'decision',$3,$4,$5,$6,1,$7)")
            .bind(id)
            .bind(wiki)
            .bind(id)
            .bind(project)
            .bind(client)
            .bind(&revision)
            .bind(state)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO revisions(id,record_id,parent_revision_id,body_markdown,author_id,created_at,epistemic_kind) VALUES ($1,$2,NULL,$3,'one','2026-11-21',$4)")
            .bind(&revision)
            .bind(id)
            .bind(format!("Synthetic {id}"))
            .bind(kind)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO source_references (revision_id,source_id) VALUES ($1,$2)")
            .bind(&revision)
            .bind(source)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    // A partly valid bibliography still cannot expose the wrong-scope record.
    sqlx::query("INSERT INTO source_references (revision_id,source_id) VALUES ('v-wrong-source','source-a')")
        .execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    f.client.reopen().await;

    let (status, data) = context(&f, SCOPE, true).await;
    assert_eq!(status, 200);
    assert_eq!(
        data,
        json!({
            "antecedentes": [{
                "record_id": saved.body["record_id"], "revision_id": saved.body["revision_id"],
                "title": "Documented RFD decision", "body_markdown": "Synthetic decision A",
                "epistemic_kind": "decision", "source_ids": ["source-a"]
            }],
            "preguntas_pendientes": []
        })
    );
    for (scope, id) in [(OTHER, "other"), (HOMONYM, "homonym")] {
        let (status, data) = context(&f, scope, true).await;
        assert_eq!(status, 200);
        assert_eq!(data["antecedentes"].as_array().unwrap().len(), 1);
        assert_eq!(data["antecedentes"][0]["record_id"], id);
    }
}

#[tokio::test]
async fn empty_denied_revoked_and_failed_are_not_interchangeable() {
    let f = Fixture::new().await;
    assert_eq!(context(&f, SCOPE, false).await.0, 401);
    let denied = context(&f, SCOPE, true).await;
    assert_eq!(denied.0, 403);
    assert_eq!(
        denied,
        context(&f, "client_id=client-a&project_id=missing", true).await
    );

    sqlx::query("UPDATE insight_grants SET can_read = true,can_write = false")
        .execute(&f.client.pool)
        .await
        .unwrap();
    assert_eq!(
        context(&f, SCOPE, true).await,
        (200, json!({"antecedentes": [],"preguntas_pendientes":[]}))
    );
    assert_eq!(
        context(&f, "client_id=client-b&project_id=project-a", true).await,
        denied
    );
    assert_eq!(
        context(
            &f,
            "client_id=client-a&project_id=project-a&task_id=synthetic-rfd-a",
            true
        )
        .await
        .0,
        400
    );
    assert_eq!(f.post(Fixture::payload(), verified).await.status, 403);

    sqlx::query("UPDATE insight_grants SET can_read = false")
        .execute(&f.client.pool)
        .await
        .unwrap();
    assert_eq!(context(&f, SCOPE, true).await, denied);
    f.client.pool.close().await;
    let (status, body) = context(&f, SCOPE, true).await;
    assert_eq!(status, 500);
    assert_eq!(body["code"], "internal_error");
    assert!(body.get("preguntas_pendientes").is_none());
}
