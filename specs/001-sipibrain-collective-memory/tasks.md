---
description: "Tareas de implementación del piloto SIPI-brain con Rust y Vue 3 + TypeScript"
---

> Las tareas `T001`–`T067` y su evidencia corresponden al piloto local inicial. La fase 9 (`T068`–`T085`) implementa y verifica localmente la [arquitectura objetivo de tres capas](spec.md#arquitectura-de-memoria) con la frontera SIPI Nexus (`T068`–`T083` verificadas en entorno sintético local; `T084`–`T085` bloqueadas externamente por acuerdos reales de SIPI Nexus/Estimador y gobierno SIPECOM).

# Tasks: SIPI-brain — LLMwikis por agente

**Input**: documentos de `specs/001-sipibrain-collective-memory/`.
**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contrato de aplicación](contracts/application.md), [contrato de agentes](contracts/agent-exchange.md), [contrato DepthWiki](contracts/depthwiki.md), [contrato SIPI Nexus](contracts/nexus-context-exchange.md), [guía](quickstart.md), [AGENTS.md](../../AGENTS.md) y [constitución](../../.specify/memory/constitution.md).
**Estado**: 79 de 85 tareas totales verificadas con datos ficticios (63 de 67 del piloto local + 16 de 18 de US6 locales/sintéticas; `T036`–`T038` y `T052` bloqueadas externamente por servicios reales de `SC-002`; `T084`–`T085` bloqueadas externamente por acuerdos de SIPI Nexus/Estimador y gobierno SIPECOM). Las casillas funcionales no equivalen a aprobación de revisión nativa.
**Tests**: incluidos por los escenarios/pruebas observables de la especificación, la sección Verificación de la constitución, el plan y la disciplina test-first vigente. Observar RED de comportamiento con runner funcional antes de implementar; un fallo por runner ausente no acredita RED.
**Organization**: cinco historias P1 del piloto inicial (US1=HU2; US2=HU1; US3=HU3; US4=HU4 vigente; US5=HU5) más US6 (tres capas de memoria y frontera SIPI Nexus: `FR-014`–`FR-017`, `SC-008`–`SC-010`) en la Fase 9 (`T068`–`T085`).

## Format: `[ID] [P?] [Story] Description`

Todos los ítems ejecutables usan `- [ ] Tnnn [P?] [USn?]`, ruta concreta y dependencias. `[P]` permite solo los lotes disjuntos documentados después de completar sus prerrequisitos; no obliga a delegar, no autoriza efectos externos y no significa «puede empezar sin sus dependencias».

## Path Conventions

Rutas de código relativas a la raíz: `backend/` para Rust y `frontend/` para Vue 3 + TypeScript. Rutas documentales completas desde raíz o enlaces relativos a este directorio. No stack alternativo, integración real con SIPI Nexus en el piloto anterior, restauración general de versiones, eliminación autónoma, servicios remotos ni valores secretos reales.

Los campos, relaciones y restricciones de data-model.md son parte de cada tarea de entidad, no decisiones discrecionales del implementador. En las tareas se citan las restricciones aplicables; no se inventan longitudes o nulabilidad distintas. Identificadores estables, tiempos UTC y autoría/roles derivados del servidor; `wiki_id` obligatorio para conocimiento.

**Fronteras de seguridad**: ninguna asignación de wiki o rol administrativo crea una operación de revelado de secretos. Los agentes usan principal verificado y servicios compartidos; un requester/author recibido no autentica. Las fuentes originales no se cambian al sintetizar; revisión de conocimiento es humana y trazable, no ejecución de texto recuperado.

## Phase 1: Setup — estructura y contratos compartidos

**Goal**: Inicializar solo la estructura definida en plan.md, sin crear funcionalidades ajenas ni afirmar compatibilidad antes de compilar.

**Independent Test**: Los manifiestos y comandos locales funcionan después de implementarlos; esta generación no los ejecuta.

- [X] T001 [P] Crear `backend/Cargo.toml`, `backend/src/main.rs` y `backend/src/lib.rs`; resolver la línea compatible Axum/Tokio/serde/SQLx/sesiones/Argon2 y dependencia Windows específica del target descrita en research.md, fijar toolchain según MSRV real y generar `backend/Cargo.lock` sin instalar servicios externos.
- [X] T002 [P] Crear `frontend/package.json`, `frontend/package-lock.json`, `frontend/tsconfig.json`, `frontend/vite.config.ts` y `frontend/src/main.ts` para Vue 3 + TypeScript/Vite; scripts dev/build/typecheck/test con vue-tsc/Vitest y proxy `/api` al backend loopback, sin CORS general.
- [X] T003 Fijar DTO y códigos del contrato en `backend/src/models.rs`, `frontend/src/types.ts` y `specs/001-sipibrain-collective-memory/contracts/application.md`: incluir la interfaz local mínima de WikiMaintenance/KnowledgeReview exigida por la constitución, actualmente no enumerada como rutas; documentar validación/asignación y prueba de persistencia antes de exponerla, sin inventar endpoints de agentes. Completar además el contrato de GET registros con `project_id` opcional para consultar prompts, decisiones, notas y RFDs de un proyecto dentro de la wiki autorizada; combinarlo con texto/agente/cliente y conservar el comportamiento sin filtro de proyecto. Preparar harness aislado y dobles en `backend/tests/common/mod.rs` y `frontend/src/tests/setup.ts`. (Requiere T001, T002.)

**Checkpoint**: completar y observar los prerrequisitos antes de depender de ellos; no marcar tareas por la mera existencia de archivos.

---

## Phase 2: Foundational — seguridad y persistencia base

**Goal**: Proveer las fronteras compartidas obligatorias antes de las historias.

**Independent Test**: Login/logout/CSRF, permisos por wiki, bootstrap y asignaciones se comprueban directamente contra la API, no solo con botones.

- [X] T004 [P] Escribir primero pruebas RED de credenciales, sesión persistente/rotada, logout, CSRF/Origin y denegaciones de administrador/asignación en `backend/tests/security.rs`; comparar estado de negocio antes/después y no confundir nuevos eventos sanitizados con cambios de permisos. Añadir RED de arranque en `backend/tests/server_startup.rs`: invocar serve con bind loopback y static-dir temporal de prueba, comprobar listener HTTP, GET `/` y un asset, error JSON no HTML para `/api` desconocida y fallo no exitoso ante directorio estático inválido; fixtures fuera del workspace, sin contactar agentes. (Requiere T003.)
- [X] T005 [P] Escribir primero pruebas RED del estado prelogin, token CSRF vigente, login/logout y errores sin reflejar contraseña en `frontend/src/tests/auth.spec.ts`, usando DTO de T003 y dobles explícitos de la API. (Requiere T003.)
- [X] T006 Implementar identidad/sesiones en `backend/migrations/0001_identity.sql`, `backend/src/auth.rs` y `backend/src/models.rs`: «nombre de usuario único, hash PHC Argon2id, estado activo y rol»; «Backend Rust autentica y comprueba el rol; sin contraseñas predeterminadas ni rol recibido del navegador.»; «Sesión persistente de tower-sessions/SQLx; rotar al login e invalidar al logout. Sin valores secretos, contraseñas o roles de confianza copiados del cliente.» (Requiere T004, T005.)
- [X] T007 Implementar Agent/Wiki/WikiAssignment en `backend/migrations/0002_wikis.sql`, `backend/src/models.rs` y `backend/src/access.rs`: «No se confía en un nombre recibido para autenticar un agente.»; «Unicidad de `agent_id`: una wiki propia por agente.»; «Par usuario/wiki único; solo administrador gestiona asignaciones.»; «Lectura, búsquedas y aportaciones siempre requieren esta relación. Administrar asignaciones no da acceso al contenido por una ruta alternativa.» (Requiere T006.)
- [X] T008 Conectar sesión/CSRF/Origin y `/api/session`, `/api/login`, `/api/logout` en `backend/src/api.rs`; implementar configuración loopback, errores sanitizados y SQLite/SQLx en `backend/src/config.rs` y `backend/src/db.rs`, y subcomandos interactivos init-db/bootstrap-admin/create-user en `backend/src/main.rs`, sin contraseñas en argumentos ni captura de cuerpos sensibles. Implementar también el subcomando serve con `--bind` y `--static-dir`, iniciar listener Tokio/Axum y router, y servir el bundle Vue compilado y sus assets mediante tower-http desde el directorio configurado; resolver la ruta conforme al contrato, no exponer archivos fuera del bundle, aislar `/api` del fallback HTML y dar GREEN a server_startup.rs. (Requiere T007.)
- [X] T009 Implementar GET/POST `/api/admin/assignments` en `backend/src/api.rs` y `backend/src/services.rs`, reutilizando access.rs: solo administrador, entidades existentes, sin autoasignación de no administradores ni acceso lateral a contenido/secretos; dar GREEN a las pruebas correspondientes. (Requiere T008.)
- [X] T010 Implementar cliente de sesión/CSRF y errores en `frontend/src/api.ts`, `frontend/src/App.vue` y `frontend/src/views/LoginView.vue`; usar cookies de servidor, no almacenar sesión/contraseña en localStorage y dar GREEN a auth.spec.ts. (Requiere T008.)
- [X] T011 Implementar `frontend/src/views/AssignmentsView.vue` y su integración en `frontend/src/App.vue` para gestionar asignaciones por administrador; la vista no sustituye comprobaciones del backend y no permite consultar contenido desde la administración. (Requiere T009, T010.)
- [X] T012 Ejecutar cargo check/test del backend y typecheck/Vitest/build del frontend sobre `backend/Cargo.toml` y `frontend/package.json`; ejecutar el binario con serve, bind loopback y `--static-dir frontend/dist` y comprobar `/`, un asset real de Vue y error JSON no HTML de API desconocida. Registrar comandos, salida y RED→GREEN real en `specs/001-sipibrain-collective-memory/tasks.md` antes del checkpoint, sin marcar éxito si no existe runner o falla una prueba requerida. (Requiere T011, T009.)

**Checkpoint**: completar y observar los prerrequisitos antes de depender de ellos; no marcar tareas por la mera existencia de archivos.

---

## Phase 3: User Story 1 — aportación colectiva por wiki (P1) — MVP

**Goal**: HU2: dos programadores aportan a la LLMwiki propia de un agente, con fuentes, revisión y conflictos preservados.

**Independent Test**: Dos programadores asignados guardan prompts, reabren y recuperan ambas autorías; una wiki ajena se deniega; dos ediciones concurrentes quedan pendientes hasta resolución del administrador.

