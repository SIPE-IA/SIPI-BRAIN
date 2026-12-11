# Tasks: Relaciones entre registros por significado

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/sector-links.md](contracts/sector-links.md), [quickstart.md](quickstart.md)

**Tests**: incluidas; cada prueba se escribe antes y debe fallar primero.

## Phase 1: Setup

- [X] T001 [P] Crear `scripts/semantic-inference/requirements.txt` con versiones fijadas de `onnxruntime`, `tokenizers` y `numpy`
- [X] T002 [P] Crear `scripts/semantic-inference/download_model.py <carpeta>`: descarga `onnx/model.onnx` y `onnx/tokenizer.json` de `intfloat/multilingual-e5-small` en la revisión `614241f622f53c4eeff9890bdc4f31cfecc418b3`, verifica los SHA-256 de `research.md` y borra el archivo si no coincide; incluye autocomprobación del rechazo por hash incorrecto
- [X] T003 Crear el entorno virtual en `C:\Users\kfernandez\sipi-dev\semantic-venv`, instalar `requirements.txt` y ejecutar la descarga (unos 490 MB) en `C:\Users\kfernandez\sipi-dev\models\e5-small`

## Phase 2: Foundational (bloquea todas las historias)

- [X] T004 En `scripts/semantic-inference/server.py`, usar el modelo ONNX cuando `SIPIBRAIN_SEMANTIC_MODEL_DIR` esté definido (prefijos `query:`/`passage:`, máximo 512 tokens, agrupación por media y normalización L2); si el directorio está definido y el modelo no carga, responder error sin recurrir al método determinista. Cargar el modelo al arrancar el proceso y, en `backend/src/semantic_index.rs`, dar a la primera petición un límite de 120 segundos (las siguientes siguen en 10). Contrastar estos parámetros con la ficha del modelo
- [X] T005 Escribir en `backend/tests/semantic_index.rs` las pruebas del perfil: con directorio de modelo, perfil `e5-small-onnx-v1` y `model_digest` = SHA-256 de `model.onnx`; sin él, el perfil determinista actual
- [X] T006 Implementar la selección de perfil en `backend/src/semantic_index.rs` y `backend/src/semantic_search.rs`, usada igual por el servidor web (`backend/src/api.rs`) y por el proceso del canal de agentes (`backend/src/main.rs`), y actualizar `PINNED_WORKER_DIGEST` y `scripts/semantic-inference/manifest.json` tras el cambio de `server.py`
- [X] T007 Arrancar en `backend/src/main.rs` un indexador en segundo plano (como `sectors::run`) que registre el perfil y ejecute `index_all_pending` cada 10 segundos; un fallo se registra y se reintenta sin detener el servidor
- [X] T008 Escribir en `backend/tests/semantic_activation.rs` las pruebas de activar y desactivar: sin `--web-verified` y `--agent-verified`, o con cobertura menor al 100 %, todo queda desactivado
- [X] T009 Añadir en `backend/src/main.rs` los comandos `semantic-index activate --operator <usuario> --web-verified --agent-verified` y `semantic-index deactivate --operator <usuario>`, solo para operadores autorizados, sobre `set_activation_state`

**Checkpoint**: los registros se indexan solos y la función se puede activar y desactivar.

## Phase 3: User Story 1 - Ver qué registros hablan de lo mismo (P1) 🎯 MVP

**Goal**: líneas entre registros parecidos, en una red por sector y empresa.

**Independent Test**: dos registros de una empresa sobre un tema y un tercero distinto; solo los dos primeros aparecen unidos.

- [X] T010 [US1] Escribir `backend/tests/sector_links.rs`: par parecido unido; «misma `wiki_id` y `company_id`»; texto idéntico en dos empresas sin línea; usuario sin permiso sobre un extremo sin línea; registros retirados, en conflicto o en revisión no vigente excluidos; «máximo 3 relaciones por registro»; `score` «igual o mayor que el umbral»; al revocar un permiso, la siguiente consulta ya no devuelve esas líneas; consultar las relaciones no escribe enlaces, dependencias ni registros
- [X] T011 [US1] En `backend/src/sectors.rs`, añadir `links` (`wiki_id`, `a`, `b`, `score`) a `overview`, en la misma transacción de lectura y solo entre los registros visibles: `score` = 1 − distancia coseno mínima entre fragmentos, cada par una vez, asignando de la más cercana a la más lejana hasta 3 por registro
- [X] T012 [US1] Escribir en `frontend/src/tests/sectors.spec.ts`: secciones por sector y, dentro, por empresa con su nombre; una línea de parecido por cada elemento de `links`; la ventana lista los relacionados y permite abrirlos
- [X] T013 [P] [US1] Añadir `links`, `links_status` y `links_pending` a `SectorOverview` en `frontend/src/types.ts`
- [X] T014 [US1] Reorganizar `frontend/src/components/SectorNetwork.vue`: un bloque por sector, dentro una sección rotulada por empresa, líneas de parecido con estilo distinto a las de pertenencia (también entre sectores de una misma empresa) y leyenda
- [X] T015 [US1] Listar los relacionados en la ventana de detalle de `frontend/src/views/SectorsView.vue`

