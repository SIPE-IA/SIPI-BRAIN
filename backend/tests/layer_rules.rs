mod common;

use common::TestClient;
use serde_json::json;

#[tokio::test]
async fn layer_rules_seed_three_layers_allow_only_admin_updates_and_validate_bounds() {
    let mut one = TestClient::knowledge().await;
    let mut admin = one.fork("admin").await;

    // 1. Authenticated programmer can read all 3 seeded canonical rules in deterministic order.
    let listed = one.get("/api/layer-rules").await;
    assert_eq!(listed.status, 200);
    let items = listed.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0]["layer_key"], "llmwiki_company");
    assert_eq!(items[1]["layer_key"], "depthwiki_private");
    assert_eq!(items[2]["layer_key"], "depthwiki_global");

    // 2. Programmer CANNOT update layer rules -> 403 forbidden without mutating state.
    let denied = one
        .post(
            "/api/admin/layer-rules/llmwiki_company",
            json!({
                "criteria_summary": "Intento de programador",
                "examples_text": "No debe guardarse"
            }),
        )
        .await;
    assert_eq!(denied.status, 403);

    // 3. Admin rejects invalid layer_key or empty / >1000-char fields with 400 invalid_input.
    let bad_key = admin
        .post(
            "/api/admin/layer-rules/unknown_layer",
            json!({
                "criteria_summary": "Valido",
                "examples_text": "Valido"
            }),
        )
        .await;
    assert_eq!(bad_key.status, 400);

    let too_long = "a".repeat(1001);
    let bad_len = admin
        .post(
            "/api/admin/layer-rules/depthwiki_private",
            json!({
                "criteria_summary": too_long,
                "examples_text": "Valido"
            }),
        )
        .await;
    assert_eq!(bad_len.status, 400);

    let empty_text = admin
        .post(
            "/api/admin/layer-rules/depthwiki_private",
            json!({
                "criteria_summary": "   ",
                "examples_text": "Valido"
            }),
        )
        .await;
    assert_eq!(empty_text.status, 400);

    // 4. Admin updates criteria and examples; changes persist across reopen with updated_by audit.
    let updated = admin
        .post(
            "/api/admin/layer-rules/depthwiki_private",
            json!({
                "criteria_summary": "Forma especifica de trabajo y flujo tecnico de cada agente.",
                "examples_text": "Plantillas de prompts internos, pasos de revision del agente."
            }),
        )
        .await;
    assert_eq!(updated.status, 200);
    assert_eq!(updated.body["layer_key"], "depthwiki_private");
    assert_eq!(updated.body["updated_by"], "admin");
    assert_eq!(
        updated.body["criteria_summary"],
        "Forma especifica de trabajo y flujo tecnico de cada agente."
    );

    admin.reopen().await;
    admin.session().await;
    admin.login("admin").await;
    let reloaded = admin.get("/api/layer-rules").await;
    assert_eq!(reloaded.status, 200);
    assert_eq!(
        reloaded.body["items"][1]["criteria_summary"],
        "Forma especifica de trabajo y flujo tecnico de cada agente."
    );
    assert_eq!(reloaded.body["items"][1]["updated_by"], "admin");
}
