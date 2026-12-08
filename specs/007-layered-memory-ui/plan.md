# Implementation Plan: Mapa visual por cuadros de capas de memoria y reglas de destino

**Branch**: `007-layered-memory-ui` (identificador de directorio Spec Kit: `002-layered-memory-ui`) | **Date**: 2026-12-08 | **Spec**: [spec.md](spec.md)

**Input**: Especificación de funcionalidad en `specs/002-layered-memory-ui/spec.md` (con las aclaraciones cerradas el 2026-12-07) y constitución vigente en `.specify/memory/constitution.md`.

## Summary

Dotar a SIPI-brain de una vista principal basada exclusivamente en cuadros claramente delimitados por agente y por capa (`Agente` con identidad y puerto → `LLMWiki` con despliegue de empresas → `DepthWiki privado` por agente → `DepthWiki global` transversal), con mapa superior fijo más un único cuadro desplegable de inspección debajo, etiquetas en español profesional y una opción de gobierno y destino por capa (reglas guía editables por el administrador + selector de capa destino al aportar nuevo conocimiento con validaciones estructurales fijas).

Técnicamente, el diseño extiende sin dependencias externas el backend Rust/Axum + SQLite existente (migración `0013_layered_memory_ui.sql` para `agents.port`, `records.company_id` y `layer_governance_rules`, endpoint agregado `GET /api/memory-map`, rutas autorizadas por compartimento empresarial, `DepthWiki privado` y reglas de capa, además de endurecer la lectura de `records` por empresa) y añade componentes Vue 3 + TypeScript dedicados al mapa visual, inspector único y gobierno/aportación por capa manteniendo intactas las vistas existentes del piloto.

## Technical Context

**Language/Version**: Backend Rust (edition 2024, `rust-version = 1.98`); Frontend TypeScript `5.9.3` con Vue `3.5.45` (Node `^24.15.0 || >=26.0.0`)

**Primary Dependencies**:
- Backend: `axum 0.8`, `sqlx 0.8.6` (SQLite + migraciones embebidas), `tokio 1`, `tower-sessions 0.14.0` + `tower-sessions-sqlx-store 0.15.0`, `tower-http 0.6`, `argon2 0.6.0`, `serde 1`, `sha2 0.10`, `windows-sys 0.61.2` (bóveda local aislada).
- Frontend: `vue 3.5.45`, `vite 8.3.8`, `vue-tsc 3.3.14` (sin librerías externas de grafos ni kits visuales pesados).

**Storage**: SQLite local en modo WAL con tablas `STRICT` y llaves foráneas activas (`backend/migrations/0001_identity.sql`–`0012_global_depthwiki.sql`, extendido con `0013_layered_memory_ui.sql`).

**Testing**: Backend con `cargo test` (incluyendo pruebas de integración Axum/SQLite y regresión bajo `--features spec001-exchange-contract`); Frontend con `vitest 5.1.0`, `@vue/test-utils 2.4.11`, `jsdom 31.0.1` y comprobación estática `vue-tsc --noEmit`.

**Target Platform**: Aplicación web local servida en loopback (`127.0.0.1`) sobre Windows para el piloto sintético de SIPECOM.

**Project Type**: Aplicación web desacoplada (`backend/` API HTTP + servidor de estáticos en Rust, `frontend/` SPA Vue 3 + TypeScript).

**Performance Goals**: Respuesta interactiva fluida en despliegue de cuadros y cambio de contexto local (objetivo observable de comprensión visual `< 15 s` en `SC-001` y carga en una sola consulta agregada `GET /api/memory-map` sin cascadas N+1).

**Constraints**:
- Exclusivamente datos y secretos ficticios durante el piloto; secretos locales totalmente aislados de todos los cuadros y endpoints del mapa (`FR-008`).
- Visibilidad estrictamente autorizada en servidor para todos los roles sin fuga de existencia ni metadatos (`FR-004`).
- Frontera con SIPI Nexus solo declarativa/visual y aprobación manual del piloto; sin integración real ni omisión del mediador (`FR-007`).
- Etiquetas visibles del mapa y vistas asociadas en español profesional (`FR-011`); código e identificadores internos en inglés (`AGENTS.md`).
- Renderizado de contenido de memoria siempre escapado (prohibido `v-html`).

