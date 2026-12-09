---

description: "Lista de tareas ejecutable para Spec 009 — Grafo de dependencias técnicas y recuperación híbrida"
---

# Tasks: Grafo de dependencias técnicas y recuperación híbrida de contexto

**Input**: Design documents from `/specs/009-tech-dependency-graph/`

**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/tech-dependency-graph.md`, `quickstart.md`

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Puede ejecutarse en paralelo (archivos distintos, sin dependencia de tareas incompletas)
- **[Story]**: Historia de usuario a la que pertenece (`US1`, `US2`, `US3`)

## Phase 1: Setup (Preparación compartida)

- [X] T001 Crear el corpus sintético reproducible de ≥20 entidades técnicas (clientes, servicios, SAP, repositorios, equipos), cadenas de 3 saltos, ciclo explícito y ≥10 consultas transversales etiquetadas en `backend/tests/fixtures/graph-009/corpus.json`

---

## Phase 2: Foundational (Prerrequisitos bloqueantes)

**Purpose**: Esquema relacional en PostgreSQL 18 y compatibilidad con el migrador aislado antes de cualquier historia de usuario.

- [X] T002 Crear migración aditiva `backend/migrations/postgres/0007_tech_dependency_graph.sql` con las 7 tablas (`tech_entities`, `tech_entity_sources`, `tech_dependency_edges`, `tech_dependency_edge_sources`, `tech_dependency_disputes`, `tech_entity_knowledge_links`, `tech_graph_submissions`), FKs compuestas de aislamiento, triggers de ámbito e índices de recorrido
- [X] T003 Actualizar `TARGET_SCHEMA_VERSION = 7` en `backend/migrate/src/cutover_state.rs` y registrar las 7 tablas aditivas de `0007` en `backend/migrate/src/preflight.rs` para preservar compatibilidad de `sipibrain-migrate`
- [X] T004 Exportar los nuevos módulos `tech_graph` y `hybrid_context` en `backend/src/lib.rs`

**Checkpoint**: Esquema `0007` y `backend/migrate` compatibles — las historias de usuario pueden implementarse.

---

## Phase 3: User Story 1 — Registrar y consultar el grafo de dependencias técnicas (Priority: P1) 🎯 MVP

**Goal**: CRUD gobernado, historial, sustituciones/disputas explícitas, vínculos con conocimiento y análisis de impacto acotado (1–3 saltos con ciclos) dentro del ámbito autorizado.

**Independent Test**: Sembrar entidades y aristas en dos wikis y dos compartimentos/proyectos; comprobar persistencia, idempotencia, aislamiento fail-closed (`404`/`403`) y recorrido de impacto con ciclos (`SC-001`, `SC-002`).

- [X] T005 [US1] Implementar modelos, validaciones, CRUD idempotente (`db::write`), sustituciones/disputas y consulta recursiva de impacto (`WITH RECURSIVE ... CYCLE`, `REPEATABLE READ READ ONLY`) en `backend/src/tech_graph.rs`
- [X] T006 [US1] Montar rutas web `/api/wikis/{wiki_id}/graph/*` (sesión, CSRF/Origin, asignación vigente, `company_permissions`, `Cache-Control: no-store` y `404` uniforme) en `backend/src/api.rs`
- [X] T007 [US1] Montar rutas privadas de agente `/api/agent-memory/v1/graph/*` exclusivamente en `backend/src/insight_memory.rs`, `backend/src/local_memory_stdio.rs` y `scripts/local_memory_mtls.py` (nunca en HTTP público)
- [X] T008 [P] [US1] Escribir y ejecutar pruebas de contrato, idempotencia, disputas, aislamiento y canal privado en `backend/tests/tech_graph_contract.rs` (`SC-001`)
- [X] T009 [P] [US1] Escribir y ejecutar pruebas de análisis de impacto (1–3 saltos, aguas arriba/abajo/ambos, ciclos `A → B → C → A`, exclusión de aristas sustituidas y revocación en vuelo) en `backend/tests/tech_graph_impact.rs` (`SC-002`)

**Checkpoint**: US1 completa y verificada de forma independiente (`SC-001`, `SC-002`).

---

## Phase 4: User Story 2 — Recuperación híbrida de contexto (Priority: P2)

**Goal**: Combinar búsqueda semántica exacta (`006`) con expansión acotada sobre el grafo técnico dentro de una instantánea `REPEATABLE READ READ ONLY`, con degradación explícita ante indisponibilidad semántica.

**Independent Test**: Ejecutar las ≥10 consultas transversales de `backend/tests/fixtures/graph-009/corpus.json` comparando solo significado vs híbrido en web y canal privado de agente (`SC-003`, `SC-004`).

- [X] T010 [US2] Implementar recuperación híbrida (`web_hybrid_context` y `agent_hybrid_context`) con autorización previa, fusión determinista deduplicada y degradación segura ante `503`/semántica deshabilitada en `backend/src/hybrid_context.rs`
- [X] T011 [US2] Montar `POST /api/wikis/{wiki_id}/hybrid-context` en `backend/src/api.rs` y `POST /api/agent-memory/v1/hybrid-context` solo en el canal privado (`backend/src/insight_memory.rs`, `backend/src/local_memory_stdio.rs`, `scripts/local_memory_mtls.py`)
- [X] T012 [US2] Escribir y ejecutar pruebas de recuperación híbrida (`SC-003` mejora frente a solo significado, cero fugas, cero texto crudo de fuentes, p95 < 250 ms y `SC-004` degradación segura) en `backend/tests/hybrid_context_contract.rs`

**Checkpoint**: US1 y US2 verificadas en ambos canales (`SC-001`–`SC-004`).

---

## Phase 5: User Story 3 — Análisis de impacto, contradicciones y procedencia en interfaz web (Priority: P3)

**Goal**: Pestaña accesible **Dependencies** en la interfaz web para explorar entidades, registrar vínculos, inspeccionar impacto aguas arriba/abajo, ver disputas abiertas y consultar contexto híbrido sin perder la navegación estándar.

**Independent Test**: Probar navegación por teclado, filtros por tipo y dirección, disputas abiertas, enlaces a entradas/fuentes autorizadas y degradación `503` en Vitest (`SC-005`).

- [X] T013 [P] [US3] Definir tipos TypeScript de entidades, aristas, disputas, impacto y contexto híbrido en `frontend/src/types.ts` y métodos de cliente HTTP en `frontend/src/api.ts`
- [X] T014 [US3] Crear el componente accesible `frontend/src/components/DependencyGraphView.vue` reutilizando `frontend/src/styles/office-executive.css` (navegación por teclado, `aria-live="polite"`, filtros, impacto, disputas abiertas y consulta híbrida)
- [X] T015 [US3] Integrar la pestaña **Dependencies** y la navegación a registros/fuentes autorizadas en `frontend/src/views/WikiView.vue`
- [X] T016 [US3] Escribir y ejecutar pruebas de componente y accesibilidad en `frontend/src/tests/dependency-graph.spec.ts` (`SC-005`)

**Checkpoint**: US1, US2 y US3 completas e integradas.

---

## Phase 6: Polish & Cross-Cutting Concerns (Cierre transversal)

- [X] T017 Verificar compatibilidad completa ejecutando `backend/tests/tech_graph_contract.rs`, `backend/tests/tech_graph_impact.rs`, `backend/tests/hybrid_context_contract.rs`, `backend/migrate` (`cli_contract`/`reconciliation`/`recovery`), `vue-tsc --noEmit`, `vitest run` y `vite build`
- [X] T018 Registrar resultados medidos (`SC-001`–`SC-005`, cobertura híbrida vs semántica y latencia p95) en `specs/009-tech-dependency-graph/quickstart.md` y actualizar `specs/README.md`
- [X] T019 Verificar cero contenedores Docker residuales (`label=sipibrain.test.owner`) y cero dependencias SQLite nuevas en `backend/Cargo.toml`
- [X] T020 Actualizar `AGENTS.md` como último paso de implementación con una línea por decisión transversal relevante de la feature `[009]`

---

## Dependencies & Execution Order

- **Fase 1 (`T001`) + Fase 2 (`T002`–`T004`)**: bloquean US1–US3.
- **US1 (`T005`–`T009`)**: núcleo MVP independiente (`T008` ∥ `T009` tras `T006`–`T007`).
- **US2 (`T010`–`T012`)**: depende de `T005` y reutiliza `backend/src/semantic_search.rs` (`006`).
- **US3 (`T013`–`T016`)**: `T013` puede avanzar en paralelo con US2; `T014` → `T015` → `T016`.
- **Fase 6 (`T017`–`T020`)**: cierra verificación integral, documentación y `AGENTS.md`.


---

## Phase 7: Convergence

- [X] T021 CRITICAL: Emit minimal chronological `wiki_events` entries (type, actor, reference IDs, no free text or secrets) on all technical graph lifecycle mutations in `backend/src/tech_graph.rs`, filter company-restricted graph events in `backend/src/services.rs` so unauthorized users see zero existence signals, and verify in `backend/tests/tech_graph_contract.rs` per Constitution II, FR-004 (missing)
- [X] T022 Implement controlled in-place entity metadata update (`PATCH /api/wikis/{wiki_id}/graph/entities/{entity_id}` with `submission_id` idempotency under `update_entity`, editing `name`, `description`, `epistemic_kind`, appending `source_ids` without deleting prior sources or altering `id`/`canonical_key`, enforcing company write permission) in `backend/src/tech_graph.rs` and `backend/src/api.rs`, with tests in `backend/tests/tech_graph_contract.rs` per FR-001 (missing)
- [X] T023 Enforce same-wiki endpoint scope compatibility in `backend/src/tech_graph.rs` (`web_create_edge`, `web_transition_edge`) and PostgreSQL trigger/validation so shared (`company_id = null`) ↔ company (`company_id = X`) links succeed with write permission on `X` while company-A ↔ company-B and cross-client edges are strictly rejected, with tests in `backend/tests/tech_graph_contract.rs` per FR-002, FR-006 (partial)
- [X] T024 Enforce the deterministic 70 % semantic / 30 % graph-expansion mixed quota (minimum 1 when `limit >= 3`, deduplicated per `record_id`, redistributing surplus slots in both directions and during degraded mode) in `merge_hybrid_records` (`backend/src/hybrid_context.rs`), with quota and redistribution tests in `backend/tests/hybrid_context_contract.rs` per FR-009 (partial)
- [X] T025 Add keyboard-accessible UI controls and API client methods for in-place entity metadata updates (`PATCH /entities/{id}`) and edge dispute / explicit substitution transitions (`POST /edges/{id}/transitions`) in `frontend/src/types.ts`, `frontend/src/api.ts`, and `frontend/src/components/DependencyGraphView.vue`, with component tests in `frontend/src/tests/dependency-graph.spec.ts` per FR-013, FR-005 (partial)
- [X] T026 Update `specs/009-tech-dependency-graph/contracts/tech-dependency-graph.md` and `specs/009-tech-dependency-graph/quickstart.md` and re-run full verification (`tech_graph_contract`, `tech_graph_impact`, `hybrid_context_contract`, `local_memory_stdio`, `postgres_schema`, `backend/migrate`, `vue-tsc`, `vitest`, `vite build`, zero SQLite, zero leaked Docker containers) per SC-001–SC-005, plan: Fase final (partial)