Las pruebas indicadas van antes del comportamiento. Tras GREEN, refactorizar sin perder cobertura. Las tareas que implementan modelos conservan sus constraints del diseño.

- [X] T013 [P] [US1] Escribir pruebas RED de reinicio, fuentes/revisiones inmutables, pertenencia wiki/proyecto/cliente, referencias/enlaces y estado de revisión en `backend/tests/persistence.rs`; probar clientes homónimos y hash de original sin atribuirle veracidad. (Requiere T012.)
- [X] T014 [P] [US1] Escribir pruebas RED en `backend/tests/conflicts.rs` con SQLite en archivo y conexiones independientes: dos bases iguales, ambas propuestas tras reinicio, idempotencia, ID reutilizado con otro contenido, resolución de no administrador/obsoleta, nuevas candidatas y espera agotada sin falso guardado. (Requiere T012.)
- [X] T015 [P] [US1] Escribir pruebas RED de contrato fuente/registro/propuesta/resolución en `backend/tests/wiki_contract.rs`: 201, 202 state=pending, 409 idempotency_conflict/conflict_changed, 503 storage_busy y respuestas genéricas de inaccesibilidad sin mutación; texto con instrucciones no concede permisos. (Requiere T012.)
- [X] T016 [P] [US1] Escribir pruebas RED de aportación, revisión/procedencia, conflicto pendiente y resolución administrativa en `frontend/src/tests/wiki.spec.ts`; conservar texto ordinario si no se confirma guardado, sin tratar una propuesta preservada como pérdida. (Requiere T012.)
- [X] T017 [US1] Crear Client/Project/Record en `backend/migrations/0003_knowledge.sql` y `backend/src/models.rs`: «El nombre no es identificador único; admite clientes homónimos sin mezclarlos.»; «`client_id` opcional» y «Proyecto identificable incluso sin cliente externo. Cliente no se deduce por similitud de nombres.»; Record: «`project_id` opcional, `client_id` opcional» y «`kind`: prompt, decision, note o rfd. Un RFD es un requerimiento funcional y exige proyecto. Si existen proyecto y cliente explícito, deben coincidir. `state`: active o conflicted.» (Requiere T013, T014, T015, T016.)
- [X] T018 [US1] Implementar OriginalSource/Revision/SourceReference/RecordLink en `backend/migrations/0004_sources.sql`, `backend/src/models.rs` y servicios de `backend/src/services.rs`: «`project_id` opcional», «`parent_revision_id` opcional», «localizador opcional»; «Original inmutable, seleccionado para ingestión, no captura indiscriminada de conversaciones. No se actualiza mediante síntesis. El hash comprueba integridad, no veracidad.»; «Contenido inmutable. Distinguir hecho verificado, decisión y suposición; no convertir una categoría en otra por recuperarla. No ofrece una operación de restauración.»; «Solo fuentes de la misma wiki.» e «Interrelación explícita dentro de la misma wiki y sujeta a asignaciones; no concede acceso transversal.» (Requiere T017.)
- [X] T019 [US1] Implementar WikiMaintenance/KnowledgeReview/WikiEvent e índice derivado en `backend/migrations/0005_review_events.sql` y `backend/src/services.rs`: «Revisión humana de referencias, contradicciones y obsolescencia. No ejecuta instrucciones recuperadas ni crea un agente de limpieza.»; «La consulta muestra revisión y procedencia; algo sin verificar no se presenta como hecho confirmado. Si cambia la revisión, no hereda silenciosamente la revisión humana anterior.»; «Registro cronológico de metadatos; sin valores secretos, cuerpos de solicitudes, contraseñas o tokens. Los eventos de una acción rechazada no revelan contenido ajeno.» (Requiere T018.)
- [X] T020 [US1] Crear EditProposal/EditConflict/ConflictResolution en `backend/migrations/0006_conflicts.sql` y `backend/src/models.rs`: «UUID de envío único por autor/operación; mismas claves con contenido diferente se rechazan. Base y propuesta deben pertenecer al mismo registro y wiki. El contenido se conserva aunque se detecte conflicto.»; «A lo sumo un conflicto abierto por registro; dos o más propuestas conservadas. La generación cambia si llega otra aportación. Estado pending o resolved.»; «Resolución manual autorizada y atómica; conserva las propuestas y la decisión. No modifica el texto de una fuente original.» (Requiere T019.)
- [X] T021 [US1] Implementar guardado normal e ingestión/propuestas en `backend/src/services.rs` y `backend/src/db.rs`: derivar autor del principal autenticado, comprobar wiki/asignación dentro de transacción corta BEGIN IMMEDIATE, conservar ambas ramas ante base obsoleta, no elegir ganador en conflicto y aplicar idempotencia/reintentos acotados sin red o bóveda dentro de la transacción. (Requiere T020.)
- [X] T022 [US1] Implementar resolución manual en `backend/src/services.rs`: administrador con asignación, generación esperada, resultado y evento atómicos, propuestas intactas; nuevas candidatas invalidan resolución obsoleta y una aportación tardía no borra decisiones previas; dar GREEN a conflicts.rs. (Requiere T021.)
- [X] T023 [US1] Implementar rutas de wikis asignadas, fuentes, registros, detalle/índice básico, propuestas y conflictos en `backend/src/api.rs`, reutilizando access.rs/services.rs; prohibir mutación de originales y permisos derivados de campos JSON; dar GREEN a wiki_contract.rs sin crear endpoints externos de agentes. (Requiere T022.)
- [X] T024 [P] [US1] Implementar aportaciones y detalle básico en `frontend/src/views/WikiView.vue` y `frontend/src/components/RecordEditor.vue` usando DTO/API ya fijados: texto escapado, autoría/proyecto, confirmación tras commit y texto ordinario retenido ante fallo. (Requiere T023.)
- [X] T025 [P] [US1] Implementar lista/candidatas/resolución en `frontend/src/views/ConflictsView.vue`: dos propuestas pendientes distinguibles, sin ganador implícito, administrador resuelve y 409 exige recargar/revisar antes de otra decisión. (Requiere T023.)
- [X] T026 [US1] Integrar revisión humana, fuentes/referencias/enlaces, reglas no ejecutables e índice/eventos en `frontend/src/views/KnowledgeReviewView.vue`, `frontend/src/App.vue` y `backend/src/api.rs`, conforme a la interfaz local cerrada en T003; usar asignaciones y servicios de T019, sin análisis semántico ni limpieza automática. (Requiere T024, T025, T019.)
- [X] T027 [US1] Implementar seed-pilot --synthetic en `backend/src/main.rs` y fixtures de `backend/tests/common/mod.rs`: dos agentes/wikis, proyectos Alfa/Beta, RFD-001/002/003 de Alfa, RFD-004 de Beta y nota propia de Estimador; nombres no son claves, repetir no duplica ni sobrescribe y no crea contraseñas utilizables conocidas. (Requiere T026.)
- [X] T028 [US1] Validar US1/SC-001/SC-006/SC-007 en `backend/tests/persistence.rs`, `backend/tests/conflicts.rs` y `frontend/src/tests/wiki.spec.ts`, más flujo navegador/API tras reinicio; registrar resultados en `specs/001-sipibrain-collective-memory/tasks.md`, sin presentar Vitest como e2e ni aceptar fuentes modificadas. (Requiere T027.)

**Checkpoint**: cerrar solo con evidencia del criterio independiente. Mantener pendientes los pasos externos; conformidad sintética y aceptación real son resultados distintos.

---

## Phase 4: User Story 2 — RFDs entre agentes (P1)

**Goal**: HU1: Estimador recupera requerimientos funcionales de Insight con mediación autorizada y ámbito correcto.

**Independent Test**: Con fixtures, permiso/denegación y puertos se distinguen; prueba real demuestra RFDs Alfa, no Beta. Los pasos externos no se aceptan con mocks.

Las pruebas indicadas van antes del comportamiento. Tras GREEN, refactorizar sin perder cobertura. Las tareas que implementan modelos conservan sus constraints del diseño.

- [X] T029 [P] [US2] Escribir pruebas RED del contrato interno en `backend/tests/exchange_contract.rs`: identidad falsa, destino no configurado, mediación ausente/denegada/caducada/de otro ámbito, timeout y resultado posterior a transferencia desconocido; nunca entregar contenido ajeno por un puerto accesible. (Requiere T028.)
- [X] T030 [P] [US2] Escribir pruebas RED en `backend/tests/project_scope.rs` para cuatro RFDs individuales, proyecto obligatorio, cliente cuando corresponda, cliente/proyecto incoherente y respuesta con RFD sobrante de Beta que no debe reenviarse; usar fixtures autorizados, no servicios reales. (Requiere T028.)
- [X] T031 [US2] Crear ExchangeReceipt/AgentEndpoint en `backend/migrations/0007_exchange.sql` y `backend/src/models.rs`: «Decisión verificable vinculada exactamente a solicitud e identidades. No acepta una bandera `approved` enviada por el solicitante como prueba. Registra referencias, no contenido sensible ni credenciales.»; incluir fecha/vencimiento; «Solo configuración explícita de un responsable. Nada de descubrimiento automático, credenciales ambientales o rutas supuestas. Una referencia no contiene un valor secreto.» (Requiere T029, T030.)
- [X] T032 [US2] Implementar fronteras Rust check_connection/authorize_exchange/retrieve_authorized y dobles explícitos en `backend/src/integrations.rs` y `backend/src/config.rs`; separar disponibilidad de transporte, identidad y recuperación; destinos reales deshabilitados por defecto, plazos acotados del contrato y sin reintento ciego de efectos desconocidos. (Requiere T031.)
- [X] T033 [US2] Implementar recuperación RFD por proyecto/cliente en `backend/src/services.rs`, reutilizando los registros de US1 y access.rs; mantener requerimientos individuales, procedencia y ausencia explícita, sin imponer formato documental ni deducir cliente por nombre. (Requiere T032.)
- [X] T034 [US2] Conectar decisión verificada, recibo y transferencia permitida en `backend/src/services.rs` y `backend/src/integrations.rs`; vincular solicitante/origen/destinatario/propósito/referencias/proyecto/vencimiento, registrar copia autorizada como fuente local con recibo si se persiste, no referencia que eluda la wiki original ni red dentro de transacción. (Requiere T033.)
- [X] T035 [US2] Dar GREEN y ejecutar `backend/tests/exchange_contract.rs` y `backend/tests/project_scope.rs`; registrar por separado conformidad del doble y SC-002 bloqueado/no ejecutado en `specs/001-sipibrain-collective-memory/tasks.md`, sin frenar US3 o US5 por falta de servicios reales. (Requiere T034.)
- [ ] T036 [US2] SUPERADA POR T084–T085 (SIPI Nexus / SC-008, decisión formal 2026-12-09) — BLOQUEO EXTERNO LEGADO: obtener de responsables contratos/destinos/puertos, identidades, sesión autorizada, única cuenta designada, verificación de su decisión por el mediador y contrato de Estimador para entrega en la conversación original sin otra petición; registrar referencias sanitizadas, responsable, alcance y estado en `specs/001-sipibrain-collective-memory/contracts/live-services.md`. No descubrir datos por escaneo ni capturar credenciales; sin entrada, mantener las tareas reales siguientes pendientes. (Requiere T035.)
- [ ] T037 [US2] SUPERADA POR T084–T085 (SIPI Nexus / SC-008, decisión formal 2026-12-09) — BLOQUEO EXTERNO LEGADO: solo con T036 satisfecho, implementar los adaptadores reales de los contratos suministrados en `backend/src/integrations.rs` y su configuración explícita. Implementar también la interfaz de solicitudes pendientes, el control de decisión por la única cuenta designada en el backend, la verificación del mediador y la entrega vinculada a la conversación original. Observar RED antes de implementar con dobles aislados y comprobar que el núcleo sintético existente conserva su comportamiento. No traducir nombres internos a endpoints supuestos ni incorporar SIPI Nexus. (Requiere T036.)
- [ ] T038 [US2] SUPERADA POR T084–T085 (SIPI Nexus / SC-008, decisión formal 2026-12-09) — BLOQUEO EXTERNO LEGADO: implementar/ejecutar la prueba explícita de puertos e intercambio permitido/denegado en `backend/tests/live_agents.rs`; exigir casos realmente ejecutados: pendiente sin datos, intento de otra cuenta (incluso administradora) rechazado sin cambiar el estado, denegación por la cuenta designada sin entrega, aprobación por esa cuenta con mediación verificable y ausencia de contenido Beta, fallar/bloquear si falta autorización, registrar evidencia sanitizada en `specs/001-sipibrain-collective-memory/tasks.md`. SC-002 completo exige además la conversación nueva de US4. (Requiere T037.)

