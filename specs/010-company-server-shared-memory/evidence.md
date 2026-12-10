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

## Pendiente

- `memory_rules` con Brain y Nexus ejecutándose a la vez.
- `deploy/package-pgvector.ps1` y la instalación de PostgreSQL en una máquina sin él.

- `deploy/install.ps1` **no se ha ejecutado**: instalación, permisos, servicios y actualización sobre datos existentes.
- Escenarios 1, 2 y 4 de `quickstart.md` en un servidor real, desde otro equipo.
