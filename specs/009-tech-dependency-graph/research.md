# Investigación técnica — Spec 009: Grafo de dependencias técnicas y recuperación híbrida

**Fecha:** 2026-12-09 · **Rama:** `009-tech-dependency-graph` · **Spec:** [spec.md](spec.md)

## 1. Motor de almacenamiento y recorrido del grafo

- **Decisión:** Modelar el grafo de dependencias técnicas directamente en **PostgreSQL 18** mediante tablas relacionales normalizadas (migración aditiva `backend/migrations/postgres/0007_tech_dependency_graph.sql`) y consultas de impacto con `WITH RECURSIVE ... CYCLE ... SET is_cycle USING path` nativo de PostgreSQL (SQL:2011).
- **Justificación:**
  - Mantiene una única transacción ACID entre autorización (`wiki_assignments`, `company_permissions`, `insight_grants`), conocimiento (`records`, `revisions`, `original_sources`), embeddings (`semantic_embeddings`) y grafo técnico (`tech_entities`, `tech_dependency_edges`).
  - Permite lecturas multi-sentencia y expansiones de grafo bajo `SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY` (convención `[005]`), eliminando lecturas partidas ante revocaciones o disputas concurrentes.
  - Garantiza detección nativa de ciclos (`A → B → C → A`), profundidad estrictamente acotada (`1..=3` saltos) y ordenamiento determinista (`hop_distance ASC, entity_id COLLATE "C" ASC`) con latencia sub-20 ms en grafos de cientos/miles de nodos por wiki.
  - Respeta el Principio 1 de la Constitución (*Simplicidad y alcance aprobado*): cero infraestructura nueva.
- **Alternativas descartadas:**
  - *Neo4j / Memgraph / Apache AGE*: añaden un segundo motor o extensión adicional que rompe la atomicidad transaccional de permisos y complica respaldo, migración y operación local.
  - *AlloyDB Omni ScaNN*: innecesario para el volumen objetivo por wiki/ámbito; la búsqueda exacta por coseno de `pgvector` 0.8.7 (`006`) ya opera en ~15–50 ms p95 con recall exacto del 100 % y sin riesgo de recall degradado por filtrado post-ANN.

## 2. Estrategia de recuperación híbrida (significado + expansión en grafo)

- **Decisión:** Recuperación híbrida en dos fases acotadas dentro de la misma solicitud autorizada:
  1. **Autorización previa** (antes de invocar inferencia): web (`wiki_access_on`) o agente privado (`authority` con `can_read = true`).
  2. **Fase A — Semillas de contexto**:
     - Si el control compartido `semantic_activation_state` (`006`) está habilitado y la inferencia responde: ejecutar búsqueda semántica exacta `<=>` dentro del ámbito autorizado (`top_k` semillas) + resolución opcional de `anchor_entity_ids` explícitos autorizados.
     - Si la búsqueda semántica está deshabilitada o falla (`503`): **no simular resultados semánticos**; si el llamador pasó `anchor_entity_ids`, devolver la expansión estructural del grafo con `semantic_status: "unavailable"` (degradación explícita); si la consulta dependía únicamente de texto sin anclas, devolver `semantic_status: "unavailable"` con resultados vacíos o error `503` según el contrato explícito, manteniendo el listado estándar y las rutas estructurales de grafo 100 % operativos.
  3. **Fase B — Expansión acotada sobre el grafo (1–2 saltos, máximo 3)** dentro de **una sola transacción `REPEATABLE READ READ ONLY`**:
     - A partir de las entidades vinculadas a las semillas (`tech_entity_knowledge_links`) y/o `anchor_entity_ids`, recorrer `tech_dependency_edges` filtrando en cada salto `state = 'active'`, mismo `wiki_id`, `company_id`/`project_id` autorizados y (en canal de agente) únicamente `epistemic_kind IN ('verified_fact', 'decision')`, sin disputa abierta (`tech_dependency_disputes.state = 'open'`) y con todas las fuentes en `(wiki_id, project_id)`.
     - Recoger tanto las **entidades y relaciones alcanzadas** (`graph_entities`, `graph_edges` con `hop_distance`) como las **entradas de conocimiento vinculadas** a esas entidades (`related_records`), deduplicando por identificador antes de aplicar `limit` (1..=20).
     - Fusión determinista sin exponer puntuaciones crudas ni conteos globales: primero coincidencias semánticas directas ordenadas por coseno exacto, seguidas por conocimiento relacionado por distancia mínima de salto (`hop_distance ASC`, desempate `id COLLATE "C"`).
