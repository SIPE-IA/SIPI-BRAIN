# Contrato: aportes de Nexus a Brain

`POST http://127.0.0.1:8080/api/nexus-exchange/v1/contributions`
`Authorization: Bearer <connector token>` · no accesible desde la red.

```json
{
  "idempotency_key": "sha256",
  "author": "<agent_id de la CLI>",
  "person": "<usuario de SIPI Brain responsable>",
  "company_id": "...", "client_id": "...", "project_id": "...",
  "purpose": "...",
  "kind": "decision | note",
  "title": "...",
  "text": "resumen",
  "record_id": "solo al editar",
  "base_revision_id": "solo al editar",
  "contributed_at": "2026-12-09T10:00:00+00:00"
}
```

| Respuesta | Condición |
|---|---|
| `201` `{status: "stored", record_id, revision_id}` | Registro nuevo o edición aplicada, «sin revisar», `epistemic_kind = assumption` |
| `201` `{status: "conflict", record_id, conflict_id}` | La edición partía de una versión desactualizada; ambas propuestas se conservan |
| `409` | Misma `idempotency_key` y mismo contenido: ya estaba |
| `403` | La persona no existe, está inactiva o no tiene `write` en la empresa |
| `404` | La empresa no tiene compartimento receptor, o el proyecto no pertenece al cliente |
| `422` | Campos inválidos, texto vacío o demasiado largo, o posible secreto |
| `401` | Token inválido |

Edición: `record_id` y `base_revision_id` van juntos; el registro debe pertenecer a la misma empresa y proyecto.

## Reglas de memoria

`GET /api/nexus-exchange/v1/memory-rules`, con el mismo bearer del conector (`401` sin él).

```json
{"saved": ["decision", "note"], "never_saved": ["conversation", "source_code", "secrets"], "max_text_chars": 4000, "requires_rfd": true, "review_status_on_save": "unreviewed"}
```

`max_text_chars` y `saved` salen de las mismas constantes que validan un aporte. No contiene datos de empresas.

## Contexto para agentes

Cada versión vigente genera un fragmento en `company_fragments`. Nexus obtiene sus identificadores con `GET /api/nexus-exchange/v1/fragments?company_id=&project_id=`, que devuelve `fragment_id`, `record_id`, `revision_id`, `title` y `review_status`, y los pide por la ruta de proyecciones existente, con los mismos permisos.

Reglas: nunca sobrescribe; `author` se conserva en `original_sources.origin_ref`; el cuerpo no se escribe en registros ni errores.

Cambios frente al contrato propuesto por Nexus: ruta nueva, autenticación por token, campos `person`, `kind` y `title`.
