# Tasks: SIPI Brain como memoria compartida de la empresa

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Reglas para todas las tareas**

- Rutas relativas a este repositorio. Las que empiezan por `NEXUS:` son relativas a `C:\Users\kfernandez\projects\sipe-sipi-nexus` y requieren su propia rama allí.
- Código, identificadores y UI en inglés. Solo datos sintéticos.
- En tareas de pruebas: escribirlas primero y comprobar que fallan. Verificar con `make check` y `make test`.
- Errores de acceso uniformes (`404` o `403` según el patrón existente en `backend/src/access.rs`), sin revelar existencia ni contenido.

## Phase 1: Setup

- [X] T001 Ejecutar `make check` y `make test` en la rama sin cambios y anotar en `specs/010-company-server-shared-memory/evidence.md` las pruebas que ya fallan
- [X] T002 [P] Crear `deploy/README.md` con los requisitos (PostgreSQL 18, pgvector 0.8.7, certificado, nombre DNS) y las versiones fijadas de Caddy y WinSW con su SHA-256 tomado de la publicación oficial

## Phase 2: Foundational

Bloquea US3 y US4.

- [X] T003 Crear `backend/migrations/postgres/0008_shared_memory.sql`, solo aditiva: columna `company_compartments.receives_contributions BOOLEAN NOT NULL DEFAULT false`; índice único parcial sobre `company_id` donde sea `true`; tabla `record_withdrawals(record_id TEXT PRIMARY KEY REFERENCES records(id), withdrawn_by TEXT NOT NULL REFERENCES users(id), withdrawn_at TEXT NOT NULL)`
- [ ] T004 Registrar la migración 0008 en la verificación de esquema de `backend/src/db.rs` y actualizar `backend/tests/postgres_schema.rs`; revisar si `backend/migrate/src/mapping.rs` necesita las columnas y tabla nuevas para que sus pruebas sigan pasando

## Phase 3: User Story 1 - Acceso desde la red de la empresa (P1) 🎯 MVP

**Goal**: instalar en un servidor y entrar desde otro equipo por HTTPS.

**Independent Test**: escenarios 1, 2 y 4 de `quickstart.md`.

- [X] T005 [P] [US1] Pruebas en `backend/tests/security.rs`: `SIPIBRAIN_ORIGIN=https://brain.example.internal` se acepta; `http://` no local, con ruta, con barra final o con `@` se rechaza; la cookie de sesión lleva `Secure`; la escucha no loopback sigue rechazada
- [X] T006 [US1] Modificar `origin()` en `backend/src/config.rs` para aceptar un host no local solo con esquema `https`; `validate_bind` no cambia
- [X] T007 [P] [US1] Pruebas en `backend/tests/security.rs`: tras 5 intentos fallidos del mismo usuario en 15 minutos, `/api/login` responde `429` incluso con la contraseña correcta; pasada la ventana vuelve a funcionar; un usuario inexistente se comporta igual
- [X] T008 [US1] Implementar ese límite en memoria en `backend/src/auth.rs` y el código de error `429` en `backend/src/models.rs`; mostrar el mensaje en `frontend/src/views/LoginView.vue`
- [X] T009 [P] [US1] Crear `deploy/Caddyfile`: escucha `:443` con certificado y clave de la empresa, reenvía a `127.0.0.1:8080`, responde `404` a `/api/nexus-exchange/*` y `/api/agent-memory/*`, y no redirige ni sirve HTTP sin cifrar
- [X] T010 [P] [US1] Crear `deploy/sipibrain-service.xml` y `deploy/caddy-service.xml` (WinSW): arranque automático, reinicio ante fallo, registros rotados, variables `SIPIBRAIN_ORIGIN`, `SIPIBRAIN_DATABASE_URL` y `SIPIBRAIN_NEXUS_EXCHANGE_CONFIG` sin valores secretos en el repositorio
- [X] T011 [US1] Crear `deploy/install.ps1` según `contracts/deployment.md`: exige administrador; parámetros nombre DNS, certificado y clave; pide la contraseña de base de datos con `Read-Host -AsSecureString`; comprueba PostgreSQL 18 y pgvector 0.8.7; crea rol y base si faltan; hace `pg_dump` antes de actualizar; ejecuta las migraciones con el comando existente de `backend/src/main.rs`; copia binario y `frontend/dist`; restringe con ACL el archivo de secretos; registra servicios; comprueba salud; ante un fallo se detiene sin borrar datos; es repetible
- [X] T012 [US1] Completar `deploy/README.md` con instalación, actualización, creación del primer administrador, restauración del respaldo y desinstalación sin borrar la base