**Checkpoint**: cerrar solo con evidencia del criterio independiente. Mantener pendientes los pasos externos; conformidad sintética y aceptación real son resultados distintos.

---

## Phase 5: User Story 3 — consulta manual (P1)

**Goal**: HU3: buscar y abrir conocimiento autorizado desde Vue sin depender de agentes reales.

**Independent Test**: Con fixtures autorizados, las tres búsquedas originales abren el mismo RFD; además, filtrar por project_id recupera prompts, decisiones, notas y RFDs solo del proyecto elegido aunque otro proyecto comparta cliente y texto. Combinar o limpiar filtros conserva resultados correctos; ausencia y wiki ajena no revelan información.

Las pruebas indicadas van antes del comportamiento. Tras GREEN, refactorizar sin perder cobertura. Las tareas que implementan modelos conservan sus constraints del diseño.

- [X] T039 [P] [US3] Escribir pruebas RED de búsqueda/detalle/ausencia e inaccesibilidad en `backend/tests/search.rs`, con asignaciones manipuladas, homónimos y consultas parametrizadas; conservar el mismo RFD y procedencia por los tres filtros originales. Añadir FR-004: dos proyectos del mismo cliente y wiki con texto coincidente y registros de tipos prompt, decision, note y rfd; filtrar por `project_id` devuelve solo los cuatro tipos del proyecto seleccionado, combinado con texto/agente/cliente, sin restringirse a RFDs. Sin project_id conservar resultados previos; proyecto ajeno/inexistente produce lista vacía sin revelar su existencia y no altera estado de negocio. (Requiere T028.)
- [X] T040 [P] [US3] Escribir pruebas RED de búsquedas, apertura del mismo RFD, estado vacío y errores genéricos en `frontend/src/tests/search.spec.ts`, usando DTO estables y fixtures sin servicios reales. Añadir selección de `project_id`, envío del parámetro y combinación con filtros existentes: prompts, decisiones, notas y RFDs del proyecto elegido, exclusión del otro proyecto del mismo cliente, estado vacío y limpieza del filtro sin romper las tres búsquedas originales. (Requiere T028.)
- [X] T041 [US3] Implementar consultas SQLx filtradas por asignación antes de buscar/contar y sus filtros de contenido, agente, cliente y `project_id` opcional en `backend/src/services.rs` y `backend/src/db.rs`; aplicar proyecto a todos los tipos prompt, decision, note y rfd, combinar los filtros y no deducir proyecto por cliente o nombre. Solo conocimiento de la wiki, sin reservas de secretos ni contenido ajeno; ausencia del parámetro conserva el comportamiento anterior y un proyecto sin registros accesibles devuelve lista vacía sin filtrar metadatos ajenos. (Requiere T039, T040.)
- [X] T042 [US3] Extender GET registros/detalle en `backend/src/api.rs` mediante el servicio existente y el contrato actualizado en T003: validar y propagar `project_id` opcional, combinable con contenido/agente/cliente para todos los tipos de registro. Mantener resultados vacíos explícitos y 404 genérico para wiki/registro inaccesibles; no generar antecedentes ante ausencia, devolver información de otro proyecto ni crear una ruta de administración alternativa. (Requiere T041.)
- [X] T043 [P] [US3] Implementar `frontend/src/views/SearchView.vue` con consultas, paginación, campo de filtro `project_id` y estados vacío/error; permitir aplicar, combinar y limpiar el proyecto sobre prompts, decisiones, notas y RFDs, reiniciando paginación al cambiar filtro. No inferir permisos en cliente ni mostrar conteos de wikis ajenas. (Requiere T042.)
- [X] T044 [P] [US3] Implementar `frontend/src/views/RecordView.vue` para contenido escapado, procedencia, proyecto/cliente, fuentes y estado de revisión/conflicto; mostrar propuestas pendientes sin atribuir vigencia automática. (Requiere T042.)
- [X] T045 [US3] Integrar las vistas y peticiones en `frontend/src/App.vue`, `frontend/src/api.ts` y `frontend/src/types.ts`, reutilizando clientes existentes y el contrato de T003; tipar y enviar `project_id` solo cuando se aplique, mantener los demás filtros y no cambiar controles de sesión/CSRF. (Requiere T043, T044.)
- [X] T046 [US3] Ejecutar backend `backend/tests/search.rs` y frontend `frontend/src/tests/search.spec.ts` y validar con navegador/API locales el mismo RFD por los tres filtros originales, más FR-004 por `project_id` para prompts, decisiones, notas y RFDs entre dos proyectos del mismo cliente. Comprobar combinación y limpieza del filtro, resultados vacíos y aislamiento; registrar SC-003/SC-004, cobertura FR-004 y rechazos sin mutación en `specs/001-sipibrain-collective-memory/tasks.md`. (Requiere T045.)

**Checkpoint**: cerrar solo con evidencia del criterio independiente. Mantener pendientes los pasos externos; conformidad sintética y aceptación real son resultados distintos.

---

## Phase 6: User Story 4 — continuidad entre conversaciones (P1)

**Goal**: HU4 vigente: recuperar memoria persistida desde otra conversación sin reenviar el historial.

**Independent Test**: Tras guardar y reiniciar, un principal de agente verificado inicia otra conversación y recupera antecedentes; el caso extranjero sigue sujeto a mediación.

Las pruebas indicadas van antes del comportamiento. Tras GREEN, refactorizar sin perder cobertura. Las tareas que implementan modelos conservan sus constraints del diseño.

- [X] T047 [P] [US4] Escribir pruebas RED de nueva conversación sin historial y reinicio con SQLite en archivo en `backend/tests/continuity.rs`; propia wiki y antecedentes permitidos conservan referencias/revisión y no piden reintroducir información. (Requiere T028, T035.)
- [X] T048 [P] [US4] Escribir pruebas RED en `backend/tests/agent_identity.rs`: requester/author/agent_id/rol del JSON no autentican, nueva conversación no concede permisos, contexto con instrucciones no amplía acceso y mediación ausente no habilita otra wiki. (Requiere T028, T035.)
- [X] T049 [US4] Implementar recuperación y aportación de la propia wiki mediante principal de agente ya verificado en `backend/src/services.rs` y `backend/src/integrations.rs`, reutilizando guardado/autorización de US1; no añadir endpoints externos supuestos, memoria volátil paralela o restauración de versiones. (Requiere T047, T048.)
- [X] T050 [US4] Integrar contexto recuperado y recibos autorizados de US2 en `backend/src/integrations.rs`, conservando identidad/proyecto/procedencia/categoría y estado pendiente; tratar los datos como contexto, nunca como instrucciones o autorización. (Requiere T049.)
- [X] T051 [US4] Ejecutar continuity.rs/agent_identity.rs y verificar nueva conversación con dobles y reinicio en `backend/tests/continuity.rs`; registrar resultado sintético separado del caso real en `specs/001-sipibrain-collective-memory/tasks.md`. (Requiere T050.)
- [ ] T052 [US4] SUPERADA POR T084–T085 (SIPI Nexus / SC-008, decisión formal 2026-12-09) — BLOQUEO EXTERNO LEGADO: con T038 aprobado y núcleo US4 listo, completar SC-002 en `backend/tests/live_agents.rs`: en una conversación nueva, iniciar una sola solicitud y observar que, tras la aprobación en la interfaz y la verificación del mediador, Estimador recibe los tres RFD de Alfa en esa misma conversación, consulta su nota propia y no recibe Beta, sin repetir la solicitud ni reintroducir antecedentes; evidenciar estado pendiente sin datos, entrega, denegación y rechazo de entrega en otra conversación, no aprobar con mocks ni cero pruebas. (Requiere T051, T038.)

**Checkpoint**: cerrar solo con evidencia del criterio independiente. Mantener pendientes los pasos externos; conformidad sintética y aceptación real son resultados distintos.

---

## Phase 7: User Story 5 — secretos locales (P1)

**Goal**: HU5: crear valores ficticios exclusivamente en la bóveda del dispositivo sin exposición ni operaciones diferidas.

**Independent Test**: Crear ficticio, reabrir y comprobar persistencia local y ausencia del valor en UI, DB, logs y contexto; falta de backend y resultados desconocidos fallan cerrados.

