# Data Model

Sin tablas ni columnas nuevas.

## Reutilizadas (migración `0006_semantic_search.sql`)

- `semantic_profiles`: se registra `e5-small-onnx-v1`, con `model_digest` = SHA-256 de `model.onnx` y dimensión 384.
- `semantic_index_jobs`: cola por revisión. Estados `pending → running → ready | failed`; `cancelled` si aparece una revisión nueva.
- `semantic_embeddings`: vectores por fragmento de la revisión vigente.
- `semantic_activation_state`: control único para activar o desactivar.

## Relación de parecido (calculada, no se guarda)

| Campo | Regla |
|---|---|
| `a`, `b` | Dos registros distintos, cada par una sola vez |
| `score` | `1 - distancia coseno` mínima entre sus fragmentos |

Condiciones: misma `wiki_id` y `company_id`; ambos `active`, no retirados y en su revisión vigente; el usuario puede leer ambos; `score` igual o mayor que el umbral; cada registro es el más parecido al otro (máximo una relación por registro).
