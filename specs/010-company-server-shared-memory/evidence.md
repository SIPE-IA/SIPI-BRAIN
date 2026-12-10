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

## Pendiente

- `deploy/install.ps1` **no se ha ejecutado**: instalación, permisos, servicios y actualización sobre datos existentes.
- Escenarios 1, 2 y 4 de `quickstart.md` en un servidor real, desde otro equipo.