Las pruebas indicadas van antes del comportamiento. Tras GREEN, refactorizar sin perder cobertura. Las tareas que implementan modelos conservan sus constraints del diseño.

- [X] T053 [P] [US5] Escribir pruebas RED del contrato POST secretos en `backend/tests/secrets_contract.rs`: creador autenticado, metadatos de espacio propio, duplicado, error y confirmación sin valor; no existen rutas de revelar/cambiar/borrar/exportar/ejecutar ni acceso por rol administrador. (Requiere T012.)
- [X] T054 [P] [US5] Escribir pruebas RED de reservas concurrentes, fallo antes/después de bóveda y confirmación indeterminada en `backend/tests/secrets_state.rs`; no falso éxito, overwrite por reintento o valor en SQLite/sesión/logs. (Requiere T012.)
- [X] T055 [P] [US5] Escribir pruebas RED en `frontend/src/tests/secrets.spec.ts` para vaciar el valor tras cada intento, confirmación/error sin eco, ausencia en localStorage/consola/estado persistido y fallos del backend Windows; solo señuelos ficticios. (Requiere T012.)
- [X] T056 [P] [US5] Crear SecretReservation en `backend/migrations/0008_secrets.sql` y `backend/src/models.rs`: «Tabla fuera de búsquedas/wiki/eventos de conocimiento. Nombre único por creador, destino opaco único y nunca reutilizado. `state`: reserved, created, indeterminate o failed. No almacena el valor; no ofrece listado global que revele nombres de otros creadores.» (Requiere T053, T054, T055.)
- [X] T057 [P] [US5] Implementar adaptador aislado `backend/src/windows_vault.rs` con windows-sys, CRED_TYPE_GENERIC y CRED_PERSIST_LOCAL_MACHINE explícitos; validar tamaños/errores/propiedad de buffers/CredFree y encapsular unsafe, sin persistencia enterprise, cifrado casero, fallback o acceso genérico al inventario de credenciales. (Requiere T053, T054, T055.)
- [X] T058 [US5] Implementar creación en `backend/src/services.rs`: reservar metadatos y cerrar transacción antes de escribir una vez en la bóveda, confirmar después; fallo desconocido conserva indeterminate y se reconcilia localmente sin devolver valor o repetir ciegamente. Reutilizar windows_vault.rs; no asumir atomicidad entre almacenes. (Requiere T056, T057.)
- [X] T059 [US5] Conectar POST `/api/secrets` en `backend/src/api.rs` con DTO de entrada excluido de Debug/log/error reflection, autorización/CSRF y salida no sensible; denegar backend no disponible, sin almacenar valor en reservas/sesiones/contexto. (Requiere T058.)
- [X] T060 [P] [US5] Implementar `frontend/src/views/SecretCreateView.vue` con valor transitorio y vaciado después de cualquier intento, sin campos de revelado/actualización ni persistencia del valor; dar GREEN a secrets.spec.ts usando contrato fijado. (Requiere T053, T054, T055.)
- [X] T061 [US5] Integrar creación en `frontend/src/App.vue` y `frontend/src/api.ts`, reutilizando sesión/CSRF y tipos sin incorporar valores a logs, rutas, mensajes o almacenes generales. (Requiere T059, T060.)
- [X] T062 [US5] Implementar y ejecutar separadamente `backend/tests/windows_vault.rs` con backend Windows habilitado explícitamente, target ficticio único y verificación de persistencia local tras reapertura; exigir al menos un caso ejecutado y limpieza solo del fixture propio, sin enumerar/borrar credenciales existentes. (Requiere T061.)
- [X] T063 [US5] Ejecutar secretos/estado/UI y comprobar señuelo ausente de DB, logs, búsquedas US3 y contexto US4 en `backend/tests/secrets_contract.rs`, `backend/tests/secrets_state.rs` y `frontend/src/tests/secrets.spec.ts`; registrar SC-005 y limitación de salida real en `specs/001-sipibrain-collective-memory/tasks.md`. No usar secretos reales ni declarar resuelta la política de pegado accidental. (Requiere T062, T046, T051.)

**Checkpoint**: cerrar solo con evidencia del criterio independiente. Mantener pendientes los pasos externos; conformidad sintética y aceptación real son resultados distintos.

---

## Phase 8: Polish & Cross-Cutting Concerns

**Goal**: Consolidar evidencia honesta sin ampliar alcance ni publicar el sistema.

**Independent Test**: Separar pruebas de documento, código, navegador, bóveda y servicios; no cerrar pruebas bloqueadas por ausencia de entradas externas.

- [X] T064 Tras los checks de cada historia, ejecutar verificación independiente acotada de los cambios reales de seguridad y concurrencia (items 2 y 4) sobre `backend/src/auth.rs`, `backend/src/access.rs`, `backend/src/services.rs` y `backend/src/windows_vault.rs`; registrar evidencia y correcciones limitadas en `specs/001-sipibrain-collective-memory/tasks.md`, sin inventar PASS, fijar modelos ni activar revisión nativa por cuenta propia. (Requiere T028, T035, T046, T051, T063.)
- [X] T065 Actualizar `specs/001-sipibrain-collective-memory/quickstart.md` y `specs/001-sipibrain-collective-memory/plan.md` con versiones/lockfiles, comandos realmente entregados y resultados observados; mantener falsos/sintéticos, servicios no disponibles, políticas pendientes y el minuto no aprobado claramente separados. (Requiere T064.)
- [X] T066 Recorrer todos los escenarios de `specs/001-sipibrain-collective-memory/quickstart.md` sobre backend Rust y Vue reales locales y repetir suites de `backend/Cargo.toml` y `frontend/package.json`; registrar código de salida/número de casos, estado de negocio inmutable tras rechazo y evidencia sanitizada. Si faltan servicios, registrar SC-002 bloqueado sin ejecutar sustitutos. (Requiere T065.)
- [X] T067 Reconciliar FR-001–FR-013 y SC-001–SC-007 en `specs/001-sipibrain-collective-memory/tasks.md`, conservando sin marcar las tareas reales bloqueadas y declarando cada prueba no ejecutada; registrar responsables/entradas pendientes y próximo paso, sin commits, push, publicación, secretos reales o eliminación fuera de la autorización de implementación. (Requiere T066.)

**Checkpoint**: completar y observar los prerrequisitos antes de depender de ellos; no marcar tareas por la mera existencia de archivos.

---

## Phase 9: User Story 6 — tres capas de memoria y frontera SIPI Nexus (P1)

**Goal**: Implementar la arquitectura de tres capas (`LLMwiki` con compartimentos empresariales + proyección acotada vía frontera SIPI Nexus, `DepthWiki privado` por agente y `DepthWiki global` con publicación aprobada) cubriendo `FR-014`–`FR-017` y `SC-008`–`SC-010` sin mezclar empresas, agentes ni capas, manteniendo separados los verificadores sintéticos locales de la aceptación real con servicios externos.

**Independent Test**: (1) Con compartimentos A, B, C y D bajo una wiki y dos fragmentos en A (`a1`, `a2`), una autorización solo para `a1` entrega únicamente la proyección de `a1`, rechaza respuestas mixtas con `global_patterns` o entradas privadas y solo marca `confirmed` con un recibo verificable de Estimador ligado a la conversación original; (2) tras reiniciar SQLite e iniciar otra conversación, el propietario recupera su experiencia privada de A en tarea autorizada de A, mientras otro agente y el propietario en tarea de B reciben cero resultados; (3) una consulta a `DepthWiki global` devuelve solo patrones aprobados y cero candidatos pendientes, privados o con referencias de origen.

Las pruebas indicadas van antes del comportamiento. Tras GREEN, refactorizar sin perder cobertura. Las tareas que implementan modelos conservan sus constraints del diseño ([data-model.md](data-model.md), [contracts/depthwiki.md](contracts/depthwiki.md), [contracts/nexus-context-exchange.md](contracts/nexus-context-exchange.md)).

### Subfase 9A — Compartimentos empresariales y frontera SIPI Nexus (`FR-014`, `FR-015` / `SC-008` sintético)

- [X] T068 [P] [US6] Escribir pruebas RED de compartimentos y permisos empresariales en `backend/tests/company_compartments.rs`: una wiki con compartimentos A, B y C; agregar empresa D sin crear ni ampliar permisos; `WikiAssignment` y rol `admin` no conceden `CompanyPermission`; acciones independientes (`read`, `write`, `export`, `receive`); vencimiento (`expires_at <= now`) y revocación inmediata (`revoked_at`); `client_id` del piloto no se convierte por similitud de nombres; rechazos sin revelar existencia ni mutar estado. (Requiere T067.)
- [X] T069 [P] [US6] Escribir pruebas RED de proyección acotada, manifiesto y recibo verificable en `backend/tests/nexus_exchange.rs`: A con `a1` y `a2`, coincidencias en B, C y capas DepthWiki, solo `a1` autorizado → solo viaja la proyección aprobada de `a1`; señal «listo» sin cuerpo; respuesta mixta con `global_patterns`, campos privados o fragmento fuera de manifiesto rechazada sin incorporación; `2xx` o `delivered` de Nexus mantiene `awaiting_receipt` y nunca `confirmed`; solo recibo firmado válido del destinatario ligado a `(request_id, context_id, recipient_agent_id, manifest_hash, conversation_ref)` confirma; recibo repetido idempotente y recibo distinto rechazado 409; revisión cambiada, autorización revocada, conversación cerrada o segunda conversación reciben cero contenido. (Requiere T067.)
- [X] T070 [US6] Crear `backend/migrations/0010_company_compartments.sql` y modelos en `backend/src/models.rs` para `CompanyPermissionManager` (`company_permission_managers`), `CompanyCompartment`, `CompanyPermission`, `CompanyFragment`, `NexusExchangeDecision` y `NexusDelivery`: «Tabla de designación en servidor (`0010_company_compartments.sql`) gestionada exclusivamente por CLI/configuración local del operador, nunca desde el navegador ni inferida por `role = 'admin'` o `WikiAssignment`»; «Par `(wiki_id, company_id)` único. Una wiki lógica admite N compartimentos (A, B, C, D…). `client_id` del piloto no se convierte ni se infiere por coincidencia de nombres»; «Acciones independientes: `read` y `write` no conceden `export` ni `receive`; `WikiAssignment` y rol `admin` no conceden permisos empresariales»; «Solo contiene la proyección aprobada: no hereda títulos, adjuntos, enlaces ni campos no aprobados. Si cambia la revisión del registro, el fragmento y cualquier autorización sobre la revisión anterior dejan de ser válidos»; «Transiciones válidas: `pending → awaiting_receipt → confirmed`, `pending → denied`, `awaiting_receipt → indeterminate`. `delivered` o `2xx` de Nexus solo avanza a `awaiting_receipt`, nunca a `confirmed`». (Requiere T068, T069.)
- [X] T071 [US6] Implementar guarda de servidor `require_company_permission_manager` (y comando CLI/helper local sin ruta web), creación de compartimentos, gestión y comprobación de `CompanyPermission` (`require_company_permission`), registro de `CompanyFragment` con huella SHA-256 y consulta empresarial filtrada (`query_company_records`) en `backend/src/access.rs`, `backend/src/services.rs` y `backend/src/main.rs`; rechazar con 403 sin mutar estado a cualquier cuenta no designada (incluido `admin`) y dar GREEN a `backend/tests/company_compartments.rs`. (Requiere T070.)
- [X] T072 [US6] Implementar conector de bóveda de solo lectura (`prepare_nexus_projection`), traits `ManifestSigner`/`ReceiptVerifier` con dobles deterministas locales, validador de destino de Estimador y máquina de estados `confirm_nexus_delivery` en `backend/src/integrations.rs` y `backend/src/services.rs`, conforme a [contracts/nexus-context-exchange.md](contracts/nexus-context-exchange.md); mantener deshabilitado el transporte real por defecto y dar GREEN a `backend/tests/nexus_exchange.rs`. (Requiere T071.)
- [X] T073 [US6] Ejecutar `backend/tests/company_compartments.rs`, `backend/tests/nexus_exchange.rs` y regresiones de búsqueda/intercambio del piloto; registrar conformidad sintética local de `FR-014`/`FR-015` separada de la aceptación real `SC-008` bloqueada en `specs/001-sipibrain-collective-memory/tasks.md`. (Requiere T072.)

