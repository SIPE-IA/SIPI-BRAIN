# Implementation Plan: Detección de agentes desde SIPI Nexus (reemplazo de Manage Assignments)

**Branch**: `008-nexus-agent-detection` (identificador de directorio Spec Kit: `003-nexus-agent-detection`) | **Date**: 2026-12-08 | **Spec**: [spec.md](spec.md)

**Input**: Especificación aclarada en `specs/003-nexus-agent-detection/spec.md` (con las 4 aclaraciones cerradas el 2026-12-08) y constitución vigente en `.specify/memory/constitution.md`.

## Summary

Sustituir la sección «Manage assignments» de SIPI-brain por un mecanismo de configuración y detección local en modo solo lectura contra SIPI Nexus (`C:\Users\kfernandez\projects\sipe-sipi-nexus` y su registro `registry.db`), de forma que SIPI Nexus sea la fuente autorizada de catálogo de agentes (`a2a`, `cli` y `foundry`) mientras SIPI-brain administra sus espacios de memoria (`LLMWiki` por empresa, `DepthWiki privado` por agente y `DepthWiki global`) y la lista blanca empresarial.

Técnicamente, el diseño añade la migración incremental `backend/migrations/0014_nexus_agent_detection.sql` (metadatos no sensibles de Nexus en `agents` + tabla singleton `nexus_detection_config`), un lector SQLite nativo estrictamente en modo solo lectura (`backend/src/nexus_registry.rs`, sin leer jamás `secret_sha256` ni `.env`), rutas administrativas y de lectura `/api/nexus-detection` y `/api/admin/nexus-detection/*`, sincronización automática en `GET /api/memory-map?include_inactive=...`, bloqueo de escritura en agentes revocados/ausentes manteniendo sus datos históricos, y el reemplazo de `AssignmentsView` por `NexusDetectionView.vue` en español profesional junto con el filtro `Mostrar revocados/inactivos` en `MemoryMapView.vue`.

## Technical Context

**Language/Version**: Backend Rust (edition 2024, `rust-version = 1.98`); Frontend TypeScript `5.9.3` con Vue `3.5.45` (Node `^24.15.0 || >=26.0.0`).

**Primary Dependencies**:
- Backend: `axum 0.8`, `sqlx 0.8.6` (SQLite local tanto para `sipibrain.db` como para lectura estrictamente `read_only(true)` de `registry.db` de SIPI Nexus — cero dependencias nuevas), `tokio 1`, `tower-sessions 0.14.0`, `serde 1`, `time 0.3`.
- Frontend: `vue 3.5.45`, `vite 8.3.8`, `vue-tsc 3.3.14` (cero dependencias nuevas).

**Storage**: SQLite local WAL (`sipibrain.db`, migraciones `0001`–`0013` + nueva `0014_nexus_agent_detection.sql`) y lectura externa estrictamente `read_only(true)` sobre `registry.db` de SIPI Nexus.

**Testing**: Backend con `cargo test --manifest-path backend/Cargo.toml` y `--features spec001-exchange-contract` (incluyendo pruebas sobre instancias sintéticas temporales de `registry.db`); Frontend con `vitest 5.1.0`, `@vue/test-utils 2.4.11`, `jsdom 31.0.1` y `vue-tsc --noEmit`.

**Target Platform**: Aplicación web local servida en loopback (`127.0.0.1`) sobre Windows compartiendo equipo local con la instancia de SIPI Nexus.

**Project Type**: Aplicación web desacoplada (`backend/` Rust + `frontend/` Vue 3 + TypeScript).

**Performance Goals**: Detección y sincronización local de hasta 50 agentes en menos de 5 segundos (`SC-001`), en una única pasada de lectura sobre `registry.db` y una sola transacción `BEGIN IMMEDIATE` sobre `sipibrain.db`.

