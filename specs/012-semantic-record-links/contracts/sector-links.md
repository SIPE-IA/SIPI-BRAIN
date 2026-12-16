# Contrato: relaciones en la pantalla de sectores

## `GET /api/sectors`

Conserva la respuesta actual y añade:

```json
{
  "links_status": "ready",
  "links_pending": 0,
  "links": [
    { "wiki_id": "insight", "a": "record-id", "b": "record-id", "score": 0.91 }
  ]
}
```

| `links_status` | Significado | `links` |
|---|---|---|
| `ready` | Calculadas; vacío significa que no hay parecidos | lista |
| `preparing` | Faltan por preparar registros que el usuario puede leer | vacía |
| `disabled` | Función desactivada o no disponible | vacía |

- `links_pending` cuenta solo registros que el usuario puede leer.
- Si solo faltan registros que el usuario no puede leer, el estado es `disabled`, para no revelar que existen.
- Ningún elemento de `links` referencia un registro ausente de `groups`.

## Comandos de operador

```text
sipibrain semantic-index activate --operator <usuario> --web-verified --agent-verified
sipibrain semantic-index deactivate --operator <usuario>
```

`activate` aplica las reglas existentes: perfil correcto, cobertura del 100 % y ambos canales verificados. Si falla, informa el motivo y todo queda desactivado.

## Variables de entorno

| Variable | Uso |
|---|---|
| `SIPIBRAIN_SEMANTIC_MODEL_DIR` | Carpeta con `model.onnx` y `tokenizer.json` |
| `SIPIBRAIN_PYTHON` | Python del entorno virtual |
