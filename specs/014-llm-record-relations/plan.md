# Implementation Plan: Relaciones entre registros confirmadas y explicadas por IA

**Branch**: `014-llm-record-relations` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)

## Summary

La similitud de la spec 012 elige hasta 5 candidatos por registro dentro de su empresa. Un proceso en segundo plano pregunta por cada par al CLI de Claude, guarda el veredicto y `GET /api/sectors` devuelve líneas confirmadas (con tipo y motivo) o no confirmadas.

## Technical Context

**Language/Version**: Rust (Axum, sqlx); Vue 3 + TypeScript

**Primary Dependencies**: las existentes; CLI de Claude ya usado por la spec 011. Ninguna nueva.

**Storage**: PostgreSQL 18 + pgvector; una tabla nueva

**Testing**: `cargo test` con un CLI falso; Vitest; evaluación manual de 40 pares con el CLI real

**Target Platform**: servidor Windows/Linux; navegador

**Project Type**: aplicación web (backend + frontend)

**Performance Goals**: relaciones de un registro nuevo en menos de 5 minutos (SC-002); la lectura nunca espera a la IA

**Constraints**: como máximo 5 candidatos por registro; una consulta a la vez; sin consultas repetidas

**Scale/Scope**: cientos de registros

## Constitution Check

| Principio | Cumplimiento |
|---|---|
| 1. Simplicidad | Reutiliza la llamada al CLI, los vectores y la pantalla existentes. |
| 3. Aislamiento | Candidatos solo dentro de la misma empresa y wiki; la lectura filtra por permisos. |
| 4. Trazabilidad | Cada veredicto guarda revisiones, modelo y fecha. |
| 5. Contexto, no autoridad | El veredicto solo dibuja una línea; no concede permisos ni cambia registros. |
| 6. Secretos protegidos | Registros con aspecto de secreto no se envían; motivos con ese aspecto se descartan. |
| Protección de datos | **Pendiente**: SIPECOM no ha confirmado el envío de datos reales a Anthropic. El usuario eligió revisar todas las empresas (Clarifications). |

Sin variable `SIPIBRAIN_RELATION_MODEL` no se envía nada. Revisado de nuevo tras el diseño: sin cambios.

## Project Structure

```text
specs/014-llm-record-relations/
├── plan.md, research.md, data-model.md, quickstart.md
├── contracts/relations.md
└── evaluation/pairs.json        # 40 pares sintéticos (SC-001)

backend/
├── migrations/postgres/0012_record_relations.sql
├── src/relations.rs             # candidatos, proceso en segundo plano, lectura
├── src/sectors.rs               # llamada al CLI compartida; overview usa relations
├── src/main.rs                  # arranca el proceso
└── tests/record_relations.rs

frontend/src/
├── components/SectorNetwork.vue # línea punteada, motivo al tocarla
├── views/SectorsView.vue        # avisos y motivo
├── types.ts
└── tests/sectors.spec.ts
```

**Structure Decision**: la estructura web existente; un módulo nuevo para no agrandar `sectors.rs`.
