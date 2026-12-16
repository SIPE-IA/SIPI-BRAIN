# Contrato

## GET /api/sectors (ampliado)

Campos nuevos; los actuales no cambian.

```json
{
  "relations_status": "ready | disabled | unavailable",
  "relations_pending": 3,
  "links": [
    { "wiki_id": "insight", "a": "r1", "b": "r2", "score": 0.91,
      "confirmed": true, "kind": "same_topic", "reason": "Ambos describen la caída del inventario." },
    { "wiki_id": "insight", "a": "r1", "b": "r3", "score": 0.86,
      "confirmed": false, "kind": null, "reason": null }
  ]
}
```

- `relations_pending` cuenta solo pares visibles para quien consulta.
- Solo aparecen pares cuyos dos registros la persona puede leer.

## Respuesta que se pide a Claude

```json
{ "related": true, "kind": "same_topic", "reason": "Una sola frase en español." }
```

Con `related: false` se ignoran `kind` y `reason`. Cualquier otra forma es respuesta ilegible y no guarda nada.
