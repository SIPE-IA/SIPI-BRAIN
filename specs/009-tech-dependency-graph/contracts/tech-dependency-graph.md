# Contratos de interfaz — Spec 009: Grafo de dependencias técnicas y recuperación híbrida

Todas las respuestas JSON emiten `Cache-Control: no-store`. Todos los DTO de entrada aplican `deny_unknown_fields` y rechazan campos de autoridad suministrados por el cliente (`author_id`, `agent_id`, `wiki_id` en el cuerpo).

## 1. Canal Web (sesión humana + Origin/CSRF)

Montado bajo `/api/wikis/{wiki_id}/...` en `backend/src/api.rs`. Requiere usuario autenticado activo y asignación vigente a `wiki_id` (sin bypass para administradores sin asignación; denegación uniforme `404 not_found`). Las entidades/registros con `company_id IS NOT NULL` exigen además `company_permissions` activo de lectura/escritura correspondiente.

### 1.1 Gestión de entidades técnicas
- `GET /api/wikis/{wiki_id}/graph/entities?entity_type=&q=&client_id=&project_id=&include_retired=false&limit=50`
  - Respuesta `200 OK`: `{ "items": [TechEntitySummary] }`.
- `POST /api/wikis/{wiki_id}/graph/entities`
  - Cuerpo: `{ "submission_id": "<uuid>", "entity_type": "client|service|sap_integration|repository|team", "canonical_key": "...", "name": "...", "description": "...", "client_id": null|"...", "project_id": null|"...", "company_id": null|"...", "epistemic_kind": "verified_fact|decision|assumption", "source_ids": ["..."] }`
  - Respuesta `201 Created`: `TechEntityDetail` (idempotente por `submission_id`; `409 idempotency_conflict` si difiere el payload).
- `GET /api/wikis/{wiki_id}/graph/entities/{entity_id}`
  - Respuesta `200 OK`: `TechEntityDetail` (metadatos, `source_ids`, aristas salientes/entrantes activas, disputas abiertas, registros vinculados autorizados).
- `POST /api/wikis/{wiki_id}/graph/entities/{entity_id}/retire`
  - Cuerpo: `{ "submission_id": "<uuid>", "reason": "..." }`
  - Respuesta `200 OK`: `TechEntityDetail` con `state: "retired"`.

### 1.2 Relaciones dirigidas, sustituciones, disputas y vínculos con conocimiento
- `POST /api/wikis/{wiki_id}/graph/edges`
  - Cuerpo: `{ "submission_id": "<uuid>", "source_entity_id": "...", "target_entity_id": "...", "relation_type": "depends_on|integrates_with|owned_by|hosted_in|belongs_to|exposes", "rationale": "...", "epistemic_kind": "verified_fact|decision|assumption", "source_ids": ["..."] }`
  - Respuesta `201 Created`: `DependencyEdge`.
- `POST /api/wikis/{wiki_id}/graph/edges/{edge_id}/transitions`
  - Cuerpo: `{ "submission_id": "<uuid>", "explicit_substitution": true|false, "new_target_entity_id": null|"...", "rationale": "...", "epistemic_kind": "verified_fact|decision", "source_ids": ["..."] }`
  - Si `explicit_substitution: true`: marca la arista anterior `superseded`, crea la nueva arista `active`, resuelve disputas abiertas de esa arista (`201 Created`, `{ "status": "edge_superseded", ... }`).
  - Si `explicit_substitution: false`: conserva la arista vigente y registra una fila `open` en `tech_dependency_disputes` con ambas listas de fuentes (`201 Created`, `{ "status": "dispute_recorded", ... }`).
- `POST /api/wikis/{wiki_id}/graph/links`
  - Cuerpo: `{ "submission_id": "<uuid>", "entity_id": "...", "record_id": "...", "link_kind": "documents|impacts|governs|incident" }`
  - Respuesta `201 Created`: `EntityKnowledgeLink`.