**Scale/Scope**: N agentes y N compartimentos de empresa por agente de forma dinámica en el piloto local, cubriendo `US1`–`US4`, `FR-001`–`FR-011` y `SC-001`–`SC-006`, sin regresiones en las vistas vigentes del piloto (`FR-009`).

## Constitution Check

*GATE: Evaluado antes de Fase 0 y re-evaluado tras completar Fase 1 (`research.md`, `data-model.md`, `contracts/layered-memory-ui.md`, `quickstart.md`).*

| Principio / Regla constitucional | Estado Pre-Fase 0 | Estado Post-Fase 1 | Evidencia en el diseño |
| --- | --- | --- | --- |
| 1. Simplicidad y alcance aprobado | PASS | PASS | Sin dependencias nuevas ni motores complejos; excluye explícitamente reclasificación de registros existentes e integración viva con Nexus. |
| 2. Memoria basada en LLM Wiki | PASS | PASS | Preserva fuentes originales inmutables, revisiones, historial y mantenimiento; `records.company_id` se añade de forma compatible sin alterar fuentes. |
| 3. Aislamiento e intercambio mediado | PASS | PASS | `GET /api/memory-map` filtra en servidor por `wiki_assignments` y `company_permissions`; se endurecen las rutas existentes de `records`; `DepthWiki privado` queda aislado por agente; `DepthWiki global` mantiene aprobación reservada a `global_publication_approvers`; Nexus no se elude ni se presupone. |
| 4. Trazabilidad verificable | PASS | PASS | Conserva autoría (`author_id`), procedencia (`origin_kind`, `origin_ref`), responsables (`updated_by`, `approved_by`) y marcas temporales sin exponer contenido ajeno. |
| 5. Contexto, no autoridad | PASS | PASS | Distingue `verified_fact`/`decision`/`assumption`, conserva conflictos pendientes sin resolución automática, impone validaciones estructurales fijas sobre las reglas editables y escapa todo contenido en Vue. |
| 6. Datos mínimos y secretos protegidos | PASS | PASS | Ninguna ruta ni DTO del mapa consulta `secret_reservations` ni la bóveda local; solo se usan datos ficticios. |
| Verificación observable | PASS | PASS | `quickstart.md` define 5 escenarios verificables end-to-end que cubren persistencia, aislamiento, aprobación global, reglas de capa, secretos y cero regresiones. |

**Resultado del gate**: **APROBADO (0 violaciones)** tanto pre-diseño como post-diseño.

## Project Structure

### Documentation (this feature)

```text
specs/002-layered-memory-ui/
├── spec.md                              # Especificación aprobada y aclarada
├── plan.md                              # Este plan de implementación
├── research.md                          # Decisiones técnicas de Fase 0 (R-01 a R-06)
├── data-model.md                        # Migración 0013, proyecciones y reglas de validación
├── quickstart.md                        # Guía de validación verificable end-to-end
├── contracts/
│   └── layered-memory-ui.md             # Contratos HTTP locales y contrato visual por cuadros
├── checklists/
│   └── requirements.md                  # Checklist de calidad de especificación (16/16)
└── tasks.md                             # Pendiente (se genera con /speckit-tasks)
```

### Source Code (repository root)

