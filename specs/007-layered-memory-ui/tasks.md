---

description: "Lista de tareas ejecutable para implementar el mapa visual por cuadros de capas de memoria y reglas de destino"
---

# Tasks: Mapa visual por cuadros de capas de memoria y reglas de destino

**Input**: Documentos de diseño en `specs/002-layered-memory-ui/` (`spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/layered-memory-ui.md`, `quickstart.md`) y `.specify/memory/constitution.md`.

**Prerequisites**: `plan.md` (completo), `spec.md` (completo y aclarado), `research.md`, `data-model.md`, `contracts/layered-memory-ui.md`, `quickstart.md`.

**Tests**: Incluidos en cada historia de usuario y en fase de cierre conforme a `.specify/memory/constitution.md` (Verificación observable), `AGENTS.md` y `specs/002-layered-memory-ui/plan.md`. Todas las pruebas usan exclusivamente datos y secretos ficticios.

**Organization**: Tareas agrupadas por historia de usuario (`US1`–`US4`) para habilitar implementación incremental y validación independiente de cada historia.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Puede ejecutarse en paralelo (archivos distintos, sin dependencia de tareas incompletas).
- **[Story]**: Historia de usuario asociada (`[US1]`, `[US2]`, `[US3]`, `[US4]`).
- Cada tarea especifica rutas exactas del repositorio y cita textualmente las restricciones de validación de `data-model.md`.

## Path Conventions

- **Backend Rust**: `backend/migrations/`, `backend/src/`, `backend/tests/`
- **Frontend Vue 3 + TypeScript**: `frontend/src/`, `frontend/src/views/`, `frontend/src/components/`, `frontend/src/tests/`

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Verificar la línea base ejecutable y preparar la migración incremental de esquema sin alterar las migraciones `0001`–`0012`.

- [X] T001 Verificar línea base ejecutable de backend y frontend ejecutando `cargo test --manifest-path backend/Cargo.toml`, `cargo test --manifest-path backend/Cargo.toml --features spec001-exchange-contract`, `npm --prefix frontend run typecheck` y `npm --prefix frontend test -- --run` sobre `backend/` y `frontend/`.
- [X] T002 Crear la migración `backend/migrations/0013_layered_memory_ui.sql` añadiendo: `agents.port` (`INTEGER NULL CHECK(port IS NULL OR (port BETWEEN 1 AND 65535))`), `records.company_id` (`TEXT NULL` con disparadores explícitos `record_company_insert` en `BEFORE INSERT` y `record_company_update` en `BEFORE UPDATE OF wiki_id, company_id` validando formato de `company_id` —longitud 1..128, sin carácter NUL, `NOT GLOB '*[^A-Za-z0-9._:-]*'`— y existencia en `company_compartments(wiki_id, company_id)` cuando no es `NULL`, más el índice `records_by_wiki_company ON records(wiki_id, company_id, id)`), y la tabla `STRICT` `layer_governance_rules` (`layer_key TEXT PRIMARY KEY CHECK(layer_key IN ('llmwiki_company', 'depthwiki_private', 'depthwiki_global'))`, `title TEXT NOT NULL CHECK(length(trim(title)) BETWEEN 1 AND 120)`, `criteria_summary TEXT NOT NULL CHECK(length(trim(criteria_summary)) BETWEEN 1 AND 1000)`, `examples_text TEXT NOT NULL CHECK(length(trim(examples_text)) BETWEEN 1 AND 1000)`, `updated_by TEXT NULL REFERENCES users(id)`, `updated_at TEXT NOT NULL`) sembrada con las 3 filas canónicas en español profesional alineadas con `FR-005`.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Modelos compartidos, cliente tipado y endurecimiento base de permisos empresariales que bloquean todas las historias de usuario.

**⚠️ CRITICAL**: Ninguna historia de usuario debe comenzar antes de completar esta fase.

