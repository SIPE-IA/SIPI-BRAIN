# Implementation Plan: Memoria de CLIs agrupada por persona

**Branch**: `013-cli-user-memory` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)

## Summary

El mapa de memoria se divide en «Agentes» y «CLIs de usuarios», esta última con un bloque por persona. La persona se reconoce por el correo que declara el CLI: Nexus lo envía con cada aporte y SIPI Brain lo traduce a un usuario con la asociación que hace un administrador. El contexto de cada persona se obtiene de lo que ya se guarda en cada aporte (quién, con qué herramienta, cuándo); no se crean wikis nuevas.

## Technical Context

**Language/Version**: Rust (SIPI Brain), Vue 3 + TypeScript (web), Python (SIPI Nexus)

**Primary Dependencies**: las existentes; ninguna nueva

**Storage**: PostgreSQL 18; una migración con dos tablas

**Testing**: `cargo test`, `npm test`, `pytest`

**Target Platform**: entorno local de desarrollo

**Project Type**: aplicación web y servicio mediador, en dos repositorios

**Performance Goals**: la zona de CLIs abre en menos de 3 segundos con 10 personas y 4 CLIs cada una

**Constraints**: agrupar no amplía permisos; identidad declarada, no verificada

**Scale/Scope**: decenas de personas

## Constitution Check

| Principio | Cumple | Cómo |
|---|---|---|
| 1. Simplicidad y alcance | Sí | Dos tablas, sin wikis nuevas ni dependencias |
| 2. Memoria LLM Wiki | Sí | Los aportes siguen guardando fuente original, registro y revisión |
| 3. Aislamiento e intercambio mediado | Sí | Todo aporte pasa por Nexus y exige autorización de escritura; la lectura exige permiso sobre la empresa |
| 4. Trazabilidad | Sí, con límite | Se registra persona, herramienta y fecha; la persona es declarada y así se indica |
| 5. Contexto, no autoridad | Sí | Los aportes siguen entrando como «sin revisar» |
| 6. Datos mínimos | Sí | Solo se añade el correo |

Revisado tras el diseño: sin cambios. El límite del principio 4 es el riesgo que el usuario aceptó el 2026-12-11.

## Project Structure

```text
backend/
├── migrations/postgres/0011_cli_people.sql   # nuevo
├── src/cli_people.rs                         # nuevo: lectura de la zona y asociación de correos
├── src/api.rs                                # dos rutas web
├── src/models.rs, src/services.rs            # el aporte recibe `person_email`
└── tests/cli_people.rs                       # nuevo
frontend/src/
├── components/CliPeople.vue                  # nuevo
├── views/MemoryMapView.vue                   # separa las dos zonas
└── tests/cli-people.spec.ts                  # nuevo

sipe-sipi-nexus/ (repositorio aparte)
├── packages/nexus-mcp/                       # `submit_contribution` recibe `person_email`
└── apps/agents/sipi-nexus/                   # reenvía el correo; deja de usar el usuario de la credencial
```

**Structure Decision**: se amplía la aplicación actual. Los cambios de Nexus se hacen sobre su trabajo sin confirmar de la especificación 010, que se conserva.

## Complexity Tracking

Sin violaciones.
