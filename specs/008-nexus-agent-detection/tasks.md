---

description: "Lista de tareas ejecutable para implementar la detección local de agentes desde SIPI Nexus en reemplazo de Manage Assignments"
---

# Tasks: Detección de agentes desde SIPI Nexus (reemplazo de Manage Assignments)

**Input**: Documentos de diseño en `specs/003-nexus-agent-detection/` (`spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/nexus-agent-detection.md`, `quickstart.md`) y `.specify/memory/constitution.md`.

**Prerequisites**: `plan.md` (completo), `spec.md` (completo y aclarado 16/16), `research.md`, `data-model.md`, `contracts/nexus-agent-detection.md`, `quickstart.md`.

**Tests**: Incluidos en cada historia de usuario y en fase de cierre conforme a `.specify/memory/constitution.md` (Verificación observable), `AGENTS.md` y `specs/003-nexus-agent-detection/plan.md`. Todas las pruebas usan exclusivamente datos e instancias ficticias temporales de SIPI Nexus.

**Organization**: Tareas agrupadas por historia de usuario (`US1`–`US3`) para habilitar implementación incremental y validación independiente de cada historia.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Puede ejecutarse en paralelo (archivos distintos, sin dependencia de tareas incompletas).
- **[Story]**: Historia de usuario asociada (`[US1]`, `[US2]`, `[US3]`).
- Cada tarea especifica rutas exactas del repositorio y cita textualmente las restricciones de validación de `data-model.md`.

## Path Conventions

- **Backend Rust**: `backend/migrations/`, `backend/src/`, `backend/tests/`
- **Frontend Vue 3 + TypeScript**: `frontend/src/`, `frontend/src/views/`, `frontend/src/components/`, `frontend/src/tests/`

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Migración incremental de esquema y módulo lector local estrictamente de solo lectura contra `registry.db` de SIPI Nexus sin alterar migraciones `0001`–`0013`.

- [X] T001 Crear la migración `backend/migrations/0014_nexus_agent_detection.sql` añadiendo en `agents`: `connection_type TEXT NOT NULL DEFAULT 'a2a' CHECK(connection_type IN ('a2a', 'cli', 'foundry'))`, `ready_url TEXT NULL CHECK(ready_url IS NULL OR (length(trim(ready_url)) BETWEEN 1 AND 512 AND instr(ready_url, char(0)) = 0))`, `nexus_status TEXT NOT NULL DEFAULT 'active' CHECK(nexus_status IN ('active', 'unavailable', 'revoked', 'absent'))`, `source_origin TEXT NOT NULL DEFAULT 'local_seed' CHECK(source_origin IN ('local_seed', 'sipi_nexus'))`, `last_detected_at TEXT NULL`, el índice `agents_nexus_origin_status ON agents(source_origin, nexus_status, id)`, y la tabla `STRICT` singleton `nexus_detection_config` (`id INTEGER PRIMARY KEY CHECK(id = 1)`, `nexus_root_path TEXT NOT NULL CHECK(length(trim(nexus_root_path)) BETWEEN 1 AND 512 AND instr(nexus_root_path, char(0)) = 0)`, `nexus_data_dir TEXT NULL CHECK(nexus_data_dir IS NULL OR (length(trim(nexus_data_dir)) BETWEEN 1 AND 512 AND instr(nexus_data_dir, char(0)) = 0))`, `resolved_registry_path TEXT NULL`, `last_detected_at TEXT NULL`, `last_status TEXT NOT NULL CHECK(last_status IN ('unconfigured', 'ok', 'error'))`, `last_error_code TEXT NULL`, `last_summary_added INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_added >= 0)`, `last_summary_updated INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_updated >= 0)`, `last_summary_revoked INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_revoked >= 0)`, `last_summary_total INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_total >= 0)`, `updated_by TEXT NULL REFERENCES users(id)`, `updated_at TEXT NOT NULL`).
- [X] T002 Crear `backend/src/nexus_registry.rs` y exportarlo en `backend/src/lib.rs` implementando: validación de `nexus_root_path` local (sin ruta UNC `\\...`, sin carácter NUL, longitud `1..=512`, directorio existente con marcador estructural de SIPI Nexus `packages/nexus-registry`, `apps/agents/sipi-nexus` o `apps/monolith`), resolución determinista de `registry.db` (`nexus_data_dir` explícito → `<nexus_root_path>/registry.db` → `%LOCALAPPDATA%\sipi-nexus\registry.db`), apertura estricta `SqliteConnectOptions::new().filename(&path).read_only(true)` sin abrir jamás `.env`, proyección SQL exclusiva con `CAST`/`COALESCE` seguro para columnas sin afinidad de tipo de SQLite (`SELECT CAST(agent_id AS TEXT) AS agent_id, CAST(COALESCE(name, '') AS TEXT) AS name, CAST(connection_type AS TEXT) AS connection_type, CASE WHEN ready_url IS NULL THEN NULL ELSE CAST(ready_url AS TEXT) END AS ready_url, CASE WHEN revoked IN (1, '1', 'true', 'TRUE') THEN 1 ELSE 0 END AS revoked_flag FROM agents ORDER BY agent_id`, prohibido `SELECT *` o `secret_sha256`), validación de `agent_id` (`1..=64` `[A-Za-z0-9._-]`, no solo puntos) y `connection_type IN ('a2a', 'cli', 'foundry')`, y extracción opcional de puerto `Uri::port_u16()` solo para `a2a` con `http://` o `https://`.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Modelos compartidos Rust/TypeScript, regla centralizada de acceso para agentes detectados de SIPI Nexus y cliente HTTP tipado.

