# Evidencia

## 2026-12-09 — US1 (T001, T002, T005–T012)

| Comprobación | Resultado |
|---|---|
| Línea base antes de cambios: `cargo check`, `cargo test`, typecheck y pruebas del frontend | Todo correcto; 107 pruebas Rust y 42 del frontend |
| Pruebas nuevas antes de implementar | Fallan (`validate_origin` no existía) |
| Mismas comprobaciones después | Todo correcto; 112 pruebas Rust y 42 del frontend |
| `caddy validate` con Caddy 2.11.9 (SHA-256 verificado) | Configuración válida |
| Proxy real con certificado temporal delante de un servidor simulado | Pasa `/` y `/api/session`; `404` en `/api/nexus-exchange` y `/api/agent-memory`, también con mayúsculas, `%61`, `//` y `..`; HTTP sin cifrar rechazado |
| `deploy/install.ps1` y plantillas XML | Solo análisis de sintaxis |

Notas:

- El mensaje de bloqueo del inicio de sesión se añadió en `frontend/src/api.ts`, donde viven los mensajes de error; `LoginView.vue` no cambió.
- El límite de intentos es por nombre de usuario: alguien en la red puede bloquear 15 minutos una cuenta ajena.

## 2026-12-10 — Reglas de memoria (FR-030, T050, T051)

| Comprobación | Resultado |
|---|---|
| Pruebas nuevas antes de implementar, en Brain y Nexus | Fallan |
| Brain: `nexus_contributions` y `nexus_exchange` (feature `spec001-exchange-contract`) | 4 correctas |
| Brain: suite sin esa feature | 112 correctas |
| Nexus: `pytest` y `ruff check` | 291 correctas, sin observaciones |

## 2026-12-10 — Instalación de PostgreSQL y `pgvector` desde el instalador

Código escrito en `deploy/install.ps1` y `deploy/package-pgvector.ps1`. **Sin ninguna comprobación**, ni siquiera de sintaxis.

## 2026-12-10 — Guardado de memoria (T003, T016–T018, T021, T022)

| Comprobación | Resultado |
|---|---|
| Brain: suite sin la feature del conector | 114 correctas |
| Brain: `nexus_contributions`, `nexus_exchange`, `postgres_schema`, `company_compartments` | 12 correctas |
| Nexus: `pytest` y `ruff check` | 294 correctas, sin observaciones |
| Brain y Nexus encendidos a la vez, datos ficticios: `memory_rules` y `submit_contribution` por MCP | Guardado y visible en la API web; repetir el envío no duplica |

Parciales, sin marcar: T004 (sin cambios en `postgres_schema.rs`), T019 (falta `GET /fragments`), T022 probado desde `nexus_contributions.rs`, T034 (el usuario de Brain se asigna por registro, no desde la consola), T035 (sin edición).

## Pendiente

- Insight no se comunica con Nexus.
- `deploy/package-pgvector.ps1` y la instalación de PostgreSQL en una máquina sin él.

- `deploy/install.ps1` **no se ha ejecutado**: instalación, permisos, servicios y actualización sobre datos existentes.
- Escenarios 1, 2 y 4 de `quickstart.md` en un servidor real, desde otro equipo.