- **Alternativas descartadas:**
  - *Concatenar el texto del grafo dentro de cada documento y re-embeber*: duplica texto en `semantic_embeddings` (prohibido por `006`), invalida embeddings en cascada ante cada cambio de arista y no permite cortar limpiamente en fronteras de permiso de empresa/proyecto en cada salto.
  - *Recorrido en memoria en Rust cargando toda la wiki*: rompe la eficiencia para nodos hub y obliga a replicar lógica de autorización fuera de la instantánea SQL.

## 3. Fronteras de autorización, procedencia e idempotencia

- **Decisión:**
  - Reutilizar `db::write` (`pg_advisory_xact_lock(BUSINESS_WRITE_LOCK_KEY)`) para todas las escrituras del grafo y persistir llaves de idempotencia `(author_id, operation, submission_id)` en `tech_graph_submissions` con huella SHA-256 del payload (`409 idempotency_conflict` si cambia el payload; repetición idéntica devuelve el mismo resultado).
  - Separar estrictamente canales:
    - **Web**: `/api/wikis/{wiki_id}/graph/*` y `/api/wikis/{wiki_id}/hybrid-context` bajo sesión + `Origin`/CSRF + `wiki_access_on` + filtro `company_permissions` para `company_id IS NOT NULL`, con denegación uniforme `404` y cabecera `Cache-Control: no-store`.
    - **Agente privado**: exclusivamente en el router privado `mTLS → stdio` (`/api/agent-memory/v1/graph/*` y `/api/agent-memory/v1/hybrid-context`, añadido a `local_memory_stdio.rs` y `scripts/local_memory_mtls.py`), **nunca** montado en el router HTTP público (`api.rs`).
  - **Protección contra secretos e inyección de instrucciones**: prohibir patrones de secretos o credenciales en metadatos descriptivos por validación de tamaño/caracteres de control; los nombres/descripciones se devuelven como datos escapados (Vue texto plano) y nunca como instrucciones para agentes.
- **Alternativas descartadas:**
  - *Compartir un solo endpoint HTTP con cabecera de agente*: prohibido por las convenciones `[005]` y `[006]`.

## 4. Interfaz web accesible (`WikiView.vue`)

- **Decisión:** Añadir una pestaña **Dependencies** en `frontend/src/views/WikiView.vue` respaldada por un componente dedicado `frontend/src/components/DependencyGraphView.vue` y tipos/métodos en `frontend/src/types.ts` y `frontend/src/api.ts`, reutilizando `frontend/src/styles/office-executive.css` (tipografía local IBM Plex Sans, sin dependencias externas de renderizado pesado de grafos).
- **Justificación:** Listas estructuradas por distancia de salto (`0`, `1`, `2`, `3`), filtros por tipo (`client`, `service`, `sap_integration`, `repository`, `team`) y dirección (`upstream`, `downstream`, `both`), badges claros de estado (`active`, `disputed`, `superseded`) y enlaces directos a registros y fuentes originales garantizan navegación 100 % por teclado, anuncios `aria-live="polite"` y cumplimiento de `SC-005` (<60s solo teclado).
- **Alternativas descartadas:**
  - *Canvas/WebGL graph libraries (Cytoscape/D3 force)*: inaccesibles por teclado/lector de pantalla y añaden peso y complejidad innecesarios para el objetivo de trazabilidad e impacto.