```text
backend/
├── migrations/
│   ├── 0001_identity.sql ... 0012_global_depthwiki.sql   # Existentes (sin modificar)
│   └── 0013_layered_memory_ui.sql                        # Nueva: agents.port, records.company_id, layer_governance_rules
├── src/
│   ├── access.rs                        # Reutiliza assignment_on, admin_on, require_company_permission, require_global_publication_approver
│   ├── api.rs                           # Registra /memory-map, /companies/{company_id}/records, /private-experiences, /layer-rules, /admin/layer-rules/{layer_key}
│   ├── db.rs                            # Consultas de compartimentos y filtrado empresarial de records
│   ├── models.rs                        # Nuevos DTOs (MemoryMapSnapshot, LayerGovernanceRule, PrivateExperienceInput) y extracción de PrivateExperience fuera del flag de intercambio
│   └── services.rs                      # Servicios de mapa autorizado, registros por empresa, DepthWiki privado UI y gobierno de reglas por capa
└── tests/
    ├── memory_map.rs                    # Nuevo: autorización de mapa, N agentes/empresas, cero fugas de metadatos y secretos
    ├── company_records_ui.rs            # Nuevo: despliegue y guardado en LLMWiki por empresa, conflictos pendientes y endurecimiento de /records
    ├── private_depthwiki_ui.rs          # Nuevo: lectura/escritura UI en DepthWiki privado por agente asignado y aislamiento
    └── layer_rules.rs                   # Nuevo: lectura por usuarios, edición exclusiva de admin y validaciones fijas por destino

frontend/
├── src/
│   ├── App.vue                          # Integra MemoryMapView como vista principal autenticada preservando búsqueda, asignaciones, secretos y WikiView
│   ├── api.ts                           # Clientes HTTP tipados para memory-map, company records, private-experiences y layer-rules
│   ├── types.ts                         # Tipos TypeScript para MemoryMapSnapshot, ActiveSelection, LayerGovernanceRule y PrivateExperience
│   ├── components/
│   │   ├── RecordEditor.vue             # Existente (reutilizado en creación/edición de registros)
│   │   ├── LayerInspectorPanel.vue      # Nuevo: único cuadro desplegable debajo del mapa (empresas/registros, DepthWiki privado, DepthWiki global)
│   │   ├── LayerGovernancePanel.vue     # Nuevo: consulta y edición (solo admin) de reglas guía por capa
│   │   └── LayerContributeForm.vue      # Nuevo: selector de capa destino al aportar nuevo conocimiento con guía visible y validaciones fijas
│   ├── views/
│   │   ├── MemoryMapView.vue            # Nuevo: mapa visual «solo cuadros» por columnas de agentes + DepthWiki global transversal + leyenda Nexus
│   │   ├── WikiView.vue                 # Existente (conservado sin regresiones para flujos clásicos de wiki/conflictos/mantenimiento)
│   │   ├── GlobalPatternsView.vue       # Existente (lógica reutilizada o encapsulada en el cuadro DepthWiki global)
│   │   ├── SearchView.vue               # Existente
│   │   ├── RecordView.vue               # Existente (abierto desde registros de empresa)
│   │   ├── AssignmentsView.vue          # Existente
│   │   └── SecretCreateView.vue         # Existente (aislado del mapa)
│   └── tests/
│       ├── memory_map.spec.ts           # Nuevo: mapa por cuadros, N agentes, español profesional, cambio atómico de contexto y estados vacíos
│       ├── layer_inspector.spec.ts      # Nuevo: despliegue de empresas, DepthWiki privado, DepthWiki global (aprobador vs no aprobador) y conflictos
│       └── layer_governance.spec.ts     # Nuevo: edición admin vs rechazo programador y selector de destino por capa
```

**Structure Decision**: Se mantiene la estructura web existente de dos carpetas en la raíz (`backend/` en Rust y `frontend/` en Vue 3 + TypeScript) conforme a `AGENTS.md`, añadiendo una única migración incremental (`0013_layered_memory_ui.sql`), nuevos módulos focalizados de vista/componentes en `frontend/src/` y suites de prueba dedicadas en `backend/tests/` y `frontend/src/tests/` sin crear proyectos adicionales ni reestructurar capas existentes.

## Complexity Tracking

No se registraron violaciones en el *Constitution Check* ni excepciones de complejidad que justificar.
