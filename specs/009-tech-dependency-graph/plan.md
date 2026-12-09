# Implementation Plan: Grafo de dependencias técnicas y recuperación híbrida de contexto

**Branch**: `009-tech-dependency-graph` | **Date**: 2026-12-09 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/009-tech-dependency-graph/spec.md`

## Summary

Incorporar en SIPI-brain un **grafo gobernado de dependencias técnicas** (clientes, servicios, módulos/integraciones SAP, repositorios y equipos) y una **operación de recuperación híbrida de contexto** (búsqueda por significado de `006` + expansión acotada de 1–3 saltos en el grafo) sobre el motor operativo vigente **PostgreSQL 18 + `pgvector` 0.8.7**, reutilizando íntegramente el aislamiento por wiki/empresa/proyecto, las lecturas `REPEATABLE READ READ ONLY`, el bloqueo transaccional `db::write`, la separación de canales (`web` vs `mTLS → stdio`) y el estilo accesible `office-executive.css` de la interfaz Vue 3.

## Technical Context

**Language/Version**: Rust (edition 2024, `rust-version = 1.98`, backend) y TypeScript / Vue 3 (`frontend/package.json`)

**Primary Dependencies**: Axum `0.8`, SQLx `0.8.6` (`postgres`), `tower-sessions-sqlx-store`, `pgvector` `0.8.7`, worker local fijado por SHA-256 (`scripts/semantic-inference/server.py`), Vue 3 + Vite + Vitest

**Storage**: PostgreSQL 18 + `pgvector` 0.8.7 vía `SIPIBRAIN_DATABASE_URL` (migración aditiva `backend/migrations/postgres/0007_tech_dependency_graph.sql`; cero SQLite en el runtime principal y cero motores de grafo externos)

**Testing**: `cargo test` contra PostgreSQL 18 descartable en Docker (`IsolatedTestDb`), `backend/migrate` (`cli_contract`/`reconciliation`/`recovery`), `vue-tsc --noEmit`, Vitest (`frontend/src/tests/`), `vite build`

**Target Platform**: Servidor local loopback (`127.0.0.1`) en Windows/Linux con pasarela privada `mTLS → stdio` para agentes

**Project Type**: Aplicación web + API Rust + pasarela privada de memoria de agentes (`backend/` + `frontend/` + `scripts/`)

**Performance Goals**: Latencia p95 < 250 ms en análisis de impacto (hasta 3 saltos) y recuperación híbrida sobre grafos sintéticos de ensayo (`SC-004`)

**Constraints**: Sin motor de grafos externo; sin red/descargas en inferencia; cero fugas entre wikis/empresas/proyectos; lecturas multi-sentencia bajo `REPEATABLE READ READ ONLY`; idempotencia obligatoria en toda mutación; degradación explícita ante semántica deshabilitada o `503`; cero secretos en metadatos o registros

**Scale/Scope**: 1 migración aditiva (`0007`), 1 módulo de dominio/servicio de grafo (`backend/src/tech_graph.rs`), 1 módulo de contexto híbrido (`backend/src/hybrid_context.rs`), rutas web (`api.rs`) y privadas (`insight_memory.rs` + `local_memory_stdio.rs` + `scripts/local_memory_mtls.py`), 1 vista accesible (`DependencyGraphView.vue` integrada en `WikiView.vue`) y 4 suites de prueba dedicadas

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principio constitucional (v1.1.0) | Evaluación pre-diseño | Re-evaluación post-diseño (Fase 1) |
|---|---|---|
| 1. Simplicidad y alcance aprobado | **PASS** — Reutiliza PostgreSQL 18 + `pgvector` existentes; no agrega base de grafos externa ni descubrimiento automático de sistemas reales. | **PASS** — Tablas normalizadas + `WITH RECURSIVE ... CYCLE` en PostgreSQL y 1 componente Vue reutilizando `office-executive.css`. |
| 2. Memoria basada en LLM Wiki | **PASS** — Entidades, aristas y vínculos citan `original_sources` inmutables; historial de sustituciones y disputas preservado. | **PASS** — `tech_entity_sources`, `tech_dependency_edge_sources`, `superseded_by_edge_id` y `tech_dependency_disputes` nunca modifican fuentes originales ni indexan `original_sources.body`. |
| 3. Aislamiento e intercambio mediado | **PASS** — Cada arista y expansión permanece dentro de la misma wiki y ámbito autorizado; el cruce entre wikis sigue sujeto a mediación (`001`). | **PASS** — FKs compuestas `(wiki_id, entity_id)`, filtros `company_permissions` / `insight_grants` en cada salto y rutas de agente montadas solo en `mTLS → stdio`. |
| 4. Trazabilidad verificable | **PASS** — Toda entidad, relación y disputa guarda autoría, fechas, fuentes y estado de vigencia. | **PASS** — Respuestas web y de agente incluyen `source_ids` verificados y `hop_distance` sin filtrar contenido ajeno ni secretos. |
| 5. Contexto, no autoridad | **PASS** — Distingue `verified_fact`, `decision` y `assumption`, separa disputas y trata metadatos como datos no ejecutables. | **PASS** — Canal de agente excluye `assumption`, aristas disputadas y entidades `retired`; UI escapa todo texto plano. |
| 6. Datos mínimos y secretos protegidos | **PASS** — Campos descriptivos acotados sin credenciales; respuestas con `Cache-Control: no-store` sin puntuaciones ni conteos globales. | **PASS** — DTOs con `deny_unknown_fields`, límites estrictos (`max_hops <= 3`, `limit <= 20`), `tech_graph_submissions` para idempotencia sin secretos. |

**Resultado de compuertas:** 6/6 PASS sin violaciones ni excepciones de complejidad.

## Project Structure

### Documentation (this feature)

```text
specs/009-tech-dependency-graph/
├── spec.md                              # Especificación aprobada
├── plan.md                              # Este plan de implementación
├── research.md                          # Decisiones técnicas (Fase 0)
├── data-model.md                        # Esquema PostgreSQL y transiciones (Fase 1)
├── hybrid-context-quota.txt             # Regla de cuota mixta 70 % / 30 % y redistribución (FR-009)
├── quickstart.md                        # Guía de validación SC-001..SC-005 (Fase 1)
├── checklists/
│   └── requirements.md                  # Checklist de calidad de especificación
├── contracts/
│   └── tech-dependency-graph.md         # Contratos Web y canal privado mTLS -> stdio (Fase 1)
└── tasks.md                             # Salida de $speckit-tasks (Fase 2)
```

### Source Code (repository root)

```text
backend/
├── migrations/postgres/
│   └── 0007_tech_dependency_graph.sql   # Tablas de grafo, fuentes, disputas, vínculos e idempotencia
├── migrate/src/
│   ├── cutover_state.rs                 # Actualizar TARGET_SCHEMA_VERSION = 7
│   └── preflight.rs                     # Registrar tablas aditivas 0007 en allowlist
├── src/
│   ├── tech_graph.rs                    # Servicios CRUD/PATCH, sustituciones, disputas, vínculos, wiki_events e impacto CTE
│   ├── hybrid_context.rs                # Fusión significado (006) + expansión de grafo (cuota 70/30) + degradación segura
│   ├── services.rs                      # Filtrado por compartimento de eventos del grafo en GET /events
│   ├── api.rs                           # Rutas web /api/wikis/{wiki_id}/graph/* y /hybrid-context
│   ├── insight_memory.rs                # Rutas privadas /graph/* y /hybrid-context (solo mTLS -> stdio)
│   ├── local_memory_stdio.rs            # Despacho privado de nuevas rutas de agente
│   ├── lib.rs                           # Exportar tech_graph y hybrid_context
│   └── models.rs                        # Tipos compartidos si aplica
└── tests/
    ├── fixtures/graph-009/              # Corpus sintético ≥20 entidades, ciclos, SAP y ≥10 consultas
    ├── tech_graph_contract.rs           # SC-001: CRUD, idempotencia, aislamiento, disputas y canal privado
    ├── tech_graph_impact.rs             # SC-002: CTE recursivo 1..3 saltos, ciclos, hubs y revocación
    └── hybrid_context_contract.rs       # SC-003 y SC-004: mejora híbrida vs semántica, p95 y degradación 503

