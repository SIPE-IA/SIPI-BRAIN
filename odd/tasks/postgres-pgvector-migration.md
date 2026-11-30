# Feature 006 — Migración a PostgreSQL y pgvector

**Rama:** `codex/006-migrate-postgres-pgvector` · **Entrega:** `ask-on-risk` · **Runner:** Python, Cargo y Vitest en entornos sintéticos aislados.
**Fuente de tareas y criterios:** [Spec Kit 006](../../specs/006-migrate-postgres-pgvector/tasks.md). Baseline: `0bd7dd2`.

## Specs

- S1. «implementa la migración de SQLite a PostgreSQL con pgvector siguiendo las 36 tareas actualizadas.»
- S2. «Usa entornos aislados y datos sintéticos; no ejecutes el corte real.»

## Tasks

- O1 — T001–T003 · S1–S2 · Preparación y fixtures; T001 y T002 en paralelo por superficies independientes · T001–T003 verificadas.
- O2 — T004–T006 · S1–S2 · Pruebas y esquema base · T004–T006 verificadas.
- O3 — T007–T014 · S1–S2 · Importación, conciliación y ensayo de recuperación · Pending.
- O4 — T015–T021 · S1–S2 · Runtime y paridad · Pending.
- O5 — T022–T033 · S1–S2 · Búsqueda semántica y activación ligada al candidato · Pending.
- O6 — T034–T036 · S1–S2 · Validación integrada y cierre documental · Pending.

## Log

- L1 (2026-11-30): $speckit-implement para la feature 006: implementa la migración de SQLite a PostgreSQL con pgvector siguiendo las 36 tareas actualizadas. Usa entornos aislados y datos sintéticos; no ejecutes el corte real.
- L2: Lista de requisitos 16/16. Docker Desktop Linux no respondió en la comprobación inicial; antes de usar cualquier base se comprobará que el entorno sea desechable y local.
- L3: Docker Desktop Linux arrancó; Compose pasó con variables sintéticas y el verificador independiente confirmó aislamiento estático. El digest de PostgreSQL 18.7/pgvector 0.8.7 no está local: inspect salió 1. No se descargó la imagen ni se inició un contenedor. T001 no se marca; T003 depende de su validación real.
- L4: T002 con RED → GREEN, 5/5 pruebas Python y 10/10 pruebas Rust de contratos del baseline aislado y offline. Once archivos DDL idénticos a los blobs del baseline; los once checksums SQLx de un baseline Windows nativo coinciden con el fixture CRLF. El importador debe aceptar únicamente los hashes históricos LF/CRLF conocidos. No hay base generada en el repositorio.
- L5: No se realizó un corte real ni se corrieron pruebas contra datos reales. La evaluación nativa del entorno de prueba quedó sin concluir por inventario de rutas sin seguimiento; no hay aprobación nativa ni evidencia efectiva de roles/extensión. Sin commits.

- L6: T001: imagen autorizada por digest, PostgreSQL 18.7 y vector 0.8.7. Se corrigió CREATE para migrador tras fallo real; migrador CREATE con ROLLBACK pasó, runtime rechazado. Verificación independiente confirmó roles y loopback. Proyectos sintéticos sipi006-0aeb4aeeac y sipi006-7fa4c736b5 permanecen ejecutándose. Sin corte real.

- L7: T003, tres pruebas enfocadas en PostgreSQL sintético pasaron con SQLx offline: separación entre contenedores, pgvector y denegación de DDL al runtime, limpieza ante panic y fallo tras la creación. El verificador independiente confirmó las correcciones en código. Sin corte ni commit.

- L8: T004: cargo test --offline --manifest-path backend/Cargo.toml --test postgres_schema -- --test-threads=1: permisos y pgvector pasaron; esquema RED por ausencia de backend/migrations/postgres. T005/T006 deben suministrar las migraciones y alcanzar GREEN. Solo contenedores y datos sintéticos; sin corte.

- L9: T005: nueva migración SQLx PostgreSQL, sin modificar SQL SQLite. Prueba base RED sin migración y GREEN en entorno desechable. T004 ampliada: 2/3; invariantes completos siguen RED por columna insight_technical_author de T006. Verificación independiente sin bloqueos; evaluación nativa no concluyó por inventario sin seguimiento. Sin corte ni commit.

- L10: T006: restricciones PostgreSQL de procedencia, historial, conflictos, Insight e intercambios. T004 completa 3/3 en PostgreSQL desechable, verificación independiente sin bloqueos, Git confirma SQLite sin cambios. El importador debe sincronizar secuencias tras insertar identificadores históricos explícitos. Evaluación nativa pendiente por inventario sin seguimiento. Sin corte ni commit.
