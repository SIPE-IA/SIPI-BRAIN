# Modelo de datos — Spec 009: Grafo de dependencias técnicas

**Migración aditiva planificada:** `backend/migrations/postgres/0007_tech_dependency_graph.sql` (siguiente numeración libre tras `0006_semantic_search.sql`, sin alterar migraciones aplicadas; actualizar `TARGET_SCHEMA_VERSION` y allowlist en `backend/migrate/`).

## 1. Entidades y tablas relacionales (PostgreSQL 18)

### `tech_entities`
Representa un nodo técnico dentro de una wiki y ámbito autorizado.

| Columna | Tipo PostgreSQL | Restricciones |
|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` |
| `wiki_id` | `TEXT` | `NOT NULL REFERENCES wikis(id)` |
| `entity_type` | `TEXT` | `NOT NULL CHECK (entity_type IN ('client', 'service', 'sap_integration', 'repository', 'team'))` |
| `canonical_key` | `TEXT` | `NOT NULL CHECK (length(canonical_key) BETWEEN 1 AND 128 AND canonical_key COLLATE "C" !~ '[^A-Za-z0-9._:/-]')` |
| `name` | `TEXT` | `NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 200)` |
| `description` | `TEXT` | `NOT NULL DEFAULT '' CHECK (length(description) <= 2000)` |
| `client_id` | `TEXT` | `REFERENCES clients(id)` |
| `project_id` | `TEXT` | `REFERENCES projects(id)` |
| `company_id` | `TEXT` | Nullable; validado contra `company_compartments(wiki_id, company_id)` cuando no es nulo |
| `epistemic_kind` | `TEXT` | `NOT NULL CHECK (epistemic_kind IN ('verified_fact', 'decision', 'assumption'))` |
| `state` | `TEXT` | `NOT NULL CHECK (state IN ('active', 'retired'))` |
| `author_id` | `TEXT` | `NOT NULL REFERENCES users(id)` |
| `created_at` | `TEXT` | `NOT NULL` |
| `updated_at` | `TEXT` | `NOT NULL` |

- **Unicidad e integridad**:
  - `UNIQUE (wiki_id, id)` (para FKs compuestas del mismo wiki en aristas y vínculos).
  - Índice único parcial para evitar duplicados activos: `UNIQUE (wiki_id, entity_type, canonical_key) WHERE state = 'active'`.
  - Si `client_id IS NOT NULL AND project_id IS NOT NULL`, FK compuesta `(project_id, client_id) REFERENCES projects(id, client_id)`.
  - Trigger `validate_tech_entity_company_scope` análogo a `validate_record_company_scope()` en `0004`.

### `tech_entity_sources`
Asocia referencias inmutables de `original_sources` a cada `tech_entities` (mismo `wiki_id`).

| Columna | Tipo PostgreSQL | Restricciones |
|---|---|---|
| `entity_id` | `TEXT` | `NOT NULL REFERENCES tech_entities(id)` |
| `source_id` | `TEXT` | `NOT NULL REFERENCES original_sources(id)` |

- `PRIMARY KEY (entity_id, source_id)`
- Trigger `validate_tech_entity_source_scope`: verifica `original_sources.wiki_id = tech_entities.wiki_id`.

### `tech_dependency_edges`
Relación dirigida y tipada entre dos entidades técnicas del **mismo `wiki_id`**.

| Columna | Tipo PostgreSQL | Restricciones |
|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` |
| `wiki_id` | `TEXT` | `NOT NULL REFERENCES wikis(id)` |
| `source_entity_id` | `TEXT` | `NOT NULL` |
| `target_entity_id` | `TEXT` | `NOT NULL` |
| `relation_type` | `TEXT` | `NOT NULL CHECK (relation_type IN ('depends_on', 'integrates_with', 'owned_by', 'hosted_in', 'belongs_to', 'exposes'))` |
| `rationale` | `TEXT` | `NOT NULL CHECK (length(trim(rationale)) BETWEEN 1 AND 2000)` |
| `epistemic_kind` | `TEXT` | `NOT NULL CHECK (epistemic_kind IN ('verified_fact', 'decision', 'assumption'))` |
| `state` | `TEXT` | `NOT NULL CHECK (state IN ('active', 'superseded', 'disputed'))` |
| `superseded_by_edge_id` | `TEXT` | `REFERENCES tech_dependency_edges(id)` |
| `author_id` | `TEXT` | `NOT NULL REFERENCES users(id)` |
| `created_at` | `TEXT` | `NOT NULL` |
| `updated_at` | `TEXT` | `NOT NULL` |

