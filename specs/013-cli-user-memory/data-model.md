# Modelo de datos

## `person_email_assignments` (nueva, solo se añade)

| Campo | Regla |
|---|---|
| `id` | secuencial |
| `email` | en minúsculas, obligatorio |
| `user_id` | usuario de SIPI Brain; vacío significa que se quitó la asociación |
| `assigned_by` | administrador que hizo el cambio |
| `assigned_at` | fecha |

La asociación vigente de un correo es su fila más reciente. Las anteriores son el historial (FR-003).

## `cli_usages` (nueva)

| Campo | Regla |
|---|---|
| `email` | en minúsculas |
| `agent_id` | herramienta registrada |
| `last_seen_at` | último aporte recibido, aceptado o no |

Clave: (`email`, `agent_id`). De aquí salen las herramientas de cada persona y los correos pendientes.

## Aportes (sin cambios)

La fuente original ya guarda `contributor_id` (persona), `origin_ref` (herramienta), `origin_kind = 'nexus_cli'` y `received_at`. Cambiar una asociación no modifica aportes anteriores (FR-006).