**⚠️ CRITICAL**: Ninguna historia de usuario debe comenzar antes de completar esta fase.

- [X] T003 [P] Añadir en `backend/src/models.rs` los tipos y DTOs con `#[serde(deny_unknown_fields)]`: `AgentConnectionType` (`a2a` | `cli` | `foundry`), `NexusAgentStatus` (`active` | `unavailable` | `revoked` | `absent`), `NexusDetectionConfigInput` (`nexus_root_path`, `nexus_data_dir`), `NexusDetectionSummary` (`added`, `updated`, `revoked_or_absent`, `total`), `DetectedNexusAgent` (`agent_id`, `wiki_id`, `name`, `connection_type`, `port`, `nexus_status`, `read_only`, `last_detected_at`), `NexusDetectionState`, `MemoryMapQuery` (`include_inactive`), y extender `AgentMapColumn` (`connection_type`, `nexus_status`, `read_only`) y `MemoryMapSnapshot` (`nexus_sync_warning`, `has_inactive_agents`).
- [X] T004 [P] Definir los tipos TypeScript equivalentes (`AgentConnectionType`, `NexusAgentStatus`, `NexusDetectionConfigInput`, `NexusDetectionSummary`, `DetectedNexusAgent`, `NexusDetectionState`, y extensión de `AgentMapColumn` y `MemoryMapSnapshot`) en `frontend/src/types.ts`.
- [X] T005 Implementar `access::wiki_access_on(conn, user_id, wiki_id, require_write)` en `backend/src/access.rs` (para `source_origin = 'sipi_nexus'`: lectura permitida a todo usuario activo incluso en `revoked`/`absent`, escritura permitida solo en `active`/`unavailable` y bloqueada con `403 forbidden` en `revoked`/`absent`; para `source_origin = 'local_seed'`: mantiene `wiki_assignments`) y adoptarlo en las operaciones de lectura/escritura y en `services::wikis` (`GET /api/wikis`, incluyendo wikis `source_origin = 'sipi_nexus'` accesibles para que «Abrir vista completa de wiki y conflictos» funcione en agentes detectados) en `backend/src/services.rs`, conservando intacto `require_company_permission` en compartimentos empresariales (`FR-005`, `FR-006`, `FR-008`).
- [X] T006 Añadir en `frontend/src/api.ts` (depende de `T004`) los métodos tipados `nexusDetection()`, `configureNexusDetection(input)`, `detectNexusAgents()` y el parámetro opcional `includeInactive` en `memoryMap(includeInactive?)` respetando `X-CSRF-Token`, `credentials: 'same-origin'` y `cache: 'no-store'`.

**Checkpoint**: Migración `0014`, lector solo lectura de Nexus, DTOs, regla centralizada de acceso y cliente HTTP listos.

---

## Phase 3: User Story 1 - Configurar el origen de SIPI Nexus y detectar agentes registrados (Priority: P1) 🎯 MVP

**Goal**: Retirar «Manage assignments» de la interfaz y reemplazarlo por «Detectar en SIPI Nexus», permitiendo exclusivamente al administrador configurar la ruta local de SIPI Nexus y ejecutar una detección segura (sin leer ni exponer credenciales ni huellas) con diagnóstico claro de errores.

