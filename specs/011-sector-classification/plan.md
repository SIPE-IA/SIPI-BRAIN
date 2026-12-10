# Implementation Plan: Clasificación automática del conocimiento por sector

**Branch**: `011-sector-classification` (sin crear) | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)

## Summary

Una tarea en segundo plano dentro de `sipibrain serve` busca registros de empresa sin sector, pregunta a un modelo local (Ollama) a qué sector pertenecen y guarda la respuesta. Si ningún sector encaja, crea uno. La web muestra los grupos y permite corregir. Alcance: historias 1 a 3; la 4 está aplazada. Decisiones en [research.md](research.md).

## Technical Context

**Language/Version**: Rust 1.98 (backend), TypeScript + Vue 3 (frontend)

**Primary Dependencies**: Axum, SQLx; nueva: `reqwest` (solo HTTP a loopback, sin TLS); Ollama instalado aparte

**Storage**: PostgreSQL 18, migración `0009_sectors.sql`

**Testing**: `cargo test` con un Ollama simulado; `vitest`; un conjunto de 50 textos ficticios para medir el modelo real

**Target Platform**: Servidor Windows de la empresa; PC local para la demo

**Project Type**: Aplicación web

**Performance Goals**: Registro clasificado en menos de un minuto (SC-001), sin retrasar el guardado

**Constraints**: Sin servicios externos (FR-014); la dirección de Ollama debe ser loopback

**Scale/Scope**: Cientos a pocos miles de registros; un registro a la vez

## Constitution Check

| Principio | Cumple | Cómo |
|---|---|---|
| 1. Simplicidad | Sí | Sin cola ni servicio nuevo: la tarea consulta lo que falta por clasificar. |
| 2. LLM Wiki | Sí | No modifica fuentes ni registros; la clasificación es una tabla aparte. |
| 3. Aislamiento | Sí | Grupos y conteos filtrados por los permisos de lectura existentes. El nombre de un sector se valida para no revelar clientes. |
| 4. Trazabilidad | Sí | Las asignaciones solo se añaden: origen, autor y fecha. |
| 5. Contexto, no autoridad | Sí | El sector no concede acceso. El texto del registro se trata como dato. |
| 6. Datos mínimos | Sí | No se guarda el prompt ni la respuesta del modelo. |

Sin violaciones. Revisado de nuevo tras el diseño: sin cambios.

## Project Structure

```text
specs/011-sector-classification/
├── spec.md, audit.md, plan.md, research.md
├── data-model.md, quickstart.md
└── contracts/api.md

backend/
├── migrations/postgres/0009_sectors.sql   # nuevo
├── src/sectors.rs                         # nuevo: modelo, tarea, grupos, corrección
├── src/{api.rs,main.rs,lib.rs,db.rs}      # rutas y arranque de la tarea
└── tests/sectors.rs                       # nuevo

frontend/src/
├── views/SectorsView.vue                  # nuevo
├── {App.vue,api.ts,types.ts}
└── tests/sectors.spec.ts                  # nuevo
```

**Structure Decision**: Un módulo y una vista, siguiendo la estructura actual.

## Dependencias con la spec 010

- La 011 usa `record_withdrawals` (migración `0008`, aún sin commit): la 010 debe confirmarse antes.
- La 010 (T040) reservaba el número `0009`; debe pasar a `0010`.
- La 011 reemplaza la historia 5 de la 010 (T044–T046).

## Complexity Tracking

Sin entradas.