**Checkpoint**: la web funciona desde la red.

## Phase 4: User Story 2 - Agentes solo por Nexus (P1)

**Goal**: la CLI y los agentes con IP y puerto llegan a Brain únicamente por Nexus.

**Independent Test**: escenario 3 de `quickstart.md`; un agente de cada tipo obtiene contexto permitido y se le deniega el prohibido.

- [ ] T013 [P] [US2] Crear `deploy/test-exposure.ps1`: contra el nombre DNS, verifica `404` en `/api/nexus-exchange/v1/projections` y `/api/agent-memory/v1/context`, y que los puertos 8080 y 5432 no respondan desde fuera
- [ ] T014 [US2] Ampliar `deploy/Caddyfile` para publicar solo las rutas MCP y A2A de SIPI Nexus, tomando las rutas reales de `NEXUS: apps/agents/sipi-nexus/src/nexus/infrastructure/server.py`; el panel de administración de Nexus no se publica sin su autenticación
- [ ] T015 [US2] Añadir a `deploy/README.md` cómo registrar, suspender y revocar un agente CLI y uno con IP y puerto en Nexus, y cómo configurar `NEXUS_BRAIN_VAULT_URL` y `NEXUS_BRAIN_CONNECTOR_TOKEN` en loopback

**Checkpoint**: lectura de contexto de extremo a extremo.

## Phase 5: User Story 3 - Dos programadores sin pisarse (P1)

**Goal**: aportes automáticos desde las CLI, visibles de inmediato como «sin revisar», sin pérdidas.

**Independent Test**: escenarios 5 a 9 de `quickstart.md`.

### Brain: recibir aportes

