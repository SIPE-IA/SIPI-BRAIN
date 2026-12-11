# Research

## Modelo y formato

- **Decision**: `intfloat/multilingual-e5-small`, archivo `onnx/model.onnx` y `onnx/tokenizer.json`, revisión `614241f622f53c4eeff9890bdc4f31cfecc418b3`, licencia MIT.

| Archivo | Bytes | SHA-256 |
|---|---|---|
| `onnx/model.onnx` | 470268510 | `ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665` |
| `onnx/tokenizer.json` | 17082730 | `0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39` |

- **Rationale**: la dimensión (384) coincide con la tabla existente.
- **Alternatives considered**: PyTorch con `sentence-transformers` (instalación mucho mayor); variante cuantizada de 118 MB (depende de instrucciones AVX-512 del procesador).
- **Pendiente de verificar al implementar**: agrupación por media, prefijos `query:`/`passage:` y límite de 512 tokens no se pudieron leer en la ficha del modelo; se toman como supuesto y se validan con la evaluación.

## Dependencias de Python

- **Decision**: entorno virtual propio, indicado con `SIPIBRAIN_PYTHON`.
- **Rationale**: el proceso se lanza con `python -I`, que ignora los paquetes instalados por usuario. En el equipo hay `onnxruntime` y `numpy`, pero falta `tokenizers`.

## Perfil

- **Decision**: perfil nuevo `e5-small-onnx-v1` cuando `SIPIBRAIN_SEMANTIC_MODEL_DIR` está definido; sin él se mantiene el perfil determinista actual.
- **Rationale**: no mezclar vectores de dos métodos y no exigir el modelo en las pruebas automatizadas.

## Cálculo de relaciones

- **Decision**: consulta SQL al abrir la pantalla; distancia coseno mínima entre fragmentos; solo parejas en las que cada registro es el más parecido al otro (antes, hasta 3 por registro: 64 % de precisión).
- **Rationale**: con cientos de registros no hace falta guardar el resultado, y los permisos se aplican siempre al día.
- **Alternatives considered**: tabla de relaciones precalculada (habría que invalidarla al cambiar permisos o revisiones).

## Umbral de parecido

- **Decision**: constante por perfil, fijada midiendo el conjunto sintético de 20 registros (SC-001).
- **Rationale**: este modelo da puntuaciones altas incluso entre textos poco relacionados; un valor supuesto no sirve.

## Dibujo

- **Decision**: SVG propio, ampliando `SectorNetwork.vue`.
- **Alternatives considered**: librería de grafos (dependencia nueva sin necesidad a esta escala).
