# Contrato web

Todas las rutas exigen sesión; las de escritura, además, la protección CSRF actual.

| Método y ruta | Quién | Respuesta |
|---|---|---|
| `GET /api/sectors` | Cualquier usuario | `200` lista de sectores y grupos con sus registros legibles |
| `PUT /api/wikis/{wiki_id}/records/{record_id}/sector` | Escritura sobre la empresa del registro | `204`; sin permiso `404`; sector inexistente `400` |
| `POST /api/admin/sectors` | Administrador | `201`; nombre repetido `409`; nombre inválido `400` |
| `PUT /api/admin/sectors/{sector_id}` | Administrador (renombrar) | `204` |
| `POST /api/admin/sectors/{sector_id}/merge` | Administrador, cuerpo `{"into": "<id>"}` | `204` |
| `PUT /api/admin/wikis/{wiki_id}/companies/{company_id}/sector` | Administrador, cuerpo `{"sector_id": "<id>"}` | `204`; empresa sin registros `404`; sector inexistente `400` |

## GET /api/sectors

```json
{
  "classifier": "ready",
  "sectors": [{ "id": "salud", "name": "Salud", "is_new": false }],
  "groups": [
    {
      "sector": { "id": "salud", "name": "Salud", "is_new": false },
      "count": 1,
      "records": [
        { "wiki_id": "insight", "record_id": "…", "title": "…", "company_id": "…", "source": "auto" }
      ]
    }
  ],
  "pending": 0
}
```

- `classifier`: `ready`, `disabled` (sin modelo configurado) o `unavailable` (el CLI de Claude no arranca).
- «Sin clasificar» llega como grupo con `"sector": null`.
- `count` y `pending` solo cuentan registros que el usuario puede leer (FR-008).

## PUT …/sector

```json
{ "sector_id": "salud" }
```

`null` deja el registro «Sin clasificar».

## Configuración

| Variable | Uso |
|---|---|
| `SIPIBRAIN_SECTOR_MODEL` | Modelo de Claude, por ejemplo `haiku`; sin ella no se clasifica |
| `SIPIBRAIN_CLAUDE_BIN` | Ruta del CLI; por defecto `claude` |