- [X] T016 [P] [US3] Pruebas en `backend/tests/nexus_contributions.rs` (registrarlo en `backend/Cargo.toml` con `required-features` igual que `nexus_exchange`) para cada fila de respuestas de `contracts/contributions.md`: `201`, `409`, `403`, `404`, `422`, `401`; comprobar que nada se guarda en los casos de error y que el cuerpo no aparece en errores
- [X] T017 [P] [US3] Crear `backend/src/secret_filter.rs` (y declararlo en `backend/src/lib.rs`) con pruebas unitarias: detecta claves privadas PEM, `Bearer <token>`, `password=` / `pwd=` y cadenas de conexión con credenciales; no marca texto normal
- [X] T018 [US3] Implementar `save_contribution` en `backend/src/services.rs` en una transacción: resuelve el compartimento con `receives_contributions = true` para `company_id`; exige que `project_id` pertenezca a `client_id`; exige usuario activo `person` con permiso `write` vigente en `company_permissions`; `kind` solo `decision` o `note`; `title` no vacío; `text` entre 1 y 4000 caracteres; aplica el filtro de secretos a `title` y `text`; crea `records`, `revisions` con `epistemic_kind='assumption'`, `original_sources` con `origin_kind='nexus_cli'` y `origin_ref=author`, `source_references`, `record_submissions` con `submission_id=idempotency_key`, y un `wiki_events` sin contenido
- [ ] T019 [US3] Publicar el contexto para agentes (FR-029): en `backend/src/services.rs`, dentro de la misma transacción de `save_contribution`, insertar el fragmento en `company_fragments` (`classification='enterprise_llmwiki'`, `projected_text` = título y texto, `projection_hash` SHA-256) igual que la inserción existente; hacer lo mismo cuando cambie la versión vigente por edición o resolución de conflicto; añadir `GET /fragments` en `backend/src/nexus_exchange.rs` según `contracts/contributions.md`; prueba de ida y vuelta en `backend/tests/nexus_contributions.rs`: aporte → listado → proyección entrega el texto a un agente con permiso `receive` y lo niega sin él
- [ ] T020 [US3] Editar desde la CLI (FR-013): `save_contribution` en `backend/src/services.rs` acepta `record_id` y `base_revision_id` (ambos o ninguno) y reutiliza la lógica de `propose`; responde `stored` o `conflict` según `contracts/contributions.md`; pruebas en `backend/tests/nexus_contributions.rs`: dos ediciones sobre la misma versión producen un conflicto con las dos propuestas, y un registro de otra empresa se deniega
- [X] T021 [US3] Añadir `POST /contributions` en `backend/src/nexus_exchange.rs` con `verify_connector_bearer`
- [X] T022 [US3] Añadir en `backend/src/main.rs` un comando de operador para marcar el compartimento receptor de una empresa, con su prueba en `backend/tests/company_compartments.rs`
- [X] T050 [US3] Reglas de memoria (FR-030): añadir `GET /memory-rules` en `backend/src/nexus_exchange.rs` según `contracts/contributions.md`, usando las mismas constantes que valida `save_contribution`; pruebas en `backend/tests/nexus_contributions.rs`: respuesta con bearer válido y `401` sin él

### Brain: permisos, revisión, retirada y conflictos

- [ ] T023 [P] [US3] Pruebas en `backend/tests/authorization_regressions.rs`: un programador sin permiso sobre una empresa no lee ni escribe sus registros, tampoco en wikis `source_origin='sipi_nexus'`; con permiso `write` sí escribe aunque la detección de Nexus esté configurada
- [ ] T024 [US3] Ajustar `wiki_access_on` en `backend/src/access.rs` para cumplir T023 sin romper `backend/tests/nexus_agent_detection.rs`; si ambas reglas se contradicen, detenerse y consultar
- [ ] T025 [P] [US3] Pruebas en `backend/tests/conflicts.rs`: un programador con `write` en la empresa resuelve un conflicto; sin permiso se le deniega; 100 ediciones concurrentes sobre la misma versión no pierden ninguna propuesta
- [ ] T026 [US3] En `resolve` de `backend/src/services.rs` sustituir la exigencia `admin_on` por permiso `write` sobre la empresa del registro; los registros sin empresa siguen exigiendo administrador
- [ ] T027 [P] [US3] Pruebas en `backend/tests/wiki_contract.rs`: un registro nuevo se devuelve con `review_status="unreviewed"`; tras una revisión `verified` cambia; un registro retirado no aparece en listado, búsqueda, búsqueda semántica, contexto híbrido ni proyecciones a Nexus
- [ ] T028 [US3] Exponer `review_status` derivado de `knowledge_reviews` en `backend/src/models.rs` y `backend/src/services.rs`; permitir revisar a quien tenga `write` en la empresa
- [ ] T029 [US3] Implementar `POST /wikis/{wiki_id}/records/{record_id}/withdraw` en `backend/src/api.rs` y `backend/src/services.rs` usando `record_withdrawals`, y excluir retirados en `backend/src/services.rs`, `backend/src/semantic_search.rs`, `backend/src/hybrid_context.rs`, `backend/src/tech_graph.rs`, `backend/src/insight_memory.rs` y `backend/src/integrations.rs`
- [ ] T030 [US3] Mostrar la marca «Unreviewed», confirmar y retirar en `frontend/src/views/RecordView.vue` y `frontend/src/views/WikiView.vue`, tipos en `frontend/src/types.ts` y llamadas en `frontend/src/api.ts`; permitir resolver a programadores en `frontend/src/views/ConflictsView.vue`; pruebas en `frontend/src/tests/wiki.spec.ts`
- [ ] T031 [US3] Añadir a las rutas del conector en `backend/src/nexus_exchange.rs` la lista de aportes de una persona, la retirada de uno propio y la consulta y resolución de conflictos (FR-014), con pruebas en `backend/tests/nexus_contributions.rs`

