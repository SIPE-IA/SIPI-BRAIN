# Modelo de datos (Fase 1): Mapa visual por cuadros de capas de memoria y reglas de destino

**Feature**: `specs/002-layered-memory-ui/spec.md`  
**Migración propuesta**: `backend/migrations/0013_layered_memory_ui.sql`  
**Base heredada**: `specs/001-sipibrain-collective-memory/data-model.md` (migraciones `0001`–`0012`)

---

## 1. Extensiones de esquema SQLite (`0013_layered_memory_ui.sql`)

### 1.1 `agents` (extensión de columna)
Conserva `(id, name, active)` y añade metadato opcional de puerto para la tarjeta superior «Identidad + puerto» (`FR-001`):

| Campo | Tipo / Restricción | Regla |
|---|---|---|
| `port` | `INTEGER NULL CHECK(port IS NULL OR (port BETWEEN 1 AND 65535))` | Opcional. Cuando es `NULL`, la interfaz muestra «Sin puerto configurado»; nunca se inventa ni se descubre automáticamente. |

### 1.2 `records` (extensión de columna + índice)
Conserva todos los campos y disparadores existentes de `0003_knowledge.sql` y añade asociación directa opcional al compartimento de empresa (`FR-002`, `FR-004`, `FR-005`):

| Campo | Tipo / Restricción | Regla |
|---|---|---|
| `company_id` | `TEXT NULL` | Cuando no es `NULL`, debe cumplir el formato válido de identificador (`length(company_id) BETWEEN 1 AND 128`, sin carácter NUL, `NOT GLOB '*[^A-Za-z0-9._:-]*'`) y existir `(wiki_id, company_id)` en `company_compartments(wiki_id, company_id)`, impuesto mediante disparadores explícitos `record_company_insert` (`BEFORE INSERT`) y `record_company_update` (`BEFORE UPDATE OF wiki_id, company_id`). |

- **Índice nuevo**: `records_by_wiki_company ON records(wiki_id, company_id, id)`.
- **Regla de compatibilidad**: Los registros existentes sin `company_id` siguen operando sin ruptura; los registros guardados desde el destino `LLMWiki + empresa` establecen obligatoriamente `company_id` y requieren `CompanyPermission(User, write)` vigente.
- **Integridad de consulta**: Un registro de un compartimento empresarial es visible si `r.company_id = company_id` o si tiene al menos una fila en `company_fragments` con `(wiki_id, company_id, record_id)`. En consultas generales de `records`, cualquier registro con `company_id IS NOT NULL` solo se expone si el usuario posee `CompanyPermission(User, read)` vigente para `(wiki_id, company_id)` (`FR-004`, `001 FR-014`).

### 1.3 `layer_governance_rules` (tabla nueva `STRICT`)
Almacena las reglas descriptivas y ejemplos editables por el administrador para cada una de las tres capas (`FR-006`):

| Campo | Tipo / Restricción | Descripción |
|---|---|---|
| `layer_key` | `TEXT PRIMARY KEY CHECK(layer_key IN ('llmwiki_company', 'depthwiki_private', 'depthwiki_global'))` | Clave canónica inmutable de cada capa. |
| `title` | `TEXT NOT NULL CHECK(length(trim(title)) BETWEEN 1 AND 120)` | Título visible en español (p. ej. `LLMWiki por empresa`, `DepthWiki privado`, `DepthWiki global`). |
| `criteria_summary` | `TEXT NOT NULL CHECK(length(trim(criteria_summary)) BETWEEN 1 AND 1000)` | Criterio guía editable de qué conocimiento pertenece a esta capa. |
| `examples_text` | `TEXT NOT NULL CHECK(length(trim(examples_text)) BETWEEN 1 AND 1000)` | Ejemplos concretos editables mostrados en el cuadro y junto al selector de destino. |
| `updated_by` | `TEXT NULL REFERENCES users(id)` | Último administrador que modificó la regla (`NULL` para valores iniciales sembrados por migración). |
| `updated_at` | `TEXT NOT NULL` | Marca temporal RFC 3339 en UTC de la última actualización. |

- **Siembra inicial (3 filas canónicas)**:
  1. `llmwiki_company`: Lógica privada, decisiones, RFDs y conocimiento de trabajo específico de cada empresa y sus proyectos.
  2. `depthwiki_private`: Lógica operativa, formas de trabajo y manera específica de abordar proyectos propia de cada agente (no específica de una empresa por defecto).
  3. `depthwiki_global`: Lógica y patrones generalizados, aprobados y sin datos privados, reciclables en todo el flujo agéntico.

---

## 2. Entidades reutilizadas de `001` (sin alterar sus garantías)