- [X] T003 [P] Extraer `PrivateExperience`, `PrivateExperienceState` (`active` | `outdated`) y `PrivateReviewStatus` (`unreviewed` | `verified` | `needs_review` | `outdated`) fuera del feature flag `spec001-exchange-contract`, y añadir los DTOs con `#[serde(deny_unknown_fields)]` (`MemoryMapSnapshot`, `AgentMapColumn`, `CompanyCompartmentSummary`, `GlobalLayerSummary`, `NexusBoundaryInfo`, `LayerGovernanceRule`, `LayerRuleInput`, `PrivateExperienceInput`, `company_id: Option<String>` en `RecordSummary`/`RecordDetail` y `port: Option<u16>` en `Wiki`) en `backend/src/models.rs`.
- [X] T004 [P] Definir los tipos TypeScript equivalentes (`MemoryMapSnapshot`, `AgentMapColumn`, `CompanyCompartmentSummary`, `GlobalLayerSummary`, `NexusBoundaryInfo`, `LayerKey`, `LayerGovernanceRule`, `LayerRuleInput`, `PrivateExperience`, `PrivateExperienceInput`, `ActiveSelection`, `company_id: string | null` en `RecordSummary`/`RecordDetail` y `port: number | null` en `Wiki`) en `frontend/src/types.ts`.
- [X] T005 Retirar `parse_private_experience` del feature flag `spec001-exchange-contract` y endurecer las consultas de registros existentes en `backend/src/db.rs` y `backend/src/services.rs` para que `GET /api/wikis/{wiki_id}/records` excluya y `GET /api/wikis/{wiki_id}/records/{record_id}` rechace con `403 forbidden` cualquier registro con `company_id IS NOT NULL` cuando el usuario no posea `company_permissions(subject_kind='user', action='read')` vigente, no revocado y no expirado (`FR-004`, `001 FR-014`).
- [X] T006 Añadir los métodos tipados `memoryMap()`, `companyRecords(wikiId, companyId, query?)`, `createCompanyRecord(wikiId, companyId, input)`, `privateExperiences(wikiId, q?)`, `createPrivateExperience(wikiId, input)`, `layerRules()` y `updateLayerRule(layerKey, input)` (depende de T004) respetando `X-CSRF-Token`, `credentials: 'same-origin'` y `cache: 'no-store'` en `frontend/src/api.ts`.

**Checkpoint**: Base de datos, DTOs, endurecimiento de aislamiento empresarial y cliente HTTP listos; las historias `US1`–`US4` pueden ejecutarse.

---

## Phase 3: User Story 1 - Visualizar el mapa general de capas de memoria por cuadros (Priority: P1) 🎯 MVP

**Goal**: Presentar la vista principal «solo cuadros» organizada dinámicamente por N columnas de agentes (`Agente` con `Identidad + puerto` → `LLMWiki` → `DepthWiki privado`) sobre el cuadro transversal `DepthWiki global` y la leyenda de frontera SIPI Nexus, con visibilidad estrictamente autorizada y textos en español profesional.

**Independent Test**: Abrir la vista principal con 4 agentes registrados (3 asignados al usuario y 1 no asignado, puertos mixtos y un secreto local creado); comprobar que aparecen solo los 3 agentes asignados con estética limpia solo por cuadros, etiquetas en español profesional, cero metadatos de agentes o empresas no autorizadas y cero valores secretos.

### Tests for User Story 1 ⚠️

> **NOTE: Escribir estas pruebas primero y comprobar que fallan antes de implementar.**

- [X] T007 [P] [US1] Crear pruebas de integración para `GET /api/memory-map` verificando visibilidad estrictamente autorizada para `programmer` y `admin`, escalado a N agentes (4+), `port` numérico vs `null`, omisión de compartimentos sin permiso `read` vigente, ausencia de conteos de candidatos globales para no aprobadores y cero fugas de secretos en `backend/tests/memory_map.rs`.
- [X] T008 [P] [US1] Crear pruebas unitarias de interfaz para el mapa visual «solo cuadros» verificando N columnas de agentes, `Identidad + puerto` / `Sin puerto configurado`, cuadro base transversal `DepthWiki global`, leyenda de frontera SIPI Nexus, estado vacío sin agentes asignados y etiquetas en español profesional en `frontend/src/tests/memory_map.spec.ts`.