### Nexus: enviar aportes

- [ ] T032 [P] [US3] Pruebas en `NEXUS: apps/agents/sipi-nexus/tests/test_rfd.py`: extrae `company_id`, `client_id`, `project_id` de líneas explícitas; devuelve `missing_fields` o `conflicting` en los demás casos
- [ ] T033 [US3] Implementar el extractor en `NEXUS: apps/agents/sipi-nexus/src/nexus/application/rfd.py` y la herramienta MCP `resolve_project` según `contracts/nexus-mcp.md`, sin guardar el texto
- [ ] T034 [US3] **Sustituida por la [especificación 013](../013-cli-user-memory/spec.md): la persona se identifica por el correo declarado.** Vincular credencial y persona (FR-008): añadir `brain_username: str = ""` a `AgentCredential` en `NEXUS: apps/agents/sipi-nexus/src/nexus/domain/entities.py`, permitir que el administrador lo asigne al registrar un agente `cli`, y denegar aportes si está vacío; pruebas en `NEXUS: apps/agents/sipi-nexus/tests/test_contribution.py`
- [ ] T035 [US3] En `NEXUS: apps/agents/sipi-nexus/src/nexus/infrastructure/brain.py` enviar a `/api/nexus-exchange/v1/contributions` con `Authorization: Bearer` del conector y los campos `person`, `kind`, `title`; `person` es el `brain_username` de la credencial, nunca la entrada de la CLI; reenviar `record_id` y `base_revision_id` al editar y devolver `conflict`; ampliar `submit_contribution` en `NEXUS: apps/agents/sipi-nexus/src/nexus/application/contribution.py` y sus pruebas en `tests/test_contribution.py`
- [ ] T036 [US3] Rechazar secretos antes de encolar o enviar, reutilizando `NEXUS: apps/agents/sipi-nexus/src/nexus/infrastructure/secrets.py`, con pruebas en `tests/test_secrets.py`
- [ ] T037 [US3] Implementar la cola en `NEXUS: apps/agents/sipi-nexus/src/nexus/infrastructure/store.py`: estado `queued`, máximo 24 h, reintento automático, permiso revalidado antes de entregar, borrado del cuerpo al entregar o vencer, aviso al programador; actualizar el contrato `specs/003-nexus-mcp-memory/contracts/brain-write.md` de Nexus
- [ ] T038 [US3] Añadir las herramientas `my_contributions`, `withdraw_contribution` y de conflictos, con pruebas en `NEXUS: apps/agents/sipi-nexus/tests/test_mcp.py`
- [ ] T039 [US3] Publicar en las instrucciones del servidor MCP de Nexus que el agente lea `docs/RFD*.md`, llame a `resolve_project` y envíe resúmenes cortos de decisiones, soluciones y reglas de negocio (nunca conversación completa ni código); añadir en `NEXUS: samples/` un ejemplo de hook de fin de sesión
- [X] T051 [US3] Añadir la herramienta MCP `memory_rules` en Nexus según `contracts/nexus-mcp.md`, sin copiar las reglas en Nexus, y pedir en las instrucciones del servidor consultarla antes de guardar; pruebas en `NEXUS: apps/agents/sipi-nexus/tests/test_mcp.py`

**Checkpoint**: dos CLI alimentan la misma memoria. Fin de la primera entrega.

## Phase 6: User Story 4 - Reutilizar procesos entre empresas (P2)

**Goal**: un proceso de un dominio llega a otra empresa solo con aprobación y sin datos de origen.

