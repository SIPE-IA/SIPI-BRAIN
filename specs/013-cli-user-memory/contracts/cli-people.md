# Contratos

## Web: `GET /api/cli-people`

Requiere sesión.

```json
{
  "people": [{
    "user_id": "…", "username": "vanessa",
    "emails": ["vanessa@example.test"],
    "tools": [{ "agent_id": "claude-code", "name": "Claude Code", "status": "available", "last_seen_at": "…" }],
    "companies": [{
      "wiki_id": "insight", "company_id": "fresenius",
      "records": [{ "record_id": "…", "title": "…", "tool": "claude-code", "received_at": "…" }]
    }]
  }],
  "unassigned": [{ "email": "…", "tools": ["codex"], "last_seen_at": "…" }],
  "users": [{ "id": "…", "username": "…" }]
}
```

- `companies` y sus registros: solo empresas que quien consulta puede leer; sin permiso no hay nombre, registro ni conteo. Se excluyen los retirados.
- `emails`, `unassigned` y `users`: solo para administradores; para los demás, listas vacías.
- `status`: estado de la herramienta (`available`, `unavailable`, `revoked`, `absent`).
- Aparecen las personas con un correo asociado o con aportes, aunque estén desactivadas.

## Web: `PUT /api/cli-emails`

Solo administradores, con la misma protección de origen que las demás escrituras.

```json
{ "email": "vanessa@example.test", "user_id": "…" }
```

`user_id: null` quita la asociación. Respuestas: `204`, `403`, `422`.

## Nexus → Brain: `POST /api/nexus-exchange/v1/contributions`

El campo `person` (nombre de usuario) se sustituye por `person_email`. El resto no cambia.

- Correo sin asociación o usuario inactivo: `403`, sin guardar el texto; se anota el uso.

## CLI → Nexus: herramienta `submit_contribution`

Añade el parámetro obligatorio `person_email`.

- Falta o su dominio no está permitido: `rejected`.
- Brain responde `403`: `denied`, con el aviso de que el correo no está asociado o no tiene permiso sobre la empresa.