### Implementation for User Story 1

- [X] T009 [US1] Implementar `services::memory_map` en `backend/src/services.rs` ejecutando una única transacción de lectura que devuelva `MemoryMapSnapshot` ordenado por `agent_id`: solo wikis con `wiki_assignments` activa (`users.active = 1 AND agents.active = 1`) y `agents.port`, solo `company_compartments` con `company_permissions(subject_kind='user', action='read')` vigente y no revocado (con `can_write` derivado de `action='write'`), las 3 filas de `layer_governance_rules`, `global_summary` (`approved_count` y `can_review_candidates` desde `global_publication_approvers`) y `nexus_boundary` (`mediation_mode: "manual_pilot_approval"`, `live_integration_enabled: false`).
- [X] T010 [US1] Registrar la ruta autenticada `GET /api/memory-map` bajo el middleware `protect` y `sessions` en `backend/src/api.rs`.
- [X] T011 [US1] Crear `frontend/src/views/MemoryMapView.vue` implementando el mapa «solo cuadros» (grid adaptable para N columnas de agentes con cuadro superior de agente + `Identidad + puerto` o `Sin puerto configurado`, cuadro `LLMWiki`, cuadro `DepthWiki privado` con subtítulo `Experiencias locales`, cuadro transversal `DepthWiki global` con subtítulo `Patrones aprobados y generalizados; sin datos privados`, leyenda `SIPI Nexus controla el registro y la aprobación; las flechas discontinuas representan transferencia autorizada.`, botones accesibles con `aria-pressed`/`aria-expanded` y renderizado escapado sin `v-html`).
- [X] T012 [US1] Integrar `MemoryMapView.vue` como vista principal tras iniciar sesión en `frontend/src/App.vue`, manteniendo accesibles sin regresiones la navegación superior hacia búsqueda manual, gestión de asignaciones, creación de secretos locales y vista clásica de wiki (`FR-009`).

**Checkpoint**: User Story 1 (MVP) es funcional y verificable de forma independiente.

---

## Phase 4: User Story 2 - Desplegar los compartimentos de empresa dentro del cuadro LLMWiki (Priority: P1)

**Goal**: Al seleccionar el cuadro `LLMWiki` de un agente, mantener el mapa superior fijo y desplegar debajo un único cuadro de inspección con los cuadros de empresas autorizadas, permitiendo abrir sus registros con autoría, proyecto y conflictos pendientes sin mezclar empresas ni agentes.

**Independent Test**: Tocar `LLMWiki` de Agente A despliega únicamente Empresa A (oculta Empresa B sin permiso), abre sus registros conservando `Conflicto pendiente` y detalle completo (`RecordView`), muestra estado vacío explícito en empresas vacías y rechaza con `403 forbidden` cualquier consulta o escritura directa a Empresa B.

### Tests for User Story 2 ⚠️

- [X] T013 [P] [US2] Crear pruebas de integración para `GET/POST /api/wikis/{wiki_id}/companies/{company_id}/records` y para el endurecimiento de `GET /api/wikis/{wiki_id}/records` y `GET /api/wikis/{wiki_id}/records/{record_id}` verificando aislamiento entre Empresa A y Empresa B, `403 forbidden` sin permiso `read`/`write`, `404 not_found` sin asignación de wiki, compatibilidad con `company_fragments`, idempotencia por `submission_id` y preservación del estado `conflicted` en `backend/tests/company_records_ui.rs`.
- [X] T014 [P] [US2] Crear pruebas de interfaz para el despliegue de empresas en `LLMWiki` verificando mapa fijo arriba + único cuadro debajo, despliegue de cuadros de empresa autorizados, listado y apertura de detalle de registros con indicador `Conflicto pendiente`, sustitución completa del contexto al cambiar de empresa o agente, y estados vacíos (`No hay empresas autorizadas` y `No hay registros en esta empresa`) en `frontend/src/tests/layer_inspector.spec.ts`.

### Implementation for User Story 2