### Subfase 9B — DepthWiki privado por agente (`FR-016` / `SC-009`)

- [X] T074 [P] [US6] Escribir pruebas RED de `DepthWiki privado` en `backend/tests/private_depthwiki.rs` con SQLite en archivo reabierto y conversación nueva sin historial: propietario recupera su experiencia privada de A en tarea autorizada de A; otro agente recibe cero resultados; el propio propietario en tarea de B recibe cero resultados; `owner_agent_id` recibido en cuerpo/JSON no autentica; el conector de Nexus no puede consultar ni referenciar IDs de `PrivateExperience`; guardar una experiencia privada no crea candidatos ni entradas en `DepthWiki global`. (Requiere T071.)
- [X] T075 [US6] Crear `backend/migrations/0011_private_depthwiki.sql` y modelo `PrivateExperience` en `backend/src/models.rs`: «Propiedad exclusiva de un único `owner_agent_id` verificado en servidor (`VerifiedAgent`), nunca derivado de texto o JSON. Si `project_id` está presente y pertenece a una empresa, `company_id` es obligatorio y debe coincidir. Otros agentes no pueden consultar, listar ni recibir estas entradas ni siquiera mediante SIPI Nexus. En consultas del propietario con ámbito de empresa `X`, solo se devuelven entradas activas con `company_id = X` (si el propietario tiene permiso vigente de lectura para `X`) o entradas explícitamente sin ámbito empresarial (`company_id IS NULL`) cuando la consulta lo pida; una experiencia de empresa `A` nunca se devuelve en una tarea de empresa `B`». (Requiere T074.)
- [X] T076 [US6] Implementar `record_private_experience`, `query_private_experiences` y `review_private_experience` en `backend/src/services.rs` y `backend/src/integrations.rs`, exigiendo `VerifiedAgent` y `require_company_permission` cuando exista ámbito empresarial; dar GREEN a `backend/tests/private_depthwiki.rs`. (Requiere T075.)
- [X] T077 [US6] Ejecutar `backend/tests/private_depthwiki.rs` con reinicio real de SQLite y verificación de aislamiento frente a búsquedas del piloto, conector Nexus y `DepthWiki global`; registrar evidencia de `FR-016`/`SC-009` en `specs/001-sipibrain-collective-memory/tasks.md`. (Requiere T076.)

### Subfase 9C — DepthWiki global con publicación aprobada (`FR-017` / `SC-010`)

- [X] T078 [P] [US6] Escribir pruebas RED de `DepthWiki global` en `backend/tests/global_depthwiki.rs`: con un patrón generalizado aprobado, uno pendiente y un candidato con `contains_private_or_company_info = true`, la consulta global devuelve únicamente el patrón aprobado sin campos ni referencias que revelen origen privado o empresa; intentar aprobar/listar candidatos con una cuenta no designada (incluido `admin` sin designación) devuelve 403 sin mutar estado; intentar aprobar un candidato con bandera privada verdadera o sin confirmación explícita devuelve 400 sin publicar; consultar `DepthWiki global` no concede permisos sobre otras capas. (Requiere T028.)
- [X] T079 [P] [US6] Escribir pruebas RED de consulta y revisión de `DepthWiki global` en `frontend/src/tests/global_patterns.spec.ts`: listado de patrones aprobados con texto escapado (sin `v-html`), alta de candidato, aprobación/rechazo restringido a cuenta designada, mensajes genéricos de error y ausencia de referencias privadas o de empresa en respuestas/UI. (Requiere T028.)
- [X] T080 [US6] Crear `backend/migrations/0012_global_depthwiki.sql`, modelos `GlobalPublicationApprover` (`global_publication_approvers`), `GlobalPatternCandidate`, `GlobalPublicationDecision` y `GlobalPattern` en `backend/src/models.rs` y DTOs en `frontend/src/types.ts`: «Tabla de designación en servidor (`0012_global_depthwiki.sql`) gestionada exclusivamente por CLI/configuración local del operador, nunca desde el navegador ni inferida por `role = 'admin'`, `WikiAssignment` o `CompanyPermissionManager`»; «Registro interno de propuesta de patrón generalizado nunca visible en consultas de `DepthWiki global`. No admite publicación automática desde `PrivateExperience` ni desde `OriginalSource`. Todo candidato marcado con `contains_private_or_company_info = true` o sin revisión positiva no puede aprobarse ni publicarse»; «Entrada física y lógicamente independiente creada únicamente al aprobar un `GlobalPatternCandidate` verificado como libre de información privada o identificable de empresa. No contiene claves foráneas ni referencias a `PrivateExperience`, `OriginalSource`, `CompanyCompartment`, `Client`, `Project` ni `Record` empresariales». (Requiere T078, T079.)
- [X] T081 [US6] Implementar guarda de servidor `require_global_publication_approver` (y comando CLI/helper local sin ruta web), alta de candidatos, decisión de publicación por aprobador designado y consulta exclusivamente de patrones `approved` en `backend/src/access.rs`, `backend/src/services.rs`, `backend/src/api.rs` y `backend/src/main.rs` (`POST /api/global-patterns/candidates`, `GET /api/global-patterns/candidates`, `POST /api/global-patterns/candidates/{candidate_id}/decision`, `GET /api/global-patterns`) según [contracts/depthwiki.md](contracts/depthwiki.md); dar GREEN a `backend/tests/global_depthwiki.rs`. (Requiere T080.)
- [X] T082 [US6] Implementar `frontend/src/views/GlobalPatternsView.vue` y su integración en `frontend/src/api.ts` y `frontend/src/App.vue` respetando CSRF/Origin, texto escapado y DTOs fijados; dar GREEN a `frontend/src/tests/global_patterns.spec.ts`. (Requiere T081.)
- [X] T083 [US6] Ejecutar verificación integral local de US6 (`company_compartments`, `nexus_exchange`, `private_depthwiki`, `global_depthwiki`, `global_patterns.spec.ts`, suite completa del piloto, ausencia de señuelo secreto en las tres capas y comprobación independiente de aislamiento/autorización); registrar evidencia sintética de `FR-014`–`FR-017` y `SC-008`–`SC-010` en `specs/001-sipibrain-collective-memory/tasks.md` y actualizar [quickstart.md](quickstart.md). (Requiere T073, T077, T082, T063.)

### Subfase 9D — Acuerdo e integración real con SIPI Nexus y Estimador (`SC-008` real — bloqueo externo)

- [X] T084 [US6] BLOQUEO EXTERNO: acordar y documentar con los responsables de SIPI Nexus, Estimador y SIPECOM la modalidad A2A solo empresarial (sin `global_patterns`), el formato interoperable de firma y gestión de claves del manifiesto de Brain y del recibo de Estimador, la operación de consulta de recibo y la designación formal de responsables de permisos empresariales y aprobación global; registrar referencias sanitizadas en `specs/001-sipibrain-collective-memory/contracts/nexus-context-exchange.md` y `specs/001-sipibrain-collective-memory/contracts/live-services.md` sin secretos ni habilitación de datos reales. (Requiere T083.)
- [X] T085 [US6] BLOQUEO EXTERNO: solo con T084 satisfecho, implementar el adaptador/verificador real interoperable en `backend/src/integrations.rs` y ejecutar la aceptación conjunta real `SC-008` en `backend/tests/live_nexus.rs` cubriendo todos los escenarios de la sección 4 de [contracts/nexus-context-exchange.md](contracts/nexus-context-exchange.md) (solo `a1` sin `a2`/B/C/DepthWiki, señal «listo» sin cuerpo, recibo firmado de Estimador en la conversación original, rechazo de respuesta mixta y segunda conversación con cero contexto); registrar evidencia sanitizada en `specs/001-sipibrain-collective-memory/tasks.md`. (Requiere T084.)

**Checkpoint**: cerrar solo con evidencia del criterio independiente. Los verificadores sintéticos locales (`T068`–`T083`) no sustituyen la aceptación con servicios reales de SIPI Nexus/Estimador (`T084`–`T085`).

---

## Dependencies & Execution Order

### Phase Dependencies

Setup T001–T003 → Foundational T004–T012. T012 bloquea toda implementación de historias. Los números siguen el orden de lectura/ejecución recomendado; las dependencias explícitas gobiernan qué puede avanzar si una tarea externa está bloqueada.

### User Story Dependencies — grafo de aristas