**Independent Test**: Configurar una carpeta temporal válida de SIPI Nexus con `registry.db` conteniendo 3 agentes (`a2a` con puerto, `cli` y `foundry`, cada uno con `secret_sha256` ficticio); verificar ausencia de «Manage assignments», detección exacta de los 3 agentes sin exponer `secret_sha256`, bloqueo `403` a programadores al intentar configurar/detectar, y rechazo `400` en rutas inválidas sin sobrescribir configuración previa.

### Tests for User Story 1 ⚠️

> **NOTE: Escribir estas pruebas primero y comprobar que fallan antes de implementar.**

- [X] T007 [P] [US1] Crear pruebas de integración en `backend/tests/nexus_agent_detection.rs` para `GET /api/nexus-detection`, `POST /api/admin/nexus-detection/config` y `POST /api/admin/nexus-detection/detect` cubriendo: detección de los 3 tipos (`a2a` con puerto de `ready_url`, `cli`, `foundry`), caso válido con `0` agentes registrados en `registry.db` sin inventar agentes, ausencia total de `secret_sha256` o credenciales en respuestas, bloqueo `403 forbidden` a `programmer` y ocultación de `nexus_root_path`/`nexus_data_dir` a `programmer`, y rechazo `400 invalid_input` en rutas UNC/inexistentes/sin `registry.db` conservando la configuración válida previa.
- [X] T008 [P] [US1] Crear pruebas unitarias de interfaz en `frontend/src/tests/nexus_detection.spec.ts` verificando ausencia total de `Manage assignments`, presencia de `Detectar en SIPI Nexus`, formulario y botones habilitados solo para `admin`, vista de solo lectura para `programmer`, renderizado en español profesional de los 3 tipos (`Agente local (a2a)`, `CLI de usuario (cli)`, `Foundry (foundry)`), estado explícito de `0` agentes registrados en SIPI Nexus y diagnóstico claro ante error.

### Implementation for User Story 1

- [X] T009 [US1] Implementar `services::nexus_detection_state`, `services::configure_and_detect_nexus` y `services::detect_nexus_agents` en `backend/src/services.rs` (usando `nexus_registry::read_local_registry`, `access::admin_on` en mutaciones, transacción `BEGIN IMMEDIATE` con upsert idempotente de `agents`/`wikis` con `source_origin = 'sipi_nexus'` y `0` filas creadas en `company_permissions`, y validación completa antes de persistir `nexus_detection_config`).
- [X] T010 [US1] Registrar `GET /api/nexus-detection`, `POST /api/admin/nexus-detection/config` y `POST /api/admin/nexus-detection/detect` bajo autenticación, `Origin`, `X-CSRF-Token` y `#[serde(deny_unknown_fields)]` en `backend/src/api.rs`.
- [X] T011 [US1] Crear `frontend/src/views/NexusDetectionView.vue` en español profesional (formulario `Ruta local de SIPI Nexus` y `Directorio de datos de SIPI Nexus (opcional)` solo para `admin`, acciones `Guardar y detectar en SIPI Nexus` y `Detectar ahora`, resumen de conteos y tabla de agentes detectados por tipo, puerto o `Sin puerto configurado` y estado, sin credenciales ni `v-html`).
- [X] T012 [US1] Retirar `Manage assignments` y `AssignmentsView` de `frontend/src/App.vue` y sustituirlos por el botón de navegación `Detectar en SIPI Nexus` que renderiza `NexusDetectionView.vue`, refresca `wikis` y el mapa tras completar una detección, y permite abrir `WikiView` para cualquier agente detectado (`FR-001`).

**Checkpoint**: User Story 1 (MVP) es funcional y verificable de forma independiente.

---

## Phase 4: User Story 2 - Visualizar en el mapa por cuadros los agentes detectados desde SIPI Nexus (Priority: P1)

**Goal**: Sincronizar automáticamente los agentes de SIPI Nexus al abrir o actualizar el mapa por cuadros, mostrando las 3 categorías (`a2a`, `cli`, `foundry` con «Conexión no disponible») a todo usuario autenticado mientras `LLMWiki` conserva el aislamiento estricto por permisos empresariales.

**Independent Test**: Con un usuario `programmer` sin asignaciones manuales previas, abrir el mapa tras configurar SIPI Nexus y comprobar que aparecen automáticamente las columnas de los agentes `a2a`, `cli` y `foundry` (con indicador `Conexión no disponible` en `foundry` y sin puerto inventado en `cli`/`foundry`), que puede usar `DepthWiki privado` y `DepthWiki global`, y que en `LLMWiki` no obtiene permisos empresariales automáticos.

### Tests for User Story 2 ⚠️