- [X] T015 [US2] Implementar `services::list_company_records` (exige `assignment_on` + `require_company_permission(User, ..., Read)`, consulta registros donde `r.company_id = company_id` o exista enlace en `company_fragments` con `(wiki_id, company_id, record_id)`, filtros opcionales `project_id`, `q`, `limit` máx. 100 y `offset`) y `services::create_company_record` (exige `assignment_on` + `require_company_permission(User, ..., Write)`, valida existencia en `company_compartments(wiki_id, company_id)` e idempotencia por `submission_id`, persiste `records.company_id = company_id`) en `backend/src/services.rs`.
- [X] T016 [US2] Registrar `GET /api/wikis/{wiki_id}/companies/{company_id}/records` y `POST /api/wikis/{wiki_id}/companies/{company_id}/records` con validación de `company_id`, `Origin`, `X-CSRF-Token` y `#[serde(deny_unknown_fields)]` en `backend/src/api.rs`.
- [X] T017 [US2] Crear `frontend/src/components/LayerInspectorPanel.vue` con soporte inicial para `activeSelection = { kind: 'llmwiki', wikiId, companyId }` (cuadros de empresas autorizadas, listado de registros por empresa con proyecto, autoría e indicador `Conflicto pendiente` cuando `state === 'conflicted'`, apertura de detalle con `RecordView.vue`, enlace a vista de wiki/conflictos y estados vacíos en español profesional) e integrarlo debajo del mapa en `frontend/src/views/MemoryMapView.vue`.

**Checkpoint**: User Stories 1 y 2 funcionan y se validan de forma independiente.

---

## Phase 5: User Story 3 - Desplegar DepthWiki privado por agente y DepthWiki global (Priority: P1)

**Goal**: Extender el cuadro de inspección único debajo del mapa para que tocar `DepthWiki privado` despliegue y permita registrar la lógica operativa propia de cada agente (sin exigir empresa, aislada por agente) y tocar `DepthWiki global` despliegue los patrones aprobados reciclables (mostrando la cola de revisión exclusivamente a aprobadores designados en `global_publication_approvers`).

**Independent Test**: Tocar `DepthWiki privado` de Agente A permite consultar y registrar lógica operativa del agente sin empresa (invisible para Agente B); tocar `DepthWiki global` sustituye el contexto anterior, muestra solo patrones aprobados a usuarios comunes y habilita revisión/decisión solo para cuentas designadas en `global_publication_approvers` (rechazando con `403` a un `admin` no designado).

### Tests for User Story 3 ⚠️

- [X] T018 [P] [US3] Crear pruebas de integración para `GET/POST /api/wikis/{wiki_id}/private-experiences` verificando lectura/escritura por usuario asignado con `company_id = NULL`, `origin_kind = "ui_contribution"`, `state = "active"`, `review_status = "unreviewed"`, filtrado estricto de entradas privadas heredadas con `company_id` según `CompanyPermission(read)`, aislamiento entre Agente A y Agente B, `404 not_found` sin asignación de wiki y rechazo `403` a un `admin` no designado sobre `/api/global-patterns/candidates` en `backend/tests/private_depthwiki_ui.rs`.
- [X] T019 [US3] Ampliar `frontend/src/tests/layer_inspector.spec.ts` (depende de T014) cubriendo despliegue y alta operativa sin empresa en `DepthWiki privado`, estado vacío `No hay experiencias privadas registradas`, despliegue de `DepthWiki global` (patrones aprobados, estado vacío `No hay patrones globales aprobados`, visibilidad condicional de cola de aprobación solo cuando `can_review_candidates === true`) y reemplazo atómico del panel al alternar entre las tres capas.

### Implementation for User Story 3