## Phase 4: User Story 2 - Las relaciones se mantienen solas (P2)

**Goal**: guardar o corregir un registro actualiza sus relaciones.

**Independent Test**: guardar un registro parecido a otro y verlo unido antes de un minuto.

- [X] T016 [US2] Añadir a `backend/tests/sector_links.rs`: un registro nuevo aparece unido tras una pasada del indexador; una revisión nueva sustituye las relaciones anteriores; un registro retirado desaparece; un fallo de inferencia no impide guardar
- [X] T017 [US2] Corregir en `backend/src/semantic_index.rs` lo que esas pruebas revelen sin cubrir (los registros anteriores se encolan con `reconcile_missing_jobs`)

## Phase 5: User Story 3 - Saber por qué no hay líneas (P3)

**Goal**: la pantalla distingue sin parecidos, preparando y desactivado.

**Independent Test**: desactivar la función y abrir Sectors.

- [X] T018 [US3] Añadir a `backend/tests/sector_links.rs`: `links_status` es `ready`, `preparing` o `disabled`; con `preparing` o `disabled`, `links` va vacío; `links_pending` cuenta solo registros que el usuario puede leer; un registro sin preparar que el usuario no puede leer produce `disabled` con 0 pendientes, nunca `preparing`
- [X] T019 [US3] Implementar `links_status` y `links_pending` en `backend/src/sectors.rs` a partir de `evaluate_activation` (`preparing` solo si el motivo es `coverage_incomplete` y hay pendientes visibles para el usuario; en cualquier otro caso, `disabled`)
- [X] T020 [US3] Mostrar en `frontend/src/views/SectorsView.vue` el aviso de relaciones no disponibles o el número en preparación, conservando red y lista, con su prueba en `frontend/src/tests/sectors.spec.ts`

## Phase 6: Medición, activación y cierre

- [ ] T021 Medir con el modelo real 20 registros sintéticos en `specs/012-semantic-record-links/evaluation/`, fijar el umbral en `backend/src/sectors.rs` y comprobar SC-001 (8 de cada 10 líneas correctas)
- [ ] T022 Ejecutar con el modelo real la evaluación SC-003 de la especificación 006 en web y agentes (90 % de aciertos, 0 accesos indebidos) y anotar el resultado en `specs/012-semantic-record-links/evidence.md`; si no existe la batería de consultas, crearla sintética y mostrarla al usuario. Si no pasa, detenerse y avisar: no activar
- [ ] T023 Si T022 pasa, activar en el entorno local y recorrer los escenarios de `specs/012-semantic-record-links/quickstart.md`, incluidos SC-003 (menos de un minuto) y SC-004 (generar 100 registros sintéticos en una base de datos de prueba y abrir la red en menos de 3 segundos), anotando resultados en `evidence.md`
- [ ] T024 Ejecutar las suites de backend y frontend y actualizar `specs/README.md` y `AGENTS.md`

## Dependencies & Execution Order

- Setup → Foundational → US1 → US2 y US3 (independientes entre sí) → Medición y cierre.
- T003 depende de T001 y T002. T021–T023 requieren T003.
- Las pruebas automatizadas usan el método determinista y no necesitan descargar el modelo.

## Parallel Opportunities

- T001 y T002.
- T013 junto con T010–T011.
- US2 y US3 se pueden repartir, coordinando `backend/tests/sector_links.rs`.

## Implementation Strategy

1. **MVP**: fases 1 a 3. Ver las líneas con datos reales requiere además T021–T023, porque la función solo se enciende tras la evaluación.
2. Añadir US2 y US3.
3. Medir, activar y cerrar.
