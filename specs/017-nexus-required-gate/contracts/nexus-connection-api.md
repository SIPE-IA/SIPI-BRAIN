# Contract: API de conexión a Nexus

Prefijo `/api`. Sesión y CSRF como el resto de la API web.

| Método y ruta | Quién | Respuesta |
|---|---|---|
| `GET /nexus-connection` | cualquier sesión | `{ url, status, last_checked_at, last_error, blocked }` (la URL solo se devuelve a administradores) |
| `PUT /admin/nexus-connection` | administrador | cuerpo `{ "url": "https://…" }` o `{ "url": null }`; comprueba al guardar; devuelve el mismo objeto que el GET; `400 invalid_input` si el formato no es válido; `403` si no es administrador |

## Bloqueo

Toda ruta fuera de `/session`, `/login`, `/logout`, `/nexus-connection`, `/admin/nexus-connection` y `/admin/nexus-detection*` responde con el estado bloqueado:

```json
{ "error": "nexus_required", "message": "SIPI Nexus must be connected.", "status": "unreachable" }
```

con HTTP `503`. Aplica a `/agent-memory/v1` y `/nexus-exchange/v1`. Los textos de la interfaz salen en español.