| Entidad / Tabla | Uso en `002-layered-memory-ui` | Garantía preservada |
|---|---|---|
| `wikis`, `wiki_assignments` | Determinan las columnas de agentes visibles para el usuario autenticado. | Un agente no asignado jamás aparece en el mapa (`FR-004`). |
| `company_compartments`, `company_permissions` | Determinan los cuadros de empresa desplegables dentro de `LLMWiki` y el permiso `read`/`write` por usuario. | Sin permiso vigente y no revocado, la empresa es invisible y no revela metadatos (`FR-004`, `SC-002`). |
| `revisions`, `original_sources`, `conflicts`, `conflict_proposals` | Soportan el detalle de registros de empresa, procedencia y visualización de conflictos concurrentes pendientes. | No se fusiona ni elige automáticamente una propuesta vigente (Edge Case 7). |
| `private_experiences` | Almacena la lógica operativa propia de cada agente mostrada y creada al desplegar `DepthWiki privado`. | `owner_agent_id` derivado siempre de `wiki.agent_id`; nunca visible para otros agentes; entradas con `company_id` filtradas por permiso empresarial (`FR-004`, `FR-005`). |
| `global_patterns`, `global_pattern_candidates`, `global_publication_decisions`, `global_publication_approvers` | Soportan consulta aprobada, envío de propuestas y revisión exclusiva por aprobadores designados dentro del cuadro `DepthWiki global`. | Cero referencias inversas hacia empresas o experiencias privadas; publicación automática prohibida (`FR-005`, `FR-006`). |
| `secret_reservations` + Windows Credential Manager | Completamente aislados de todas las consultas y DTOs del mapa visual. | Cero aparición de secretos en cualquier cuadro (`FR-008`, `SC-003`). |

---

## 3. Proyecciones de aplicación y estado de interfaz

### 3.1 `MemoryMapSnapshot` (proyección de lectura del servidor)
- `agents: AgentMapColumn[]` — ordenado de forma determinista por `agent_id`:
  - `wiki_id: string`
  - `agent_id: string`
  - `agent_name: string`
  - `port: number | null`
  - `companies: CompanyCompartmentSummary[]` (`company_id`, `display_name`, `can_write`)
- `layer_rules: LayerGovernanceRule[]` — exactamente las 3 reglas ordenadas (`llmwiki_company`, `depthwiki_private`, `depthwiki_global`).
- `global_summary: GlobalLayerSummary`:
  - `approved_count: number`
  - `can_review_candidates: boolean` (derivado únicamente de `global_publication_approvers`; no incluye conteos de pendientes cuando es `false`).
- `nexus_boundary: NexusBoundaryInfo`:
  - `mediation_mode: "manual_pilot_approval"`
  - `live_integration_enabled: false`

### 3.2 `ActiveSelection` (estado único de inspección en UI)
Unión discriminada que garantiza que solo exista un contexto desplegado a la vez debajo del mapa superior (`FR-002`, `FR-003`):
- `null` (ningún cuadro desplegado)
- `{ kind: 'llmwiki', wikiId: string, companyId: string | null }`
- `{ kind: 'private', wikiId: string }`
- `{ kind: 'global' }`

---

## 4. Reglas de validación y transiciones de estado

1. **Invariantes fijas vs. reglas editables (`FR-006`)**:
   - Editar `criteria_summary` o `examples_text` en `layer_governance_rules` requiere `users.role = 'admin'` y `users.active = 1`.
   - Independientemente del texto configurado en `layer_governance_rules`, el backend impone siempre:
     - Destino `llmwiki_company`: requiere `wiki_assignment` activa + `CompanyPermission(User, write)` vigente + `company_id` existente en `company_compartments`.
     - Destino `depthwiki_private`: requiere `wiki_assignment` activa; persiste `owner_agent_id = wiki.agent_id`, `company_id = NULL`, `state = 'active'`.
     - Destino `depthwiki_global`: crea siempre un `GlobalPatternCandidate` en estado `pending_approval`; nunca crea directamente una fila en `global_patterns`.
2. **Transiciones de propuestas globales (`FR-006`)**:
   - `pending_approval → approved` (solo aprobador designado en `global_publication_approvers`, exigiendo `contains_private_or_company_info == false` y `confirmed_no_private_info == true`; crea `GlobalPattern` independiente en estado `approved`).
   - `pending_approval → rejected` (solo aprobador designado; motivo obligatorio; cero publicación).
3. **Transiciones de selección en UI (`FR-002`, `FR-003`)**:
   - Al cambiar `activeSelection` entre agentes, empresas o capas, la interfaz descarta el estado de detalle anterior antes de cargar el nuevo contexto, impidiendo atribuir registros de una empresa o agente a otro.