scripts/
└── local_memory_mtls.py                 # Allowlist de rutas privadas /api/agent-memory/v1/graph/* y /hybrid-context

frontend/
└── src/
    ├── types.ts                         # Tipos de entidades, aristas, impacto y contexto híbrido
    ├── api.ts                           # Cliente HTTP con CSRF/cookies para rutas /graph/* y /hybrid-context
    ├── components/
    │   └── DependencyGraphView.vue      # Panel accesible de entidades, impacto, disputas e híbrido
    ├── views/
    │   └── WikiView.vue                 # Nueva pestaña "Dependencies" integrada al workspace de la wiki
    └── tests/
        └── dependency-graph.spec.ts     # SC-005: teclado, aria-live, impacto, disputas y degradación 503
```

**Structure Decision**: Se adopta exactamente la arquitectura existente `backend/` (Rust/Axum/SQLx) + `frontend/` (Vue 3/TypeScript) + `scripts/` (pasarela mTLS), añadiendo dos módulos cohesivos (`tech_graph.rs` y `hybrid_context.rs`) y una migración aditiva (`0007`) para mantener bajo acoplamiento con `services.rs` y `semantic_search.rs`.

## Complexity Tracking

No aplica: todos los controles constitucionales pasan sin excepciones.

## Fase final: cierre de implementación

- [X] Actualizar `AGENTS.md` con las decisiones de diseño y convenciones nuevas de esta feature, una línea por decisión, con referencia a la spec (`[009] ...`). No incluyas entradas por incluir, asegúrate siempre de que es información transversal y relevante para el proyecto que puedan aprovechar futuras features.
