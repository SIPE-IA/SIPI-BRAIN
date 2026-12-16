# Data Model: Brain bloqueado hasta conectar Nexus

## nexus_connection (una fila, `id = 1`)

| Campo | Tipo | Regla |
|---|---|---|
| `id` | entero | siempre 1 |
| `url` | texto, nulo | formato según R4; nulo = no configurado |
| `status` | texto | `not_configured`, `unreachable`, `connected` |
| `last_checked_at` | marca de tiempo | última comprobación |
| `last_connected_at` | marca de tiempo, nula | última respuesta correcta |
| `last_error` | texto, nulo | código corto del fallo (`timeout`, `tls`, `http_<n>`, `refused`), sin secretos |
| `updated_by` | usuario, nulo | quien guardó la URL |
| `updated_at` | marca de tiempo | |

**Transiciones**: guardar URL → comprobación inmediata → `connected` | `unreachable`; `connected` → `unreachable` tras 10 s sin éxito; `unreachable` → `connected` con una respuesta correcta; borrar URL → `not_configured`.

**Estado de bloqueo**: derivado: bloqueado ⇔ `status != connected`. No se almacena aparte.

**Eventos**: cada cambio de URL y de estado se escribe en el registro de eventos existente con persona o causa (FR-011).