**Constraints**:
- Lectura estrictamente de solo lectura sobre SIPI Nexus: nunca escribir en `registry.db`, nunca abrir `.env` y nunca seleccionar ni almacenar `secret_sha256` ni credenciales (`FR-002`, `FR-003`, `SC-004`).
- Solo el administrador puede configurar la ubicación de SIPI Nexus o ejecutar el diagnóstico administrativo (`FR-007`); rutas no locales (UNC `\\...`) o sin marcadores de SIPI Nexus se rechazan sin sobrescribir la configuración previa (`FR-009`).
- Todo usuario autenticado ve las columnas vigentes detectadas (`a2a`, `cli`, `foundry` con «Conexión no disponible»), mientras los compartimentos empresariales dentro de `LLMWiki` siguen exigiendo permiso empresarial explícito (`FR-005`, `FR-008`).
- Agentes revocados o ausentes conservan intactas sus fuentes originales y registros históricos, quedan en solo lectura y se consultan mediante el filtro explícito `Mostrar revocados/inactivos` (`FR-006`).
- Textos visibles en español profesional (`FR-010`); código e identificadores internos en inglés (`AGENTS.md`); cero `v-html`.

**Scale/Scope**: N agentes de los 3 tipos (`a2a`, `cli`, `foundry`) sincronizados desde SIPI Nexus en piloto local con datos ficticios; cubre `US1`–`US3`, `FR-001`–`FR-010` y `SC-001`–`SC-006`.

## Constitution Check

*GATE: Evaluado antes de Fase 0 y re-evaluado tras completar Fase 1 (`research.md`, `data-model.md`, `contracts/nexus-agent-detection.md`, `quickstart.md`).*

| Principio / Regla constitucional | Estado Pre-Fase 0 | Estado Post-Fase 1 | Evidencia en el diseño |
| --- | --- | --- | --- |
| 1. Simplicidad y alcance aprobado | PASS | PASS | Reutiliza `sqlx` SQLite ya instalado en modo `read_only(true)` sin dependencias nuevas ni cliente HTTP de red hacia Nexus; fuera de alcance instancias en nube o mutaciones sobre Nexus. |
| 2. Memoria basada en LLM Wiki | PASS | PASS | Agentes revocados o ausentes jamás eliminan fuentes originales, registros ni historial; cambian a `revoked`/`absent` en solo lectura. |
| 3. Aislamiento e intercambio mediado | PASS | PASS | Cada agente detectado obtiene su espacio lógico aislado (`LLMWiki` + `DepthWiki privado`); la detección otorga `0` permisos empresariales y no elude la mediación entre agentes. |
| 4. Trazabilidad verificable | PASS | PASS | `nexus_detection_config` registra `updated_by`, `updated_at`, `last_detected_at` y resumen de cambios sin revelar secretos ni rutas a no administradores. |
| 5. Contexto, no autoridad | PASS | PASS | Estar registrado en Nexus nunca otorga permisos empresariales ni sobre secretos; agentes `foundry` muestran explícitamente «Conexión no disponible»; renderizado escapado sin `v-html`. |
| 6. Datos mínimos y secretos protegidos | PASS | PASS | Proyección SQL explícita de 5 columnas sin `secret_sha256`; prohibido abrir `.env` de Nexus; secretos locales siguen completamente aislados. |
| Verificación observable | PASS | PASS | `quickstart.md` define 4 escenarios verificables cubriendo los 3 tipos de Nexus, idempotencia, aislamiento empresarial, revocación en solo lectura y fallos de ruta. |

**Resultado del gate**: **APROBADO (0 violaciones)** tanto pre-diseño como post-diseño.

## Project Structure

### Documentation (this feature)

```text
specs/003-nexus-agent-detection/
├── spec.md                                # Especificación aprobada y aclarada (16/16)
├── plan.md                                # Este plan de implementación
├── research.md                            # Decisiones técnicas de Fase 0 (R-01 a R-05)
├── data-model.md                          # Migración 0014, lector solo lectura y estados
├── quickstart.md                          # Guía de validación verificable end-to-end
├── contracts/
│   └── nexus-agent-detection.md           # Contratos HTTP locales y UI en español profesional
├── checklists/
│   └── requirements.md                    # Checklist de calidad de especificación (16/16)
└── tasks.md                               # Pendiente (se genera con /speckit-tasks)
```

### Source Code (repository root)

