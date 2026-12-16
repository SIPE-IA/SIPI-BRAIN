# Implementation Plan: Brain bloqueado hasta conectar Nexus

**Branch**: `017-nexus-required-gate` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/017-nexus-required-gate/spec.md`

## Summary

Brain guarda una URL de Nexus, la comprueba periódicamente contra su comprobación de salud (`/health/ready`) y
mantiene un estado único (`not_configured` / `unreachable` / `connected`). Un filtro central rechaza con `503`
toda ruta de memoria mientras el estado no sea `connected` (con tolerancia de 10 s). La pestaña de Nexus gana un
campo de URL y la aplicación muestra una pantalla de bloqueo. Sin motores nuevos: PostgreSQL + un bucle de
comprobación en el propio proceso.

## Technical Context

**Language/Version**: Rust 1.98 (edición 2024) en `backend/`; Vue 3 + TypeScript en `frontend/`

**Primary Dependencies**: axum 0.8, sqlx (PostgreSQL), tokio. Añade un cliente HTTP(S) mínimo (ver research R2)

**Storage**: PostgreSQL 18; tabla nueva `nexus_connection` (una fila) por migración `postgres/0013`

**Testing**: `cargo test` (pruebas de integración en `backend/tests/` con Nexus de prueba local); `vitest`/`npm test` en frontend

**Target Platform**: servidor Docker de la spec 015 y ejecución local en Windows

**Project Type**: web-service (backend + frontend)

**Performance Goals**: comprobación de estado en memoria, sin consulta a Nexus por petición; cambio de estado en < 1 min

**Constraints**: caída tolerada hasta 10 s; bloqueo total tras eso; sesión/login, estado y configuración de URL siempre disponibles

**Scale/Scope**: una URL por instalación; ~50 rutas de API a clasificar como «bloqueables» o «siempre abiertas»

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principio | Evaluación |
|---|---|
| 1. Simplicidad y alcance | Pasa. Una tabla, un bucle y un filtro; no se toca la autenticación de Nexus (fuera de alcance). |
| 2. Memoria LLM Wiki | Pasa. No altera fuentes ni síntesis; solo impide el acceso. |
| 3. Aislamiento e intercambio mediado | Pasa y refuerza: sin Nexus (mediador de acceso) no se sirve memoria. |
| 4. Trazabilidad | Pasa. FR-011: cambios de URL y de estado se registran sin secretos. |
| 5. Contexto, no autoridad | Pasa. |
| 6. Datos mínimos y secretos | Pasa. La URL no contiene credenciales: se rechazan URL con usuario/contraseña. |
| Verificación | Pasa. Escenarios observables en `quickstart.md`. |

Post-diseño: sin cambios; no hay violaciones que justificar.

## Project Structure

### Documentation (this feature)

```text
specs/017-nexus-required-gate/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── nexus-connection-api.md
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
backend/
├── migrations/postgres/0013_nexus_connection.sql      # tabla nueva
├── src/
│   ├── nexus_connection.rs                   # URL, comprobación, estado, bucle
│   ├── api.rs                                # filtro de bloqueo + rutas /nexus-connection
│   ├── models.rs                             # ErrorCode::NexusRequired
│   ├── db.rs                                 # verificación del esquema
│   └── main.rs                               # arranque del bucle
└── tests/nexus_required_gate.rs

frontend/src/
├── api.ts, types.ts                          # cliente y tipos
├── App.vue                                   # pantalla de bloqueo
└── views/NexusDetectionView.vue              # campo de URL y estado

deploy/docker/compose.yaml                    # sin URL precargada
```

**Structure Decision**: aplicación web existente (backend Rust + frontend Vue); un módulo nuevo en backend y cambios puntuales en la pestaña y en `App.vue`.

## Complexity Tracking

Sin violaciones. Riesgo declarado: nueva dependencia de cliente HTTPS (R2).