**Independent Test**: proponer desde la empresa A, aprobar para B, y comprobar que en B no aparece ningún dato de A.

- [ ] T040 [US4] Crear `backend/migrations/postgres/0011_reusable_processes.sql` con `reusable_processes(id, title, body_markdown, origin_agent_id, target_wiki_id, target_company_id, proposed_by, proposed_at, status, decided_by, decided_at, result_record_id)` y `status` en `proposed`, `approved`, `rejected`, `revoked`; actualizar `backend/src/db.rs`
- [ ] T041 [P] [US4] Pruebas en `backend/tests/reusable_processes.rs`: solo un usuario activo en `company_permission_managers` (rol global) decide; sin aprobar no es visible; aprobar crea un registro en el destino; las lecturas del destino no exponen agente ni empresa de origen; el nombre o identificador de la empresa de origen en el texto hace rechazar la propuesta; revocar retira el registro
- [ ] T042 [US4] Implementar proponer, listar, decidir y revocar en `backend/src/services.rs` y sus rutas en `backend/src/api.rs`, cumpliendo T041
- [ ] T043 [US4] Crear `frontend/src/views/ReusableProcessesView.vue` mostrando el contenido exacto a aprobar, con ruta en `frontend/src/App.vue` y prueba en `frontend/src/tests/reusable-processes.spec.ts`

## Phase 7: User Story 5 - Grupos de contexto (P3)

> Reemplazada por la [spec 011](../011-sector-classification/tasks.md): T044–T046 no se implementan.

**Goal**: ver el conocimiento agrupado por afinidad.

**Independent Test**: registros de dos temas distintos aparecen en grupos separados.

- [ ] T044 [P] [US5] Pruebas en `backend/tests/context_clusters.rs`: dos temas separan grupos; registros sin permiso no aparecen ni afectan nombres o conteos; con semántica desactivada responde un estado explícito; no modifica datos
- [ ] T045 [US5] Implementar en `backend/src/context_clusters.rs` k-means sobre `semantic_embeddings` de los registros legibles, nombre por palabras más frecuentes de los títulos, lectura `REPEATABLE READ READ ONLY`, sin persistir; ruta `GET /wikis/{wiki_id}/context-clusters` en `backend/src/api.rs`
- [ ] T046 [US5] Crear `frontend/src/views/ContextClustersView.vue` con ruta en `frontend/src/App.vue` y prueba en `frontend/src/tests/context-clusters.spec.ts`

## Phase 8: Polish

- [ ] T047 [P] Crear `scripts/load-check.mjs`: 20 usuarios concurrentes consultando, informar p95 (objetivo < 3 s)
- [ ] T048 Ejecutar todos los escenarios de `quickstart.md` en un servidor de prueba y registrar resultados reales y pendientes en `specs/010-company-server-shared-memory/evidence.md`
- [ ] T049 [P] Actualizar `AGENTS.md` y `specs/README.md` con las reglas y el estado de la feature 010

## Dependencies

```text
Setup → US1 (MVP) → US2 → US3 (Brain: T016–T031, T050 → Nexus: T032–T039, T051)
        Foundational (T003–T004) → US3, US4
US3 → US4
US5 depende solo de Foundational y de la búsqueda semántica activa
Polish al final
```

US1 no necesita la fase Foundational.

## Parallel Opportunities

| Historia | En paralelo |
|---|---|
| US1 | T005, T007, T009, T010 |
| US2 | T013 |
| US3 | T016, T017, T023, T025, T027, T032 (Nexus es otro repositorio) |
| US4 | T041 |
| US5 | T044 |

## Implementation Strategy

1. **MVP**: T001–T002 y US1 (T005–T012). Validar desde otro equipo antes de seguir.
2. **Primera entrega**: Foundational, US2 y US3. Aquí el producto ya es memoria compartida.
3. **Después**: US4 y, por último, US5.

Commit por tarea o grupo lógico, con mensajes convencionales.