```text
backend/
├── migrations/
│   ├── 0001_identity.sql ... 0013_layered_memory_ui.sql  # Existentes (sin modificar)
│   └── 0014_nexus_agent_detection.sql                    # Nueva: metadatos Nexus en agents + nexus_detection_config
├── src/
│   ├── lib.rs                           # Exporta módulo `nexus_registry`
│   ├── nexus_registry.rs                # Nuevo: validación de ruta local SIPI Nexus + lectura read_only de registry.db (5 columnas sin secret_sha256)
│   ├── access.rs                        # Añade `wiki_access_on(conn, user_id, wiki_id, require_write)` respetando `source_origin='sipi_nexus'` y solo lectura en revocados/ausentes
│   ├── models.rs                        # Añade `AgentConnectionType`, `NexusAgentStatus`, `NexusDetectionConfigInput`, `NexusDetectionState`, `DetectedNexusAgent`, `MemoryMapQuery` y extiende `AgentMapColumn` / `MemoryMapSnapshot`
│   ├── services.rs                      # Servicios `nexus_detection_state`, `configure_and_detect_nexus`, `detect_nexus_agents`, sincronización automática en `memory_map`, y bloqueo de escritura en revocados/ausentes
│   └── api.rs                           # Registra `GET /api/nexus-detection`, `POST /api/admin/nexus-detection/config`, `POST /api/admin/nexus-detection/detect` y query `?include_inactive=` en `GET /api/memory-map`
└── tests/
    └── nexus_agent_detection.rs         # Nuevo: pruebas end-to-end de detección (a2a/cli/foundry), idempotencia, cero fugas de secret_sha256, visibilidad sin asignaciones manuales, permisos empresariales intactos, revocación solo lectura y rutas inválidas

frontend/
├── src/
│   ├── App.vue                          # Retira `Manage assignments` y `AssignmentsView`; añade navegación `Detectar en SIPI Nexus` → `NexusDetectionView.vue`
│   ├── api.ts                           # Añade `nexusDetection()`, `configureNexusDetection()`, `detectNexusAgents()` y parámetro `includeInactive` en `memoryMap()`
│   ├── types.ts                         # Añade `AgentConnectionType`, `NexusAgentStatus`, `NexusDetectionConfigInput`, `NexusDetectionState`, `DetectedNexusAgent` y extiende `AgentMapColumn` / `MemoryMapSnapshot`
│   ├── views/
│   │   ├── NexusDetectionView.vue       # Nuevo: configuración de ruta SIPI Nexus (solo admin), ejecución de detección, diagnóstico y tabla de agentes detectados en español profesional
│   │   └── MemoryMapView.vue            # Actualizado: tipo de conexión, distintivos de estado (`Conexión no disponible`, `Revocado — solo lectura`), filtro `Mostrar revocados/inactivos` y aviso de sincronización
│   ├── components/
│   │   ├── LayerInspectorPanel.vue      # Actualizado: aviso de solo lectura y bloqueo de formularios de escritura cuando `read_only === true`
│   │   └── LayerContributeForm.vue      # Actualizado: excluye agentes `read_only` del selector de aportes nuevos
│   └── tests/
│       ├── nexus_detection.spec.ts      # Nuevo: ausencia de `Manage assignments`, configuración/detección admin vs solo lectura programador, 3 tipos y errores claros
│       ├── memory_map.spec.ts           # Actualizado: tipos a2a/cli/foundry, filtro `Mostrar revocados/inactivos` y aviso de sincronización
│       └── auth.spec.ts                 # Actualizado: reemplaza prueba de `Manage assignments` por verificación de ausencia de `Manage assignments` y presencia de `Detectar en SIPI Nexus`
```

**Structure Decision**: Se preserva exactamente la arquitectura `backend/` (Rust) + `frontend/` (Vue 3 + TypeScript) añadiendo un módulo focalizado de lectura (`backend/src/nexus_registry.rs`), una migración aditiva (`0014_nexus_agent_detection.sql`) y la vista `frontend/src/views/NexusDetectionView.vue` en reemplazo directo de `AssignmentsView` en la navegación principal.

## Complexity Tracking

No se registraron violaciones en el *Constitution Check* ni excepciones de complejidad que justificar.