- [X] T013 [US2] Ampliar `backend/tests/nexus_agent_detection.rs` (depende de `T007`) verificando sincronización automática en `GET /api/memory-map`, visibilidad automática de los 3 tipos (`a2a`, `cli`, `foundry`) para un `programmer` sin filas en `wiki_assignments`, `0` permisos empresariales otorgados automáticamente al detectar un nuevo agente, aislamiento de compartimentos `LLMWiki` intacto y aviso `nexus_sync_warning` sin pérdida de datos cuando `registry.db` queda temporalmente inaccesible.
- [X] T014 [P] [US2] Ampliar `frontend/src/tests/memory_map.spec.ts` cubriendo la visualización de `Agente local (a2a)`, `CLI de usuario (cli)` y `Foundry (foundry)` con distintivo `Conexión no disponible`, ausencia de puerto inventado en `cli`/`foundry` y aviso no destructivo `nexus_sync_warning`.

### Implementation for User Story 2

- [X] T015 [US2] Actualizar `services::memory_map` en `backend/src/services.rs` y la ruta `GET /api/memory-map` en `backend/src/api.rs` para aceptar `?include_inactive=false|true`, ejecutar sincronización automática en solo lectura si existe `nexus_detection_config` (capturando fallos temporales en `nexus_sync_warning` sin perder datos), proyectar columnas `sipi_nexus` a todo usuario autenticado con `connection_type`, `nexus_status`, `read_only` y `has_inactive_agents` (ocultando por defecto los legados `local_seed` ausentes en Nexus y mostrándolos en solo lectura como `absent` solo cuando `include_inactive=true`), y mantener el filtro `company_permissions` en `LLMWiki`.
- [X] T016 [US2] Actualizar `frontend/src/views/MemoryMapView.vue` para mostrar el tipo de conexión en cada cuadro de agente (`Agente local (a2a)`, `CLI de usuario (cli)`, `Foundry (foundry)`), el distintivo `Conexión no disponible` en `foundry`, y el banner informativo `nexus_sync_warning` cuando exista.

**Checkpoint**: User Stories 1 y 2 funcionan y se validan de forma independiente.

---

## Phase 5: User Story 3 - Reflejar cambios y revocaciones de agentes desde SIPI Nexus sin perder memoria (Priority: P2)

**Goal**: Mantener idempotencia ante detecciones repetidas, actualizar metadatos conservando historial, ocultar por defecto agentes revocados o ausentes en SIPI Nexus y habilitar su consulta histórica en modo solo lectura mediante el filtro `Mostrar revocados/inactivos`, bloqueando escrituras en backend y frontend.

**Independent Test**: Guardar una entrada en `DepthWiki privado` de un agente `cli` detectado, marcar `revoked = 1` en `registry.db` de SIPI Nexus y refrescar el mapa; comprobar que desaparece de la vista activa, reaparece al activar `Mostrar revocados/inactivos` como `Revocado — solo lectura` conservando la entrada intacta, y rechaza escrituras con `403 forbidden`.

### Tests for User Story 3 ⚠️

- [X] T017 [US3] Ampliar `backend/tests/nexus_agent_detection.rs` (depende de `T013`) verificando actualización de nombre/`ready_url` conservando memoria previa, idempotencia de detecciones consecutivas (`added = 0`, cero duplicados), transición a `revoked` y `absent` (incluidos agentes legados `local_seed` ausentes en Nexus) preservando `records`, `original_sources` y `private_experiences`, ocultación por defecto en `GET /api/memory-map`, inclusión con `?include_inactive=true` (`read_only: true`) y rechazo `403 forbidden` en cualquier escritura sobre agente `revoked` o `absent`.
- [X] T018 [US3] Ampliar `frontend/src/tests/memory_map.spec.ts` (depende de `T014`) y `frontend/src/tests/layer_inspector.spec.ts` verificando el filtro `Mostrar revocados/inactivos`, distintivos `Revocado — solo lectura` y `Ausente — solo lectura`, consulta histórica permitida, bloqueo de formularios de alta en `LayerInspectorPanel.vue` y exclusión de agentes `read_only` en `LayerContributeForm.vue`.

### Implementation for User Story 3

- [X] T019 [US3] Añadir el filtro explícito `Mostrar revocados/inactivos` (`includeInactive`) y distintivos de solo lectura en `frontend/src/views/MemoryMapView.vue`, deshabilitar los formularios de escritura con aviso de solo lectura cuando `currentAgent.read_only === true` en `frontend/src/components/LayerInspectorPanel.vue`, y excluir agentes `read_only` del selector de aportes nuevos en `frontend/src/components/LayerContributeForm.vue`.

