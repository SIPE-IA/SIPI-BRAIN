# Implementation Plan: SIPI Brain como memoria compartida de la empresa

**Branch**: `010-company-server-shared-memory` | **Date**: 2026-12-09 | **Spec**: [spec.md](spec.md)

## Summary

Llevar SIPI Brain de uso local a un servidor interno compartido: HTTPS mediante un proxy delante de Brain (que sigue escuchando solo en local), instalación como servicio, y recepción de aportes de los programadores a través de SIPI Nexus, sin pérdidas entre escritores simultáneos. Después, reutilización aprobada de procesos entre empresas y agrupación de contextos. Decisiones en [research.md](research.md).

## Technical Context

**Language/Version**: Rust 1.98; Vue 3 + TypeScript; PowerShell (instalador). Nexus: Python.

**Primary Dependencies**: las actuales (axum, sqlx, tower-sessions). Nuevas solo en despliegue: Caddy y WinSW.

**Storage**: PostgreSQL 18 + `pgvector` 0.8.7.

**Testing**: `cargo test`, pruebas del frontend (`make test`), guía de validación manual.

**Target Platform**: servidor Windows en red interna.

**Project Type**: servicio web con frontend.

**Performance Goals**: 20 usuarios concurrentes, p95 < 3 s.

**Constraints**: Brain no expuesto directamente; sin servicios externos para el conocimiento; sin secretos en el repositorio.

**Scale/Scope**: decenas de programadores, miles de registros.

## Constitution Check

| Principio | Cumplimiento |
|---|---|
| 1. Simplicidad y alcance | Se reutiliza el esquema y la autenticación; Foundry fuera de alcance |
| 2. Memoria LLM Wiki | El aporte conserva fuente original, registro sintetizado e historial |
| 3. Aislamiento e intercambio mediado | Todo agente entra por Nexus; la reutilización entre empresas exige aprobación |
| 4. Trazabilidad | Autor, persona, agente y proyecto en cada aporte |
| 5. Contexto, no autoridad | Aportes marcados como suposición y «sin revisar»; el RFD no concede permisos |
| 6. Datos mínimos y secretos | Solo resúmenes; doble filtro de secretos; cola limitada a 24 h |

**Resultado**: pasa antes y después del diseño. **Condición**: solo datos sintéticos hasta que SIPECOM apruebe responsables, conservación y eliminación.

## Project Structure

```text
specs/010-company-server-shared-memory/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
└── contracts/            # contributions.md, nexus-mcp.md, deployment.md

backend/
├── src/config.rs         # aceptar origen https declarado
├── src/auth.rs           # límite de intentos
├── src/nexus_exchange.rs # ruta de aportes
├── src/services.rs       # guardar aporte, retirar, resolver sin ser admin
└── migrations/postgres/0008_shared_memory.sql

frontend/src/             # marca «sin revisar», confirmar, retirar, conflictos
deploy/                   # install.ps1, Caddyfile, definición del servicio
```

**Structure Decision**: se mantiene la estructura `backend/` + `frontend/`; solo se añade `deploy/`. Los cambios de Nexus se especifican en su repositorio.

## Entregas

| Orden | Entrega | Dónde | Depende de |
|---|---|---|---|
| 1 | Acceso por HTTPS, límite de intentos e instalador (US1) | Brain | certificado y DNS |
| 2 | Ruta de aportes, «sin revisar», retirar, conflictos para programadores (US3) | Brain | 1 |
| 3 | RFD, envío autenticado, cola de 24 h (US2, US3) | Nexus | contrato de 2 |
| 4 | Reutilización de procesos (US4) | Brain | 2 |
| 5 | Grupos de contexto (US5) | Brain | búsqueda semántica activa |

## Riesgos

- **La captura no puede ser totalmente automática**: el MCP no observa la sesión; depende de que la CLI llame a la herramienta (R6).
- **Permisos de wikis de Nexus**: las wikis con origen `sipi_nexus` admiten a cualquier usuario activo, y configurar la detección deja las manuales en solo lectura (`access.rs:70-96`). Hay que ajustarlo en la entrega 2 para cumplir FR-024.
- **Filtro de secretos por patrones**: reduce el riesgo, no lo elimina.

## Complexity Tracking

Sin violaciones que justificar.