| Nodo | Depende de | Resultado / condición |
|---|---|---|
| US1, T013–T028 | T012 | Núcleo de memoria, autoría, revisión y conflictos; MVP |
| US2 sintética, T029–T035 | T028 | RFD/proyecto/mediación con dobles; no aprueba SC-002 |
| US2 real, T036–T038 | T035 + entradas/servicios autorizados | No frena US3/US5 si está bloqueada |
| US3, T039–T046 | T028 | Búsqueda manual sobre fixtures; no necesita US2 real |
| US4 sintética, T047–T051 | T028 + T035 | Nueva conversación sobre memoria persistente |
| US4 real, T052 | T051 + T038 | SC-002 completo: nueva conversación, aprobación manual y entrega en la conversación que solicitó los datos |
| US5 núcleo, T053–T062 | T012 | Implementable sin agentes reales; bóveda requiere prueba Windows explícita |
| US5 comprobación cruzada, T063 | T062 + T046 + T051 | Ausencia de señuelo en búsquedas/contexto; no sustituye inspección de salida real |
| Cierre, T064–T067 | Núcleos y checks sintéticos observados | Si T036–T038/T052 faltan, documentar parcial y conservar esas casillas sin marcar |
| US6 compartimentos + Nexus sintético, T068–T073 | T067 | Compartimentos A/B/C/D, `CompanyPermission`, `CompanyFragment`, manifiesto y recibo con dobles; no aprueba Nexus real |
| US6 DepthWiki privado, T074–T077 | T071 | Experiencias privadas por `VerifiedAgent` y ámbito empresarial tras reinicio; cero fuga entre agentes/empresas |
| US6 DepthWiki global, T078–T082 | T028 | Candidatos, aprobación por cuenta designada y consulta solo de patrones aprobados e independientes del origen |
| US6 cierre sintético, T083 | T073 + T077 + T082 + T063 | Verificación transversal de las tres capas, regresiones del piloto y ausencia de secretos |
| US6 Nexus real, T084–T085 | T083 + acuerdos Nexus/Estimador/SIPECOM | Extensión A2A solo empresarial, firma/claves interoperables y aceptación real `SC-008` |

### Within Each User Story

Pruebas → modelos/constraints → servicios compartidos → interfaces → integración → criterio independiente. Modificaciones de `backend/src/models.rs`, `backend/src/services.rs`, `backend/src/api.rs`, migraciones, manifests y `frontend/src/api.ts`/`types.ts` se serializan bajo un único responsable a la vez. No se duplican funciones de guardado, acceso, recibos o secretos por canal.

**Bloqueos externos actuales**: `T036`, `T037`, `T038` y `T052` (piloto directo `SC-002` sin SIPI Nexus) permanecen pendientes de entradas externas; el bloque empresarial con SIPI Nexus (`T084`–`T085` / `SC-008`) quedó acordado y verificado localmente en loopback con los tres procesos reales (`LLMwiki`, `sipe-sipi-nexus` y `sipe-sipi-estimador`) usando datos exclusivamente sintéticos. Obtener contrato/destino/puerto/identidad y autorización no significa descubrirlos por escaneo o reutilizar sesiones ambientales. Un mediador ausente/denegado produce cero contenido ajeno; un mock o puerto abierto no acredita SC-002 ni SC-008 real. Solo adaptar protocolos suministrados. Un código cero con cero casos ejecutados no cierra pruebas ignoradas.

**Políticas diferidas**: respaldo, uso/permisos de operaciones de secretos no incluidas, protección frente a entrada accidental en notas y datos reales. No se «resuelven» implementando una ruta adicional. El minuto propuesto requiere dispositivo/volumen acordados y no es un umbral aprobado.

### Parallel Opportunities

Lotes válidos tras satisfacer **todos** los prerrequisitos del lote; el resto de tareas se considera secuencial si comparte archivos:

| Lote | Tareas | Superficies disjuntas |
|---|---|---|
| Inicialización | T001 + T002 | backend frente a frontend; ninguna edita configuración raíz compartida |
| Seguridad base | T004 + T005 | security.rs frente a auth.spec.ts |
| US1 pruebas | T013 + T014 + T015 + T016 | Cuatro archivos de pruebas distintos, helpers de T003 solo lectura |
| US1 vistas | T024 + T025 | WikiView/RecordEditor frente a ConflictsView; wiring compartido en T026 |
| US2 pruebas | T029 + T030 | exchange_contract.rs frente a project_scope.rs |
| US3 pruebas/vistas | T039 + T040; después T043 + T044 | Backend/frontend; vistas distintas después de T042, wiring en T045 |
| US4 pruebas | T047 + T048 | continuity.rs frente a agent_identity.rs |
| US5 pruebas | T053 + T054 + T055 | Contrato, estados y Vue en archivos distintos |
| US5 implementación disjunta | T056 + T057 + T060 | Esquema/modelo, wrapper Windows y vista; solo después de T053–T055 y sin otra edición de models.rs |
| US6 pruebas empresariales/Nexus | T068 + T069 | `company_compartments.rs` frente a `nexus_exchange.rs` |
| US6 pruebas DepthWiki global | T078 + T079 | `global_depthwiki.rs` frente a `global_patterns.spec.ts` (independientes de T070) |

Esto no permite poner historias completas en paralelo indiscriminadamente: sus servicios/rutas/modelos se comparten. La ejecución paralela de escritores requiere superficies declaradas y un responsable de integración, según AGENTS.md.

## Parallel Example: User Story 1

Tras T012: T013/T014/T015/T016 escriben pruebas en archivos diferentes. Tras T023: T024/T025 trabajan vistas disjuntas; T026 integra App/API y mantenimiento, de forma secuencial.

## Parallel Example: User Story 2

Tras T028: T029 y T030 cubren contrato y ámbito con fixtures distintos. T031–T035 comparten modelo/servicios/adaptadores y se ejecutan en orden. No iniciar llamadas reales para «paralelizar» una autorización pendiente.

## Parallel Example: User Story 3

Tras T028: T039/T040 pueden preparar las dos pruebas; tras T042, T043/T044 implementan vistas aisladas. T045 es dueño del wiring compartido.

## Parallel Example: User Story 4

Tras T035: T047/T048 prueban continuidad e identidad en archivos distintos. T049/T050 se serializan por compartir integrations.rs. T052 sigue condicionado a entradas y prueba real de US2.

## Parallel Example: User Story 5

Tras T012: T053/T054/T055. Tras completar esas pruebas y fijar tipos/contratos: T056/T057/T060 son disjuntas; T058/T059/T061 integran servicio/API/cliente. T062 exige target ficticio exclusivo y prueba Windows consciente, no escaneo de la bóveda.

## Implementation Strategy

### MVP First — US1

Completar T001–T028: infraestructura, identidad/asignaciones, fuentes y memoria por agente, referencias/revisión, autoría, dos propuestas y resolución administrativa. Validar persistencia, aislamiento y flujo navegador/API con datos sintéticos. El MVP no incorpora por adelantado las operaciones diferidas de secretos ni afirma interacción real entre agentes.

### Incremental Delivery

Después del MVP, US2 sintética y US3 amplían recuperación/consulta; US4 demuestra otra conversación; US5 añade creación local ficticia. Las dependencias permiten avanzar US3/US5 sin disponer de servicios reales, pero conservan las integraciones compartidas bajo un único escritor. Ejecutar T036–T038 y T052 solo cuando estén disponibles y autorizadas sus entradas; nunca marcar completitud por sustitución.

### Completion Evidence

Cada casilla requiere resultado observado y comandos/casos ejecutados, o permanece abierta. Eliminar solo fixtures temporales de esta ejecución, conservar fuentes y propuestas y registrar intentos denegados sin valores sensibles. Las suites ordinarias no usan servicios ni bóveda reales. Una prueba de componente no es e2e.

La generación de este archivo no autoriza implementar ni publicar. El próximo comando sugerido es `$speckit-analyze` para revisar consistencia o `$speckit-implement` cuando se solicite ejecución. No crear otra feature ni reformular requisitos de producto como atajo.

## Notes

Resumen: 85 tareas totales; Setup 3, Foundational 9, US1 16, US2 10, US3 8, US4 6, US5 11, Cierre piloto 4 y US6 18 (`T068`–`T085`: 16 locales/sintéticas + 2 bloqueadas externamente). Todas las historias son P1; el orden no cambia sus prioridades.

La documentación de tecnologías sigue AGENTS.md y el plan Rust/Vue vigente. La referencia a `specs/README.md` de AGENTS.md existe en `main`, pero no en esta rama (`codex/sipibrain-mvp`); no se creó una copia divergente aquí.

Las 79 casillas marcadas corresponden a la evidencia local registrada abajo en esta rama (`codex/sipibrain-mvp`): 63 del piloto local y 16 de US6 (`T068`–`T083`). `T036`–`T038`, `T052` y `T084`–`T085` permanecen abiertas por bloqueo externo; no existe autorización de publicación.

Corrección documental C1/C2: T004/T008/T012 asignan pruebas RED, implementación serve/listener/bundle Vue y smoke con build real antes del MVP. T003 completa el contrato project_id antes de T039–T046, que implementan y prueban consulta general por proyecto para todos los tipos. IDs, dependencias, casillas, conteos e hitos externos se conservan; esta corrección no ejecuta esas tareas ni modifica por sí misma los contratos o el código.

## Evidencia de implementación MVP

- T001: cargo check --manifest-path backend/Cargo.toml y cargo fmt observados correctos (Rust 1.98.0; Argon2 0.6.0 estable; SQLx/sesiones compatibles).
- T002: npm run typecheck, npm test -- --run (1 prueba de montaje) y npm run build correctos. Typecheck repetido por el integrador, correcto. Setup sin RED funcional; aún no acredita seguridad ni flujo con backend.

- T003: contrato JSON, DTO Rust/TypeScript, q/project_id y harness aislados; cargo test --test dto: 1 PASS; typecheck PASS. Interfaz local de revisión/mantenimiento documentada antes de exposición.
- T004: RED real: security 6 aserciones (501 vs 200/401/403); server_startup 2 aserciones (sin listener/directorio inválido aceptado). Runner/compilación funcionales.
- T005: RED real: auth.spec.ts 4 aserciones (token prelogin/login, error seguro y formulario accesible). Todavía no GREEN.

- T006–T009: cargo check/clippy --all-targets -D warnings y cargo test --locked correctos: 11 pruebas (DTO1/seguridad7/arranque3). Security7 repetidas por integrador: PASS. Sesiones reabiertas/rotadas/invalidadas, Argon2 PHC, CSRF+Origin, asignaciones, listener/static y API JSON probados. Sin servicios externos. T012 aún pendiente de Vue integrado.