- [X] T020 [US3] Implementar `services::list_ui_private_experiences` (exige `assignment_on`, filtra `owner_agent_id = wiki.agent_id AND state = 'active'` y `(company_id IS NULL OR permiso empresarial read vigente)`, filtro opcional `q`) y `services::create_ui_private_experience` (exige `assignment_on`, deriva `owner_agent_id = wiki.agent_id` y `author_id = user.id`, valida `title`, `body_markdown` y `origin_ref` no vacíos y `epistemic_kind IN ('verified_fact', 'decision', 'assumption')`, guarda `company_id = NULL`, `origin_kind = 'ui_contribution'`, `state = 'active'`, `review_status = 'unreviewed'`) en `backend/src/services.rs`.
- [X] T021 [US3] Registrar `GET /api/wikis/{wiki_id}/private-experiences` y `POST /api/wikis/{wiki_id}/private-experiences` con protección `Origin`/`X-CSRF-Token` y `#[serde(deny_unknown_fields)]` en `backend/src/api.rs`.
- [X] T022 [US3] Extender `frontend/src/components/LayerInspectorPanel.vue` y `frontend/src/views/MemoryMapView.vue` para los modos `activeSelection = { kind: 'private', wikiId }` (listado y registro de lógica operativa propia del agente sin exigir empresa) y `activeSelection = { kind: 'global' }` (búsqueda/listado de patrones aprobados, envío de propuestas y revisión/aprobación visible exclusivamente cuando `global_summary.can_review_candidates === true` consumiendo `/api/global-patterns*`), todo en español profesional y sin `v-html`.

**Checkpoint**: Las tres capas de memoria (`LLMWiki`, `DepthWiki privado` y `DepthWiki global`) son completamente desplegables y verificables bajo la misma mecánica visual.

---

## Phase 6: User Story 4 - Decidir y gobernar qué conocimiento va en cada capa (Priority: P2)

**Goal**: Incorporar la opción de gobierno por capa (criterios guía y ejemplos editables exclusivamente por el administrador y visibles en cada cuadro y junto al selector) y el selector unificado de capa destino al aportar nuevo conocimiento, manteniendo fijas las validaciones estructurales críticas del sistema.

**Independent Test**: El administrador edita y persiste los criterios de `llmwiki_company` y `depthwiki_private`, que se reflejan inmediatamente en los cuadros y junto al selector; un programador recibe `403 forbidden` al intentar editar reglas; desde el selector de destino, guardar en `LLMWiki` exige empresa autorizada con `can_write`, guardar en `DepthWiki privado` no exige empresa y enviar a `DepthWiki global` crea una propuesta en `pending_approval` exigiendo confirmación de ausencia de datos privados sin publicación automática.

### Tests for User Story 4 ⚠️

- [X] T023 [P] [US4] Crear pruebas de integración para `GET /api/layer-rules` y `POST /api/admin/layer-rules/{layer_key}` verificando las 3 filas sembradas (`llmwiki_company`, `depthwiki_private`, `depthwiki_global`), actualización y persistencia exclusiva por `admin` (`updated_by`, `updated_at`), validación de `layer_key` y longitudes (`length(trim(criteria_summary)) BETWEEN 1 AND 1000`, `length(trim(examples_text)) BETWEEN 1 AND 1000`), rechazo `403 forbidden` para `programmer` sin alterar estado y preservación de las invariantes fijas de guardado en `backend/tests/layer_rules.rs`.
- [X] T024 [P] [US4] Crear pruebas de interfaz para `LayerGovernancePanel.vue` y `LayerContributeForm.vue` verificando visualización de reglas por capa, edición habilitada solo para `admin`, validación obligatoria de empresa autorizada + captura de `kind`/`epistemic_kind`/fuente original (`source_ids`) al elegir `LLMWiki`, guardado sin empresa en `DepthWiki privado` y envío como propuesta pendiente con confirmación de ausencia de datos privados en `DepthWiki global` en `frontend/src/tests/layer_governance.spec.ts`.

### Implementation for User Story 4