### 1.3 Análisis de impacto (estructural, siempre operativo aunque semántica esté apagada)
- `GET /api/wikis/{wiki_id}/graph/entities/{entity_id}/impact?direction=both|upstream|downstream&max_hops=2&limit=20`
  - Validación estricta: `max_hops` entero en `1..=3` (por defecto `2`), `limit` entero en `1..=50` (por defecto `20`), `direction` en `{upstream, downstream, both}`.
  - Ejecución en una sola transacción `REPEATABLE READ READ ONLY` con `WITH RECURSIVE ... CYCLE`.
  - Respuesta `200 OK`:
    ```json
    {
      "root_entity_id": "...",
      "direction": "both",
      "max_hops": 2,
      "entities": [
        { "entity_id": "...", "entity_type": "sap_integration", "name": "...", "hop_distance": 1, "source_ids": ["..."] }
      ],
      "edges": [
        { "edge_id": "...", "source_entity_id": "...", "target_entity_id": "...", "relation_type": "integrates_with", "hop_distance": 1, "state": "active", "source_ids": ["..."] }
      ],
      "disputes": [
        { "dispute_id": "...", "edge_id": "...", "note": "...", "original_source_ids": ["..."], "contradicting_source_ids": ["..."] }
      ],
      "linked_records": [
        { "record_id": "...", "revision_id": "...", "title": "...", "entity_id": "...", "hop_distance": 1, "source_ids": ["..."] }
      ]
    }
    ```

### 1.4 Recuperación híbrida (significado + expansión en grafo)
- `POST /api/wikis/{wiki_id}/hybrid-context`
  - Cuerpo: `{ "query": "...", "anchor_entity_ids": ["..."], "max_hops": 2, "limit": 10 }`
    - Al menos `query` no vacío (`1..=512` caracteres) o `anchor_entity_ids` no vacío (`1..=5` IDs).
    - `max_hops` entero en `1..=3` (por defecto `2`); `limit` entero en `1..=20` (por defecto `10`).
  - Respuesta `200 OK` (cuando hay resultados semánticos y/o anclas estructurales):
    ```json
    {
      "semantic_status": "enabled|unavailable",
      "records": [
        { "record_id": "...", "revision_id": "...", "title": "...", "origin": "semantic|graph_expansion", "hop_distance": 0, "source_ids": ["..."] }
      ],
      "entities": [
        { "entity_id": "...", "entity_type": "...", "name": "...", "hop_distance": 1, "source_ids": ["..."] }
      ],
      "edges": [
        { "edge_id": "...", "source_entity_id": "...", "target_entity_id": "...", "relation_type": "...", "hop_distance": 1, "source_ids": ["..."] }
      ]
    }
    ```
  - **Degradación explícita (`FR-012`)**: si `semantic_activation_state` está deshabilitado o falla la inferencia:
    - Si hay `anchor_entity_ids` válidos: devuelve `200 OK` con `semantic_status: "unavailable"` y la expansión estructural del grafo.
    - Si no hay `anchor_entity_ids` (consulta puramente por texto): devuelve `503 service_unavailable`, manteniendo intactos `/graph/entities`, `/graph/entities/{id}/impact` y `/records`.
  - Nunca incluye puntuaciones crudas (`score`/`distance`) ni conteos globales (`total`).

## 2. Canal privado de agentes (`mTLS → stdio` únicamente)

Montado **exclusivamente** en `insight_memory::private_router_with_semantic` y despachado en `backend/src/local_memory_stdio.rs` + `scripts/local_memory_mtls.py`. **Nunca** expuesto en HTTP público (`404` en `api.rs`).

Exige `VerifiedInsightAgent` y `authority()` vigente (`can_read = true` para lecturas; `can_write = true` + `insight_tasks` para escrituras; `401` sin principal verificado, `403` sin permiso o tras revocación). Todas las consultas de agente excluyen `assumption`, entidades `retired`, aristas `superseded` o con disputa `open`, y cualquier registro/entidad con fuentes fuera de `(wiki_id, project_id)`.

- `POST /api/agent-memory/v1/graph/entities` (escritura; exige `epistemic_kind IN ('verified_fact', 'decision')` y `source_ids` 100 % en `(wiki_id, project_id)`).
- `POST /api/agent-memory/v1/graph/edges` (escritura; misma regla epistémica y de fuentes).
- `POST /api/agent-memory/v1/graph/links` (escritura).
- `GET /api/agent-memory/v1/graph/entities/{entity_id}/impact?client_id=...&project_id=...&direction=both&max_hops=2&limit=20` (lectura bajo `REPEATABLE READ READ ONLY`).
- `POST /api/agent-memory/v1/hybrid-context`
  - Cuerpo: `{ "client_id": "...", "project_id": "...", "query": "...", "anchor_entity_ids": [], "max_hops": 2, "limit": 10 }`
  - Misma respuesta mínima y degradación explícita `503` / `semantic_status: "unavailable"` que el canal web, filtrada estrictamente al ámbito `(wiki_id, client_id, project_id)` y devolviendo disputas abiertas aparte en `disputes`.