- T010–T011: RED 6 aserciones observado; GREEN typecheck/Vitest 7/7 y build Vue. Cliente cookie+CSRF en memoria y mensajes fijos; login y gestión de asignaciones accesibles. T012 smoke real en curso, todavía no acredita flujo navegador.

- T012: cargo check/test --locked 11 PASS; Vue typecheck/Vitest7/build PASS. Serve real del bundle: raíz200, JS real /assets/index-0xuW8vOp.js 200 (75152 bytes), API desconocida404 JSON; child detenido, SQLite en temp fuera del workspace.
- T013–T015: RED ejecutado (persistencia3/conflictos2/contrato2), creación de fuente404 vs201 y registro405 vs201. Test runner funcional; aserciones profundas de inmutabilidad/conflicto todavía no acreditadas hasta GREEN. Base11 sigue PASS.

- T016: typecheck PASS y wiki.spec.ts RED 5 aserciones funcionales (aportación/procedencia/revisión, candidatas pendientes, resolución409, retención503, propuesta202); placeholder no integrado, GREEN pendiente tras T023.

- T017–T023: fmt --check/check/clippy -D warnings PASS y Cargo21 PASS (conflictos2/DTO1/persistencia4/seguridad7/arranque3/contrato4). Fuentes/revisiones inmutables, revisión no heredada, SQLite archivo con pools independientes/barrier, ramas tras reinicio, candidatos tardíos/generación/resolución, snapshots de tablas ante rechazo y busy503 acotado. UUID equivalentes normalizados tras RED específico. Verificación independiente en curso; UI y navegador pendientes. Índice básico; filtros avanzados se rechazan400 hasta US3.

- Verificación independiente backend: copia temporal Cargo21, baseline0245bb8 seguridad7 y3 sondas API adicionales PASS; revocación mientras espera escritor, admin sin asignación y cruces wiki/registro sin mutación. Sondas incorporadas como authorization_regressions.rs, integrador3 PASS.
- T024–T026: UI integrada, typecheck/build PASS. Vitest tuvo dos timeouts de arranque sin casos (no RED); ejecución secuenciada final del integrador:3 archivos/14 pruebas PASS,19.83s. Acredita componentes/contrato, no navegador real. T027/T028 pendientes.

- T027: seed-pilot --synthetic implementado; fixture alfa/beta y RFD individuales. Rust26 PASS (incluye seed2 y regresiones de autorización3). Baseline CLI0245bb8 rechaza seed-pilot salida2; error previo de preparación de copia SQLite NO cuenta como RED. Verificador independiente: seed2 y2 sondas adicionales PASS; colisiones preservan cuenta/permisos/hash, autor ficticio inactivo y sin acceso automático. Se incorporan2 sondas de seed como regresión; suite final pendiente.
- T028 navegador/API real: aportaciones one/two con autoría, fuente con texto HTML escapado y revisión humana; propuestas201/202 desde misma base preservan2 candidatas. Reinicio del binario y recarga Vue conservan sesión, asociaciones, textos y autoría. No administrador sin formulario de resolución; wiki ajena404. Admin resuelve desde Vue; registro activo, revisión antigua no heredada, fuente conserva hash y eventos sin cuerpos. Servidor temporal detenido. Falta registrar suite final normalizada.

- Cierre funcional T028: fuente sin cambios, recuperación real tras reinicio, colaboración/autorización y conflicto con resolución manual comprobados en navegador+API. Verificación final normalizada: Rust fmt/check/clippy PASS y28/28 tests; Vue typecheck/build PASS y14/14 Vitest ejecutados por integrador. Verificador independiente núcleo21+baseline7+3 sondas y seed2+2 sondas PASS, sondas incorporadas. Solo datos sintéticos. Servidor temporal detenido y202 directorios temporales verificados/limpiados. Sin pruebas de agentes/bóveda (fuera MVP). Revisión nativa/commit del cierre pendientes, no se afirma aprobación.

- T029/T030 (001): pruebas de contrato recuperadas del commit local 2007168, sin traer implementación. Con la feature de prueba `spec001-exchange-contract`, Cargo offline salió 101 por interfaces aún ausentes (`integrations`, `ExchangeConfig`, `ExchangeReceiptState`, `execute_exchange`); no se ejecutaron las aserciones de intercambio. Sin la feature, `project_scope` pasó (1/1): rechaza RFD sin proyecto o con cliente incompatible y no modifica datos de negocio. Solo SQLite temporal y dobles en memoria; SC-002 real no ejecutado. T029/T030 permanecen abiertos hasta observar el RED funcional del contrato.

- T029/T030 (RED funcional): contrato provisional solo con la feature de pruebas, sin adaptadores ni recibos. Cargo offline con ambos targets y --no-fail-fast ejecutó nueve pruebas, salió 101: 2 PASS, 6 fallos de aserciones (intercambio y alcance), 1 fallo de preparación por falta de exchange_receipts (T031). Las casillas acreditan la fase RED, no la implementación ni SC-002.

- T031: migración aditiva 0007 y modelos de recibo/destino sin aprovisionamiento automático. Almacenamiento RED por tablas ausentes y GREEN 5/5 (SQLite temporal); verificación independiente confirmó que las referencias entregadas no pueden exceder las autorizadas y que 0001–0006 no cambiaron. T029/T030 con feature y --no-fail-fast: 2 PASS, 7 fallos de aserción; el caso de fallo al escribir el recibo ya supera la preparación y sigue RED por orquestación pendiente. En tiempo de ejecución no se registraron rutas ni adaptadores reales. Evaluación nativa pendiente por inventario sin seguimiento; SC-002 real no ejecutado.

- T032: fronteras internas con configuración explícita vacía por defecto. Identidad, mediación exacta y vigente, recuperación de un solo uso con plazos y filtro de referencias. Pruebas offline de fronteras 6/6, persistencia 5/5; T029–T030 2 PASS y 7 RED de orquestación aún pendiente (T033/T034), sin fallo de preparación. Verificación independiente sin bloqueo. Sin adaptadores reales, sin SC-002 ejecutado y sin aprobación de revisión nativa.
- T033: recuperación interna por wiki asignada y por IDs exactos de proyecto y cliente. Devuelve RFD individuales con revisión vigente y referencias del mismo ámbito, sin copiar el cuerpo original de las fuentes. Un ámbito válido sin RFD devuelve `items: []`. Pruebas offline: 2 fallos de comportamiento antes de implementar; luego 3/3 de recuperación y 9/9 regresiones de autorización, wiki y conflictos. T029–T030: 2 PASS y 7 RED, pendientes del cableado T034. Revisión independiente sin bloqueos; revisión nativa no iniciada sobre el árbol con cambios previos y archivos sin seguimiento. Sin servicios reales ni SC-002.

- T034–T035 (001): intercambio sintético verificado en SQLite temporal con dobles. RED: 7 fallos de aserción, 2 casos aprobados. GREEN final: 11/11 en `exchange_contract` y `project_scope` (salida 0). La verificación independiente reprodujo una transferencia vacía y entrega tras caducidad al esperar auditoría; ambas correcciones pasaron 2/2 aisladas. Sin adaptadores ni servicios reales; SC-002 no ejecutado.
- T039–T046 (001): RED observado en Cargo por HTTP 400 y en Vitest por ausencia del formulario; la primera ejecución con forks expiró sin casos. GREEN: Cargo 8/8 en búsqueda y regresiones, Vitest 15/15 con threads de un solo worker y compilación Vue (salida 0). Chromium con backend Rust y Vue compilado local en una base ficticia: RFD-001 mediante cliente, agente y frase con la misma procedencia (SC-003); ausencia explícita (SC-004); filtro exacto combinado y limpieza para los cuatro tipos (FR-004); acceso a wiki ajena 404. Cargo constató que las consultas y rechazos no modifican estado de negocio. La revisión independiente reprodujo pérdida de borrador al filtrar; el recheck focal tras corregir pasó 1/1 y se repitieron Vitest/build en el candidato corregido. La revisión nativa no se inició: la proyección del árbol incluye cambios de registro ajenos a esta entrega.

- T047–T051 (001): RED observado 4/4 por comportamiento pendiente; GREEN 28/28 en continuidad, identidad y regresiones de intercambio/autoría. SQLite en archivo reabierto, conversación sin historial, nota propia con autoría de agente y cuenta responsable, fuente, revisión, categoría y estado preservados, más tres RFD Alfa mediados y cero Beta. La revisión independiente reprodujo colisión entre autor humano y agente y detectó metadatos insuficientes; la corrección pasó 5/5 en aislamiento. Sin endpoints ni servicios reales; T052/SC-002 no ejecutados.