- [X] T025 [US4] Implementar `services::list_layer_rules` (orden fijo `llmwiki_company`, `depthwiki_private`, `depthwiki_global`) y `services::update_layer_rule` (exige `access::admin_on`, valida `layer_key` canónico y longitudes `1..=1000` tras `trim` para `criteria_summary` y `examples_text`, persiste `updated_by = user.id` y `updated_at` RFC 3339 UTC) en `backend/src/services.rs`.
- [X] T026 [US4] Registrar `GET /api/layer-rules` y `POST /api/admin/layer-rules/{layer_key}` bajo sesión autenticada, `Origin`, `X-CSRF-Token` y `#[serde(deny_unknown_fields)]` en `backend/src/api.rs`.
- [X] T027 [P] [US4] Crear `frontend/src/components/LayerGovernancePanel.vue` en español profesional para mostrar las reglas y ejemplos de las 3 capas y habilitar exclusivamente cuando `user.role === 'admin'` la edición y persistencia de `criteria_summary` y `examples_text`.
- [X] T028 [P] [US4] Crear `frontend/src/components/LayerContributeForm.vue` en español profesional con selector unificado de capa destino (`LLMWiki por empresa`, `DepthWiki privado`, `Propuesta para DepthWiki global`), mostrando la regla guía vigente junto a cada opción e imponiendo las validaciones fijas: en `LLMWiki por empresa`, empresa autorizada con `can_write`, `kind` (`prompt` | `decision` | `note` | `rfd`), `epistemic_kind` (`verified_fact` | `decision` | `assumption`), generación de `submission_id` y captura/registro de fuente original (`createSource` → `source_ids`, cumpliendo el Principio 2 de la constitución); en `DepthWiki privado`, agente asignado sin empresa obligatoria; en `DepthWiki global`, confirmación de ausencia de datos privados y nota de anonimización (sin reclasificación de registros existentes).
- [X] T029 [US4] Integrar `LayerGovernancePanel.vue` y `LayerContributeForm.vue` en `frontend/src/views/MemoryMapView.vue`, mostrando el resumen de la regla vigente en cada cuadro de capa y recargando automáticamente el mapa y el inspector tras guardar cambios de reglas o nuevos aportes.

**Checkpoint**: Todas las historias de usuario (`US1`–`US4`) están completas y son verificables de forma independiente.

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Accesibilidad, verificación de cero regresiones sobre el piloto `001`, auditoría de secretos y ejecución íntegra de `quickstart.md`.

- [X] T030 [P] Revisar y pulir accesibilidad por teclado, foco visible, contraste «solo cuadros» y legibilidad para N agentes y N empresas (>3) verificando ausencia total de `v-html` en `frontend/src/views/MemoryMapView.vue`, `frontend/src/components/LayerInspectorPanel.vue`, `frontend/src/components/LayerGovernancePanel.vue` y `frontend/src/components/LayerContributeForm.vue`.
- [X] T031 [P] Verificar y ajustar si corresponde las pruebas de regresión del piloto en `frontend/src/tests/auth.spec.ts`, `frontend/src/tests/wiki.spec.ts`, `frontend/src/tests/search.spec.ts`, `frontend/src/tests/secrets.spec.ts` y `frontend/src/tests/global_patterns.spec.ts` confirmando acceso intacto a búsqueda manual, conflictos, asignaciones y secretos locales (`FR-008`, `FR-009`, `SC-003`, `SC-006`).
- [X] T032 Ejecutar la validación completa definida en `specs/002-layered-memory-ui/quickstart.md` (`cargo test --manifest-path backend/Cargo.toml`, `cargo test --manifest-path backend/Cargo.toml --features spec001-exchange-contract`, `npm --prefix frontend run typecheck`, `npm --prefix frontend test -- --run`, `npm --prefix frontend run build`) y registrar los resultados observados y cualquier comprobación manual pendiente en `specs/002-layered-memory-ui/quickstart.md`.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: Sin dependencias — inicia de inmediato (`T001` → `T002`).
- **Foundational (Phase 2)**: Depende de Phase 1 (`T002` bloquea `T005`) — **BLOQUEA** todas las historias de usuario.
- **User Stories (Phases 3–6)**: Todas dependen de completar Phase 2:
  - **US1 (P1)**: Independiente tras Phase 2 — conforma el **MVP**.
  - **US2 (P1)**: Depende de Phase 2 y acopla su panel de inspección en `MemoryMapView.vue` (de `US1`, tarea `T011`); su backend (`T013`, `T015`, `T016`) puede avanzar en paralelo con el frontend de `US1`.
  - **US3 (P1)**: Depende de Phase 2 y extiende `LayerInspectorPanel.vue` (creado en `T017`); su backend (`T018`, `T020`, `T021`) es independiente de `US2`.
  - **US4 (P2)**: Depende de Phase 2 y se acopla en `MemoryMapView.vue` (`T029`); su backend (`T023`, `T025`, `T026`) y sus componentes (`T027`, `T028`) pueden desarrollarse en paralelo con `US2`/`US3`.
