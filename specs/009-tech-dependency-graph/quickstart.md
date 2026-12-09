# Guía de validación — Spec 009: Grafo de dependencias técnicas y recuperación híbrida

**Estado:** Implementado y verificado localmente en la rama `009-tech-dependency-graph` (`20/20` tareas completadas, 2026-12-09). Todas las pruebas corrieron exclusivamente con datos sintéticos sobre PostgreSQL 18 + `pgvector` 0.8.7 descartable en `127.0.0.1`, manteniendo la búsqueda semántica desactivada por defecto fuera del entorno aislado de evaluación.

## Prerrequisitos verificados

- PostgreSQL 18 + `pgvector` 0.8.7 descartable en Docker (`IsolatedTestDb`) con migración `0007_tech_dependency_graph.sql` y `sipibrain-migrate` (`TARGET_SCHEMA_VERSION = 7`).
- Toolchain Rust (`backend/Cargo.toml`), `backend/migrate/Cargo.toml`, Python 3 (`scripts/local_memory_mtls.py`) y Node/Vitest (`frontend/package.json`).
- Corpus sintético reproducible en `backend/tests/fixtures/graph-009/corpus.json`: 20 entidades técnicas cubriendo los 5 tipos (`client`, `service`, `sap_integration`, `repository`, `team`), 20 aristas dirigidas con cadenas de 3 saltos y ciclo explícito (`ent-svc-billing → ent-svc-ledger → ent-svc-audit → ent-svc-billing`), 10 registros vinculados, distractores en otra wiki/proyecto, trampa solo en `original_sources.body` y 10 consultas transversales etiquetadas.

## Resultados medidos (`SC-001`–`SC-005`, 2026-12-09)

| Criterio | Suite ejecutada | Resultado medido |
|---|---|---|
| **SC-001** | `cargo test --manifest-path backend/Cargo.toml --test tech_graph_contract -- --nocapture --test-threads=1` | **PASS (2/2)**. CRUD completo de los 5 tipos, idempotencia por `submission_id` (`201` idéntico / `409 idempotency_conflict` ante mutación), disputas explícitas con ambas listas de fuentes, sustitución explícita (`superseded`), retiro, aislamiento por wiki/compartimento con revocación inmediata (`404` uniforme en web, `403` en canal privado) y `404` en HTTP público para `/api/agent-memory/v1/graph/*` y `/hybrid-context`. |
| **SC-002** | `cargo test --manifest-path backend/Cargo.toml --test tech_graph_impact -- --nocapture --test-threads=1` | **PASS (1/1)**. Recorrido `WITH RECURSIVE ... CYCLE` en `REPEATABLE READ READ ONLY` para `downstream`, `upstream` y `both` (`1..=3` saltos): 100 % de vecinos activos esperados, 0 duplicados, terminación determinista sobre el ciclo explícito, rechazo `400` fuera de rango y exclusión inmediata de aristas `superseded`, entidades `retired` y compartimentos sin permiso. |
| **SC-003** | `cargo test --manifest-path backend/Cargo.toml --test hybrid_context_contract -- --nocapture --test-threads=1` | **PASS (2/2)**. Cobertura transversal híbrida: **9/10 (90.0 %)** en canal web (`p95 = 173 ms`, `max = 173 ms`) y **9/10 (90.0 %)** en canal privado de agente (`p95 = 153 ms`, `max = 153 ms`), frente a **0 entidades de dependencia** en `semantic-search` solo significado; `0` fugas entre wikis/proyectos, `0` coincidencias desde `original_sources.body`, `0` puntuaciones crudas y disputas abiertas excluidas de hechos activos de agente y devueltas aparte en `disputes`. |
| **SC-004** | `hybrid_context_contract` + `local_memory_stdio` + `postgres_schema` + `backend/migrate` | **PASS**. Latencia `p95 < 250 ms` en ambos canales; con semántica desactivada o `FailingEmbedder`, la consulta híbrida solo por texto devuelve `503 service_unavailable`, la híbrida con anclas devuelve `200 OK` con `semantic_status: "unavailable"` + expansión estructural, y `/graph/entities`, `/impact` y `/records` permanecen `200 OK`. `local_memory_stdio` **3/3 PASS**, `postgres_schema` **4/4 PASS**, `backend/migrate` **6/6 PASS**, `py_compile scripts/local_memory_mtls.py` **PASS**. |
| **SC-005** | `vue-tsc --noEmit` + `vitest run --pool=threads --maxWorkers=2` + `vite build` | **PASS**. `vue-tsc` sin errores, **17/17 archivos (42/42 pruebas PASS)** incluyendo `frontend/src/tests/dependency-graph.spec.ts` (pestaña **Dependencies**, filtros, análisis de impacto, disputas abiertas con fuentes originales y contradictorias, apertura de registro y fuente original autorizados, y degradación `503` con `role="alert"`), `vite build` limpio en `3.00 s`. |

## Higiene y comprobaciones adicionales (`T019`)

- `cargo tree --manifest-path backend/Cargo.toml --all-features | Select-String -Pattern 'sqlite'`: **0 coincidencias** (sin dependencias SQLite en el runtime principal).
- `docker --host npipe:////./pipe/dockerDesktopLinuxEngine ps -a --filter label=sipibrain.test.owner`: **0 contenedores residuales**.

Ver [data-model.md](data-model.md), [contracts/tech-dependency-graph.md](contracts/tech-dependency-graph.md) y [tasks.md](tasks.md) para el detalle normativo y el estado `20/20`.