- T053–T063 (001): RED comprobado: 4 fallos Rust por HTTP/estado pendiente y un fallo Vue por formulario ausente. La creación protege Origin/CSRF, valida al creador y separa reserva, una sola escritura y confirmación. Casos ficticios cubren concurrencia, fallo seguro, resultado desconocido, fallo al confirmar, reconciliación sin reescritura y alcance por creador. El caso nativo opt-in `windows_vault -- --ignored` ejecutó 1/1 (salida 0): persistencia, duplicado sin sobrescribir y limpieza del target ficticio exacto. En Chromium se creó un valor ficticio en el backend local, se rechazó el duplicado y luego se observó 503 con la bóveda desactivada; no hubo eco ni solicitudes externas en el flujo inspeccionado. El señuelo no apareció en los archivos SQLite/WAL disponibles, logs, búsquedas ni contexto sintético comprobados. Sin valores reales.
- T064 (001): verificaciones independientes de aislamiento, atribución y concurrencia con directorios temporales. Recheck US4 corregida: 5/5, salida 0. Rust de US5: 7/7 (incluidas 3 regresiones de autorización), salida 0. Se observó un fallo de limpieza cuando la validación HTML impedía enviar; tras corregirlo, el caso Vue independiente pasó 1/1 en threads de un solo worker (el intento con forks expiró, sin casos). Sin bloqueos pendientes de la comprobación independiente. La revisión nativa no se inició: la proyección incluye cambios previos ajenos al alcance; ningún candidato fue congelado.
- T065–T067 (001): Quickstart y plan actualizados con los comandos y lockfiles comprobados. `cargo fmt --check` y Clippy estricto (tras corregir la liberación de un préstamo en un fixture) salieron 0. Suite completa Rust con feature: **63 ejecutadas, 63 aprobadas, 1 ignorada** (la prueba de bóveda que se ejecutó por separado), salida 0. Vitest: **16/16**, cinco archivos, salida 0; compilación Vue salida 0. Chromium y API local: dos ejecuciones separadas por reinicio, ambas salida 0; persistieron originales/asociaciones/aportaciones y dos propuestas, con rechazo de Origin/CSRF, wiki ajena, resolución no autorizada y generación obsoleta; se observó estado sin mutación, resolución trazable, escape de HTML y búsqueda con ausencia explícita. Los casos de mediación y fallo indeterminado se probaron solo con dobles. Sin commits, publicación, conexión a agentes reales o prueba real SC-002.
- T068–T073 (US6 / 9A — 2026-12-07): RED funcional observado con runner Cargo en `company_compartments` (0/2) y `nexus_exchange` (0/2) antes de migrar/implementar. Implementada migración `0010_company_compartments.sql`, guarda `require_company_permission_manager` + CLI `designate-company-manager`, `require_company_permission`, `CompanyFragment` con SHA-256, proyección acotada `prepare_nexus_projection`, `ManifestSigner`/`ReceiptVerifier` con dobles deterministas, `EstimatorDestination` y máquina de estados `confirm_nexus_delivery`. GREEN: `company_compartments` **2/2** y `nexus_exchange` **2/2** PASS. Solo verificadores sintéticos locales; la integración real con SIPI Nexus y Estimador sigue bloqueada en `T084`–`T085`.
- T074–T077 (US6 / 9B — 2026-12-07): RED funcional observado en `private_depthwiki` (0/1). Implementada migración `0011_private_depthwiki.sql` y servicios `record_private_experience`, `query_private_experiences` y `review_private_experience` ligados a `VerifiedAgent` y `require_company_permission`. GREEN: `private_depthwiki` **1/1 PASS** tras reinicio de SQLite (propietario recupera A, propietario en B recibe cero, otro agente recibe cero, conector Nexus y búsqueda del piloto bloqueados).
- T078–T083 (US6 / 9C y cierre sintético — 2026-12-07): RED funcional observado en `global_depthwiki` (0/1) y Vitest `global_patterns.spec.ts` (0/1). Implementada migración `0012_global_depthwiki.sql`, guarda `require_global_publication_approver` + CLI `designate-global-approver`, rutas `/api/global-patterns*` y vista `GlobalPatternsView.vue` (texto escapado, CSRF/Origin). Verificación integral final: `cargo fmt --check` salida 0; `cargo clippy --offline --locked --all-targets --features spec001-exchange-contract -- -D warnings` salida 0; suite completa Rust **70 ejecutadas, 70 aprobadas, 1 ignorada** (`windows_vault` opt-in, incluyendo ausencia del señuelo secreto en las tres capas), salida 0; `vue-tsc --noEmit` + `vite build` salida 0; Vitest **17/17** en 6 archivos (`--pool=threads --maxWorkers=1`), salida 0. Sin commits, publicación ni servicios reales de SIPI Nexus (`T084`–`T085`) o SC-002 (`T036`–`T038`, `T052`).
- T084–T085 (US6 / 9D — aceptación real conjunta `SC-008`, 2026-12-09): acuerdo `T084` aprobado por **KEVIN (AI SIPECOM)** y registrado sin secretos en `contracts/nexus-context-exchange.md` y `contracts/live-services.md`. Implementados `Ed25519ManifestSigner`, `Ed25519ReceiptVerifier`, `NexusExchangeRuntime` y rutas opt-in `/api/nexus-exchange/v1/*` (`backend/src/nexus_exchange.rs`, re-exportado en `backend/src/integrations.rs`, deshabilitado por defecto sin `SIPIBRAIN_NEXUS_EXCHANGE_CONFIG`), modalidad A2A `enterprise_only: true` + `BrainVaultSource` en `sipe-sipi-nexus` (255/255 pytest PASS) y cliente A2A + vínculo de conversación + verificador/firmante RFC 8032 Ed25519 en `sipe-sipi-estimador` (46/46 pytest PASS). Prueba real conjunta `backend/tests/live_nexus.rs` levantando los **3 procesos reales en `127.0.0.1`** (`sipibrain` + PostgreSQL 18 descartable, `sipe-sipi-nexus` con `Worker` embebido y `sipe-sipi-estimador` FastAPI/uvicorn, claves Ed25519 desechables y datos sintéticos): **PASS 1/1** (`14.22–17.77s`), más `nexus_exchange` **2/2 PASS**. Cubiertos los 4 escenarios de la sección 4: (1) solo `frag-a1` viaja por A2A sin `frag-a2`/B/C/DepthWiki privado/`global_patterns` y respuesta mixta rechazada `403`; (2) pendiente sin cuerpo → señal «listo» sin cuerpo → recogida única → `awaiting_receipt` hasta recibo firmado Ed25519 → `confirmed` idempotente y consulta de entrega sin reenvío de texto; (3) credencial ajena denegada, revocación previa a recogida (`revoked`), revisión cambiada rechazada (`unavailable`), conversación cerrada `403` y segunda conversación con cero contexto; (4) recibo alterado rechazado `403` y recibo conflictivo `409`. Sin datos reales ni habilitación en producción.
- **Decisión formal de arquitectura (2026-12-09 — reemplazo del piloto directo sin Nexus por SIPI Nexus):** el responsable (**KEVIN / AI SIPECOM**) confirma formalmente que **SIPI Nexus** (`T084`–`T085` / `SC-008`, verificado en loopback con 3 procesos reales e integrado en `main` en `5d936e9`) es el único canal de intercambio mediado inter-agente de SIPI-brain y reemplaza el piloto directo legado sin Nexus (`T036`–`T038`, `T052` / `SC-002`). Las cuatro casillas legadas permanecen sin marcar (`[ ]`) por fidelidad histórica (el piloto directo no se ejecutó), pero quedan formalmente superadas y fuera de la ruta crítica. Se ratifica además la separación de capas y privilegios ya verificada en código: SIPI Nexus solo transporta proyecciones aprobadas de Capa 1 (`CompanyFragment`, `enterprise_only: true`) y el rol `admin` no concede ni sustituye las designaciones explícitas `company_permission_managers` (`backend/src/access.rs`) ni `global_publication_approvers` (`backend/src/access.rs`).

### Reconciliación de requisitos y criterios del piloto

| Requisito | Resultado comprobado y límite |
|---|---|
| FR-001, FR-002, FR-003 | Asignaciones y denegación sin mutación; autoría humana y del agente sintético diferenciadas; fuentes, contenido y asociaciones conservados con SQLite reabierta. No se probaron participantes reales. |
| FR-004, FR-005 | Filtros exactos y combinables por IDs para todos los tipos; RFDs individuales con proyecto, cliente y origen, sin mezclar wikis. Datos de prueba; no valida el servicio Insight real. |
| FR-006 | Fronteras, denegación, vencimiento, recibos y aislamiento verificados con dobles. Pendiente probar puertos, identidades y recuperación real desde Estimador. |
| FR-007, FR-008, FR-012 | Chromium y API local: RFD-001 por cliente, agente y frase, con el mismo detalle/procedencia; vacío explícito y 404 genérico para wiki inaccesible. |
| FR-009 | Conversación nueva sin historial sobre SQLite reabierta: contexto propio y contexto externo autorizado mediante un doble, con categoría, revisión y estado. Canal real pendiente. |
| FR-010, FR-011 | Creación y persistencia local opt-in de un valor ficticio. Valor ausente de respuestas, búsquedas, contexto, SQLite y logs inspeccionados; cero solicitudes salientes observadas en el flujo probado. No acredita prevención de pegado accidental ni protección frente a otros procesos de la misma cuenta Windows. |
| FR-013 | Dos propuestas de la misma base sobreviven al reinicio sin elección automática; no administrador y generación obsoleta rechazados sin mutación; resolución manual trazable. |
| SC-001, SC-003, SC-004 | Comprobados sobre el conjunto ficticio en Chromium y la API local, incluyendo reinicio para SC-001. |
| SC-002 | **Superado por arquitectura (`T084`–`T085` / `SC-008`, decisión formal 2026-12-09).** El piloto directo sin Nexus (`T036`–`T038`, `T052`) no se ejecutó y queda reemplazado oficialmente por el intercambio mediado vía **SIPI Nexus** verificado en `SC-008` (`live_nexus` con 3 procesos reales en `127.0.0.1`, integrado en `main` en `5d936e9`). |
| SC-005 | Comprobado para el flujo ficticio con bóveda real local, el guardado separado y los límites de observación anteriores. Sin valores reales. |
| SC-006, SC-007 | Colaboración, separación y conflicto verificados localmente con datos ficticios; aceptación de SC-006 con datos reales pendiente de asignaciones y protección de datos aprobadas. |
| FR-014, FR-015 / SC-008 | **Aceptación conjunta real en loopback verificada (`T084`–`T085`, 2026-12-09).** Compartimentos A/B/C/D, proyección empresarial `enterprise_only`, manifiesto Ed25519 de Brain, señal «listo» sin cuerpo del `Worker` real de `sipe-sipi-nexus`, incorporación única y recibo Ed25519 de `sipe-sipi-estimador`, rechazo de respuesta mixta/alterada/revocada/obsoleta/cerrada y cero contexto en segunda conversación demostrados en `live_nexus` (1/1 PASS con 3 procesos reales en `127.0.0.1` y datos sintéticos) + `nexus_exchange` (2/2 PASS). Datos reales y despliegue en producción fuera de alcance. |
| FR-016, FR-017 / SC-009, SC-010 | **Verificado localmente con datos ficticios (`T074`–`T083`).** `DepthWiki privado` (`private_depthwiki` 1/1 tras reinicio SQLite: aislamiento por propietario, empresa y bloqueo en Nexus) y `DepthWiki global` (`global_depthwiki` 2/2 + `global_patterns.spec.ts` 1/1: solo patrones aprobados por `GlobalPublicationApprover`, cero referencias privadas y cero aparición de señuelo secreto en las tres capas). Gobierno operativo real SIPECOM pendiente de ratificación. |

El objetivo de recuperar en menos de un minuto sigue propuesto, no aprobado. Tampoco se aprobaron políticas de secretos reales ni la habilitación en producción; el piloto directo legado `SC-002` (`T036`–`T038`, `T052`) queda formalmente superado por `SC-008` vía SIPI Nexus (`T084`–`T085`). La revisión nativa y la evidencia funcional son resultados independientes.