- **Polish (Phase 7)**: Depende de completar las historias deseadas (`US1`–`US4`).

### Within Each User Story

1. Escribir pruebas de integración backend y pruebas unitarias frontend (`[P]`) y verificar que fallen antes de implementar.
2. Implementar servicios en `backend/src/services.rs`.
3. Registrar rutas HTTP en `backend/src/api.rs`.
4. Implementar vistas/componentes Vue 3 en `frontend/src/` y validar los tests de la historia antes de pasar al siguiente checkpoint.

---

## Parallel Opportunities & Examples

### Parallel Example: Foundational (Phase 2)
```text
Ola 1 (en paralelo tras T002):
- T003: Modelos Rust en backend/src/models.rs
- T004: Tipos TypeScript en frontend/src/types.ts

Ola 2 (en paralelo tras T003 y T004):
- T005: Endurecimiento de consultas y parse_private_experience en backend/src/db.rs y backend/src/services.rs
- T006: Cliente HTTP tipado en frontend/src/api.ts
```

### Parallel Example: User Story 1 (Phase 3)
```text
En paralelo al iniciar US1:
- T007: Pruebas de integración backend en backend/tests/memory_map.rs
- T008: Pruebas de interfaz frontend en frontend/src/tests/memory_map.spec.ts
```

### Parallel Example: User Story 2 & User Story 3 Backend
```text
En paralelo tras completar Phase 2:
- T013 + T015: Pruebas y servicios de compartimentos de empresa (US2)
- T018 + T020: Pruebas y servicios de DepthWiki privado UI (US3)
- T023 + T025: Pruebas y servicios de reglas de gobierno por capa (US4)
```

### Parallel Example: User Story 4 Frontend
```text
En paralelo dentro de US4:
- T027: LayerGovernancePanel.vue en frontend/src/components/LayerGovernancePanel.vue
- T028: LayerContributeForm.vue en frontend/src/components/LayerContributeForm.vue
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)
1. Completar Phase 1 (Setup + migración `0013`) y Phase 2 (Foundational).
2. Completar Phase 3 (`US1`: mapa visual por cuadros + `GET /api/memory-map` + pruebas).
3. **STOP & VALIDATE**: Verificar `US1` independientemente (`cargo test --test memory_map`, `npm --prefix frontend test -- --run memory_map.spec.ts`).

### Incremental Delivery
1. **Setup + Foundational** → Base migrada, tipos y aislamiento endurecido.
2. **US1 (P1)** → Mapa visual «solo cuadros» autorizado para N agentes (**MVP**).
3. **US2 (P1)** → Despliegue de compartimentos por empresa dentro de `LLMWiki` con conflictos y detalle.
4. **US3 (P1)** → Despliegue uniforme de `DepthWiki privado` por agente y `DepthWiki global` con revisión designada.
5. **US4 (P2)** → Reglas de gobierno editables por administrador + selector unificado de capa destino al guardar.
6. **Polish (Phase 7)** → Accesibilidad, regresión completa de `001` y ejecución de `quickstart.md`.

---

## Notes

- `[P]` indica archivos distintos sin dependencia de tareas incompletas.
- Respetar estrictamente la convención de idiomas: código e identificadores internos en inglés (`AGENTS.md`), etiquetas visibles de esta nueva interfaz en español profesional (`FR-011`).
- No modificar las migraciones existentes `0001`–`0012` ni exponer `secret_reservations` en ninguna consulta nueva.
- No asumir disponibilidad real de SIPI Nexus ni habilitar datos o secretos reales durante el piloto.