- **Reglas estructurales**:
  - `CHECK (source_entity_id <> target_entity_id)` (sin auto-lazos triviales).
  - `FOREIGN KEY (wiki_id, source_entity_id) REFERENCES tech_entities(wiki_id, id)` y `FOREIGN KEY (wiki_id, target_entity_id) REFERENCES tech_entities(wiki_id, id)` (impide enlaces entre wikis a nivel de BD).
  - Índice único parcial: `UNIQUE (wiki_id, source_entity_id, target_entity_id, relation_type) WHERE state = 'active'`.
  - Índices de recorrido rápido:
    - `tech_edges_downstream_idx ON tech_dependency_edges(wiki_id, source_entity_id, state)`
    - `tech_edges_upstream_idx ON tech_dependency_edges(wiki_id, target_entity_id, state)`
  - Trigger `validate_tech_edge_scope()` en `0007_tech_dependency_graph.sql` (rama sin integrar en `main`, manteniendo `TARGET_SCHEMA_VERSION = 7`) y validación en servicio: permite enlazar dentro de la misma wiki una entidad compartida (`company_id IS NULL`) con una entidad restringida (`company_id = X`) si el autor tiene permiso de escritura sobre `X`, y rechaza siempre aristas entre dos compartimentos empresariales distintos (`company_id = A ↔ B`) o entre clientes distintos (`client_id = A ↔ B`).

### `tech_dependency_edge_sources`
Referencias a fuentes originales inmutables que respaldan cada arista (`PRIMARY KEY (edge_id, source_id)`), con trigger de pertenencia al mismo `wiki_id`.

### `tech_dependency_disputes`
Registra contradicciones abiertas cuando llega evidencia autorizada en desacuerdo sin sustitución explícita (`FR-005`).

| Columna | Tipo PostgreSQL | Restricciones |
|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` |
| `wiki_id` | `TEXT` | `NOT NULL REFERENCES wikis(id)` |
| `edge_id` | `TEXT` | `NOT NULL REFERENCES tech_dependency_edges(id)` |
| `proposed_target_entity_id` | `TEXT` | Nullable; si se indica, `FOREIGN KEY (wiki_id, proposed_target_entity_id) REFERENCES tech_entities(wiki_id, id)` |
| `note` | `TEXT` | `NOT NULL CHECK (length(trim(note)) BETWEEN 1 AND 2000)` |
| `original_source_ids` | `TEXT` | `NOT NULL` (JSON array ordenado de IDs de fuentes originales) |
| `contradicting_source_ids` | `TEXT` | `NOT NULL` (JSON array ordenado de IDs de fuentes contradictorias) |
| `author_id` | `TEXT` | `NOT NULL REFERENCES users(id)` |
| `created_at` | `TEXT` | `NOT NULL` |
| `state` | `TEXT` | `NOT NULL CHECK (state IN ('open', 'resolved'))` |

### `tech_entity_knowledge_links`
Vincula entradas de conocimiento (`records`) con entidades técnicas (`tech_entities`) dentro de la misma wiki (`FR-003`).

| Columna | Tipo PostgreSQL | Restricciones |
|---|---|---|
| `wiki_id` | `TEXT` | `NOT NULL REFERENCES wikis(id)` |
| `entity_id` | `TEXT` | `NOT NULL` |
| `record_id` | `TEXT` | `NOT NULL` |
| `link_kind` | `TEXT` | `NOT NULL CHECK (link_kind IN ('documents', 'impacts', 'governs', 'incident'))` |
| `author_id` | `TEXT` | `NOT NULL REFERENCES users(id)` |
| `created_at` | `TEXT` | `NOT NULL` |

- `PRIMARY KEY (wiki_id, entity_id, record_id, link_kind)`
- `FOREIGN KEY (wiki_id, entity_id) REFERENCES tech_entities(wiki_id, id)`
- `FOREIGN KEY (record_id) REFERENCES records(id)` (validado en transacción que `records.wiki_id = wiki_id` y ámbito compatible).
- Índice inverso: `tech_links_by_record_idx ON tech_entity_knowledge_links(wiki_id, record_id)`.

### `tech_graph_submissions`
Garantiza idempotencia atómica de escrituras (`FR-014`).

| Columna | Tipo PostgreSQL | Restricciones |
|---|---|---|
| `author_id` | `TEXT` | `NOT NULL REFERENCES users(id)` |
| `operation` | `TEXT` | `NOT NULL CHECK (operation IN ('create_entity', 'update_entity', 'retire_entity', 'create_edge', 'replace_edge', 'dispute_edge', 'link_record'))` |
| `submission_id` | `TEXT` | `NOT NULL` (UUID normalizado) |
| `payload_hash` | `TEXT` | `NOT NULL CHECK (length(payload_hash) = 64)` |
| `target_id` | `TEXT` | `NOT NULL` |
| `created_at` | `TEXT` | `NOT NULL` |

- `PRIMARY KEY (author_id, operation, submission_id)`

## 2. Transiciones de estado

- **`tech_entities.state`**: `active` → `retired` (conserva historial y relaciones históricas; una entidad `retired` no puede recibir nuevas aristas activas ni aparecer en recorridos operativos de impacto).
- **`tech_dependency_edges.state`**:
  - `active` → `superseded` (al registrarse una sustitución explícita con fuente autorizada; enlaza `superseded_by_edge_id`).
  - `active` + contradicción sin sustitución → la arista permanece en `active` y se inserta una fila `open` en `tech_dependency_disputes` con ambas listas de fuentes; en el canal de agentes, cualquier arista con disputa abierta queda excluida de hechos confirmados y se reporta aparte en `disputes`.
  - Sustitución explícita posterior sobre la arista disputada cierra la disputa (`resolved`) y promueve la nueva arista `active`.