**Checkpoint**: Todas las historias de usuario (`US1`–`US3`) están completas y verificadas de forma independiente.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Ajuste de pruebas de regresión de `App.vue`, auditoría de seguridad/español y ejecución íntegra de `quickstart.md`.

- [X] T020 [P] Actualizar `frontend/src/tests/auth.spec.ts` para reflejar el reemplazo de `Manage assignments` por `Detectar en SIPI Nexus` (verificando ausencia total de `Manage assignments`, acceso a `Detectar en SIPI Nexus` y conservación de `Sign out`, `Global patterns` y `Create local secret`).
- [X] T021 [P] Auditar ausencia de `v-html` en `frontend/src/views/NexusDetectionView.vue` y `MemoryMapView.vue`, ausencia de lectura de `.env` o `secret_sha256` en `backend/src/nexus_registry.rs`, y consistencia en español profesional (`FR-010`).
- [X] T022 Ejecutar la batería completa de validación de `specs/003-nexus-agent-detection/quickstart.md` (`cargo test --manifest-path backend/Cargo.toml`, `cargo test --manifest-path backend/Cargo.toml --features spec001-exchange-contract`, `vue-tsc -p frontend/tsconfig.json --noEmit`, `vitest run --root frontend`, `vite build frontend`) y documentar la evidencia y comprobaciones pendientes en `specs/003-nexus-agent-detection/quickstart.md`.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: Inicia de inmediato (`T001` → `T002`).
- **Foundational (Phase 2)**: Depende de Phase 1 (`T001`, `T002`) — **BLOQUEA** todas las historias de usuario.
- **User Stories (Phases 3–5)**: Todas dependen de Phase 2:
  - **US1 (P1)**: Independiente tras Phase 2 — conforma el **MVP**.
  - **US2 (P1)**: Depende de `US1` (`T009`, `T011`) para enlazar el sincronizador y la vista de mapa.
  - **US3 (P2)**: Depende de `US2` (`T015`, `T016`) para añadir el filtro `Mostrar revocados/inactivos` y el modo solo lectura sobre las columnas sincronizadas.
- **Polish (Phase 6)**: Depende de completar `US1`–`US3`.

### Parallel Opportunities & Examples

```text
Foundational — Ola 1 (en paralelo tras Phase 1):
- T003: Modelos Rust en backend/src/models.rs
- T004: Tipos TypeScript en frontend/src/types.ts

Foundational — Ola 2 (en paralelo tras T003 y T004):
- T005: Regla centralizada wiki_access_on en backend/src/access.rs y backend/src/services.rs
- T006: Cliente HTTP tipado en frontend/src/api.ts

User Story 1 — Pruebas en paralelo:
- T007: Pruebas backend en backend/tests/nexus_agent_detection.rs
- T008: Pruebas frontend en frontend/src/tests/nexus_detection.spec.ts

Polish — En paralelo antes de T022:
- T020: Actualización de frontend/src/tests/auth.spec.ts
- T021: Auditoría de seguridad y español profesional
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)
1. Completar Phase 1 (migración `0014` + lector solo lectura `nexus_registry.rs`) y Phase 2 (modelos, `wiki_access_on`, cliente HTTP).
2. Completar Phase 3 (`US1`: endpoints `/api/nexus-detection*`, `NexusDetectionView.vue`, reemplazo de `Manage assignments` en `App.vue`).
3. **STOP & VALIDATE**: Verificar `US1` (`cargo test --test nexus_agent_detection`, `vitest run nexus_detection.spec.ts`).

### Incremental Delivery
1. **Setup + Foundational** → Esquema, lector solo lectura y reglas de acceso listos.
2. **US1 (P1)** → Reemplazo de `Manage assignments` por `Detectar en SIPI Nexus` (**MVP**).
3. **US2 (P1)** → Refresco automático y visualización de los 3 tipos (`a2a`, `cli`, `foundry`) en el mapa por cuadros.
4. **US3 (P2)** → Revocación/desaparición en solo lectura con filtro `Mostrar revocados/inactivos` y preservación histórica.
5. **Polish (Phase 6)** → Regresión de `auth.spec.ts`, auditoría de seguridad y validación completa de `quickstart.md`.

---

## Notes

- No modificar las migraciones existentes `0001`–`0013`.
- Jamás leer `.env` ni seleccionar `secret_sha256` desde `registry.db` de SIPI Nexus.
- Código e identificadores en inglés (`AGENTS.md`); etiquetas visibles de la interfaz en español profesional (`FR-010`).
