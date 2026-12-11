# Implementation Plan: SIPI en Docker, probado con dos Codex

**Branch**: `015-docker-server` | **Date**: 2026-12-11 | **Spec**: [spec.md](./spec.md)

## Summary

Un `docker compose` levanta Caddy, SIPI Nexus, SIPI Brain y PostgreSQL en el PC de Kevin. Brain y Nexus comparten la red del proxy, así Brain sigue en loopback. Desde la red solo responde `/mcp` por HTTPS. Un aporte guardado entra de inmediato en el contexto del proyecto mediante un permiso de lectura sobre todos sus fragmentos (`fragment_ids: ["*"]`). Detalle y motivos en [research.md](./research.md).

## Technical Context

**Language/Version**: Rust 1.98 y Vue (Brain), Python 3.13 (Nexus)

**Primary Dependencies**: Docker Compose, Caddy, axum, FastAPI y MCP

**Storage**: PostgreSQL 18 + pgvector 0.8.7; SQLite de Nexus en un volumen

**Testing**: `pytest` (Nexus); recorrido de [quickstart.md](./quickstart.md) para el despliegue

**Target Platform**: Docker Desktop en Windows 11, contenedores Linux; cliente Codex CLI en Windows

**Project Type**: despliegue de dos servicios web existentes

**Performance Goals**: SC-001 (primer arranque < 15 min, siguientes < 1 min)

**Constraints**: sin internet entrante; solo datos sintéticos; nada hacia Anthropic

**Scale/Scope**: 2 personas, 2 proyectos de prueba

## Constitution Check

| Principio | Resultado |
|---|---|
| Brain 1, simplicidad | Cumple: un solo cambio de código en Brain (`"*"`); los permisos se cargan con datos de prueba |
| Brain 3 y Nexus I, intercambio mediado y autoridad | Cumple: los CLIs solo llegan a Nexus; cada uno con credencial propia |
| Brain 4 y Nexus V, trazabilidad | Cumple: se usan los registros existentes |
| Brain 6, secretos | Cumple: se generan al instalar, en una carpeta ignorada por git |
| Nexus II, solo lo autorizado | Cumple: lista blanca de Nexus y permisos de Brain deben coincidir; `"*"` es una autorización humana explícita, limitada a una empresa, proyecto y propósito. Historial de Codex: excepción vigente solo con datos sintéticos |
| Nexus VI, no guarda ni interpreta | Cumple |

Revisado tras el diseño: sin violaciones.

## Project Structure

```text
specs/015-docker-server/
├── plan.md, research.md, data-model.md, quickstart.md, guia-vanessa.md
└── contracts/network.md

# Este repositorio (SIPI Brain)
deploy/docker/
├── compose.yaml
├── brain.Dockerfile
├── Caddyfile
├── postgres-init.sh        # roles migrator y runtime
├── setup.ps1               # genera claves, .env y configuración en secrets/
├── seed.sql                # agentes, permisos y contexto sintéticos
├── test-data/              # authority.json y whitelist.json sintéticos
├── register_agent.py       # alta de un agente CLI
├── check-access.ps1        # comprueba los rechazos
└── README.md               # instalar, actualizar, respaldar, firewall, altas (FR-017)

backend/src/integrations.rs  # "*" en la proyección: todos los fragmentos del proyecto
backend/tests/               # prueba de "*" y de que no cruza proyectos

# sipe-sipi-nexus
apps/agents/sipi-nexus/src/nexus/infrastructure/server.py    # NEXUS_HOST
apps/agents/sipi-nexus/src/nexus/infrastructure/sources.py   # usar Brain sin archivo de respaldo; aceptar "*"
apps/agents/sipi-nexus/src/nexus/application/context.py      # idem
apps/agents/sipi-nexus/tests/                                # prueba de ambos cambios
```

**Structure Decision**: el compose vive en Brain, junto a `deploy/`, y construye Nexus desde la ruta del repositorio hermano (`SIPI_NEXUS_DIR`).

## Orden sugerido

1. Red: confirmar que Vanessa llega al puerto 9443.
2. Compilar Brain en Linux.
3. Compose y HTTPS; probar un Codex local con el certificado.
4. Cambios en Nexus, `"*"` en Brain y datos de prueba.
5. Prueba con las dos computadoras.
6. Migración de datos (P3): volcado y restauración de PostgreSQL, documentado en el README.

## Complexity Tracking

Sin violaciones que justificar.
