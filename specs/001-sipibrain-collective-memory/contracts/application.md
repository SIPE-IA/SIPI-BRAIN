# Application Contract: API Rust e interfaz Vue 3 + TypeScript

Contrato HTTP/JSON del piloto implementado en `backend/src/api.rs` y consumido por Vue 3 + TypeScript conforme a [AGENTS.md](../../../AGENTS.md) (los apartados marcados como «propuesta» siguen pendientes de implementación). Las rutas `/api` son de SIPI-brain, **no endpoints existentes de Insight o Estimador**. Sus adaptadores se definen en [agent-exchange.md](agent-exchange.md).

## Frontera web y autenticación

- Backend Rust/Axum ligado a loopback; sirve la API y el bundle Vue compilado bajo el mismo origen. Desarrollo: Vite usa proxy `/api` al backend configurado. No CORS general ni exposición en LAN; acceso remoto requiere otra autorización.
- Usuarios persistidos con hash Argon2id/PHC de la biblioteca y salt seguro. Administrador inicial y usuarios de prueba se crean por comando interactivo, sin contraseña predeterminada ni password en argumentos.
- Sesiones tower-sessions persistidas mediante SQLx/SQLite, sin valores del almacén de secretos. Rotar ID al login y eliminar sesión al logout. Cookies HttpOnly, host-only, SameSite y expiración explícitos; Secure para HTTPS. La excepción HTTP local es solo de desarrollo sintético, no un ajuste para publicar datos reales.
- Token CSRF aleatorio ligado a sesión y validación de Origin exacto para mutaciones, incluido login/logout. Un GET de sesión puede iniciar el estado preautenticado y entregar un token CSRF; después del login se rota la sesión y se obtiene el token vigente. No construir algoritmos de sesión o hashing propios.
- Autenticación, rol y WikiAssignment se validan en el backend en toda operación. El frontend no envía un rol confiable y sus controles de navegación no otorgan permisos.
- Administrar asignaciones no permite leer contenido fuera de las wikis asignadas. Las llamadas de agentes requieren identidad verificada por un adaptador autorizado, nunca el nombre recibido en JSON como autenticación. Sin ese canal, el adaptador real está deshabilitado.
- No telemetría externa ni registro de cuerpos sensibles. Vue muestra texto escapado; no `v-html` para conocimiento arbitrario. Sesiones y valores secretos no se guardan en localStorage.

## Operaciones implementadas

JSON tipado mediante serde en la API y DTO TypeScript en el cliente. El navegador envía la cookie y el encabezado CSRF en mutaciones. La lógica de acceso, guardado y resolución se reutiliza en servicios Rust; no se duplica entre UI y agentes.

| Operación | Entrada | Autorización | Resultado |
|---|---|---|---|
| `GET /api/session` | Cookie de sesión | Estado propio, incluso prelogin | Usuario actual o null y token CSRF; sin valores secretos |
| `POST /api/login`, `POST /api/logout` | Credenciales o sesión, CSRF y Origin | Usuario activo / sesión válida | Login con rotación o logout con invalidación; fallo genérico sin eco de contraseña |
| `GET /api/wikis` | Sesión | Autenticado | Solo wikis asignadas, sin títulos/conteos de wikis ajenas |
| `GET /api/wikis/{wiki_id}/records` | `q`, `agent_id`, `client_id`, `project_id` opcionales; `offset`, `limit` | Asignación antes de consultar | Índice de todos los tipos; filtros combinables y ausencia explícita. Sin `project_id` conserva el ámbito anterior; un proyecto sin registros accesibles no revela su existencia |
| `GET /api/wikis/{wiki_id}/records/{record_id}` | Identificadores | Asignación y pertenencia record/wiki | Contenido, proyecto/cliente, origen, referencias, revisión y estado |
| `POST /api/wikis/{wiki_id}/sources` | Fuente seleccionada y contexto | Asignación | Fuente original inmutable; no actualización encubierta de fuente ajena |
| `POST /api/wikis/{wiki_id}/records` | Tipo, título, contenido, proyecto, referencias y submission_id | Asignación | Registro; RFD exige proyecto, no plantilla documental arbitraria |
| `POST /api/wikis/{wiki_id}/records/{record_id}/proposals` | Base, submission_id y propuesta | Asignación al guardar | Guardado normal o propuesta conservada en conflicto |
| `GET /api/wikis/{wiki_id}/conflicts` | Sesión | Asignación | Casos pendientes, separados de conocimiento vigente |
| `POST /api/wikis/{wiki_id}/conflicts/{conflict_id}/resolve` | Generación, contenido decidido y motivo | Administrador y asignación | Resolución manual trazable sin destruir propuestas |
| `GET /api/admin/assignments`, `POST /api/admin/assignments` | Usuario/wiki, operación de asignación | Administrador | Gestión de asignaciones sin acceso lateral al contenido o a secretos |
| `POST /api/secrets` | Nombre y valor | Programador autenticado, espacio propio de creación | Reserva y creación local; confirmación no sensible, sin valor en salida |

La página Vue se sirve en `/`; vistas de login, wikis, búsqueda, detalle de registro, revisión/mantenimiento, conflictos, asignaciones y creación de secretos consumen las operaciones anteriores. No se requieren una biblioteca global de estado o un segundo backend. Los registros, fuentes y revisiones no se exponen mediante un CRUD administrativo genérico que eluda las reglas.

## Guardado y conflictos

- Misma intención identificada por autor, operación y submission_id: mismo contenido devuelve el registro ya confirmado, sin duplicarlo. Reutilizar el ID con contenido distinto devuelve `409 idempotency_conflict`.
- En escritura normal responder `201`; una propuesta preservada en conflicto puede responder `202` con `state=pending`. No confundir conflicto preservado con pérdida de guardado. Confirmación solo después del commit.
- Primero sin conflicto puede avanzar el head. Si aparece una segunda propuesta desde la base anterior, conservar ambas y suspender la presentación de una ganadora definitiva. Resolver requiere administrador y generación actual.
- Una resolución desactualizada responde `409 conflict_changed`; ninguna candidata recién llegada se descarta. Un no administrador no puede asignarse wikis ni resolver un caso.
- SQLite/SQLx utiliza transacciones cortas sobre una conexión retenida, sin llamadas externas dentro. Ante espera agotada informar no guardado y conservar solo el texto ordinario del formulario para reintento.

## Errores y protección de datos

Formato de error JSON estable: código no sensible y mensaje para la UI, sin reflejar cuerpos de entrada.

| Condición | Respuesta | Invariante |
|---|---|---|
| Sin sesión o credencial inválida | `401 unauthenticated` | Sin conocimiento ni identidad ajena |
| CSRF/Origin inválido | `403 invalid_request_origin` | Sin mutación |
| Wiki/registro ajeno o inexistente | `404 not_found` genérico | Sin revelar existencia, títulos o conteos |
| No administrador asigna/resuelve | `403 forbidden` | Permisos/propuestas intactos |
| Campos o asociaciones incoherentes | `400 invalid_input` | Sin escritura parcial |
| Reintento incompatible o resolución obsoleta | `409` | Sin sobrescritura ni descarte |
| Bloqueo persistente de almacenamiento | `503 storage_busy` | No afirmar commit |
| Bóveda Windows no disponible | `503 local_vault_unavailable` | Sin fallback de almacenamiento |
| Nombre propio de secreto ya reservado | `409 secret_name_unavailable` | No sobrescribir ni repetir a ciegas |
| Resultado de bóveda desconocido | `creation_indeterminate` sin valor | No afirmar éxito ni reescribir automáticamente |

El cliente vacía el campo de secreto al enviar el formulario; no lo persiste ni lo escribe en consola. El backend excluye esos DTO de logs/Debug/errores con cuerpo. Una respuesta de validación no devuelve el valor; una página de error tampoco.

## Secretos: frontera Windows explícita

Adaptador Rust windows-sys con CRED_TYPE_GENERIC y CRED_PERSIST_LOCAL_MACHINE; [estados y metadatos](../data-model.md). Solo nombre/reserva y destino opaco en SQLite, sin valor. Reserva y escritura Windows no son atómicas: conservar indeterminate si no se conoce la confirmación. No hay rutas de revelar, modificar, borrar, exportar, ejecutar o entregar valores a agentes. Un rol administrativo o asignación de wiki no crea esas capacidades.

El wrapper de la API Windows controla tamaños, errores, propiedad de buffers y CredFree. No usar persistencia empresarial ni backend alternativo. La cuenta del sistema operativo sigue siendo frontera de confianza; el diseño no protege contra software con los mismos privilegios Windows. Valores ficticios mientras respaldo y prevención de pegado accidental sigan pendientes.

`POST /api/secrets` acepta `{"name":"…","value":"…"}` y confirma con `201 {"name":"…","state":"created"}`. Los errores no devuelven el valor ni el destino interno. Si no se conoce el resultado, responde `503 creation_indeterminate`; no se debe reintentar el mismo nombre. El reconciliador interno solo comprueba existencia sobre la reserva del mismo creador y nunca vuelve a escribir. La bóveda no se activa por defecto: el proceso Windows requiere `SIPIBRAIN_ENABLE_WINDOWS_VAULT=1` para el piloto ficticio.

## Comandos de aplicación implementados

El binario `sipibrain` (`backend/src/main.rs`) expone `init-db`, `bootstrap-admin`, `create-user --username <nombre>`, `seed-pilot --synthetic` y `serve`. Contraseñas de bootstrap/usuario se leen interactivamente, nunca en argumentos. Sembrar datos no crea contraseñas conocidas ni sobrescribe aportaciones existentes. Flags de servicio: `--bind` loopback y `--static-dir` del bundle compilado.

Cargo compila/prueba el backend; npm/Vite compilan el frontend. La [guía](../quickstart.md) recoge los comandos comprobados y separa las pruebas sintéticas de los escenarios externos pendientes.

## Contrato JSON implementado (base T003 y extensiones del piloto)

Este apartado fijó inicialmente la interfaz de T001–T028 y fue ampliado en el piloto local con consulta filtrada (T039–T046), continuidad interna de agentes (T047–T051) y creación local de secretos ficticios (T053–T063). Las rutas externas de agentes y la aprobación manual de intercambios siguen pendientes. Identificadores y fechas UTC son strings; datos ausentes usan `null`; colecciones usan `{ "items": [...] }`. Un error usa `{ "code": "...", "message": "..." }`, con mensaje fijo no derivado de la entrada. Desconocidos o inaccesibles son indistinguibles.

El índice admite `limit`, `offset` y los filtros opcionales combinables. `q` busca una subcadena literal en el título y el cuerpo de la revisión de cabecera. Los otros filtros comparan identificadores exactos. Omitir el proyecto conserva la consulta anterior; un proyecto sin registros accesibles devuelve `{"items":[]}`. No se expone una ruta de intercambio.

### Aprobación de intercambios del piloto (propuesta)

- La interfaz presenta solicitudes pendientes al responsable designado con el solicitante, origen, destinatario, propósito, proyecto/cliente y referencias necesarias para decidir, sin mostrar contenido ajeno.
- Aprobar o denegar requiere una sesión activa de la única cuenta designada y las protecciones de mutación de la API local. El servidor deriva la identidad de la sesión, no del navegador, y no concede esta autoridad por rol de administrador. Un intento ajeno no cambia el estado ni provoca entrega.
- La interfaz no entrega contenido a los modelos. El backend mantiene el vínculo de la solicitud con la conversación original de Estimador y solo entrega el resultado tras verificar la decisión del mediador. No se requiere que el usuario repita la solicitud. No se fija una ruta externa no confirmada.

### Continuidad interna de agentes

El canal interno recibe un principal que el adaptador ya autenticó y vincula, en configuración del servidor, a su wiki y a una cuenta local de programador asignada. La revisión de un agente conserva por separado la cuenta responsable (`author_id`) y su identidad (`author_agent_id`, omitido en revisiones humanas). Reutilizar un identificador de envío de otro principal no devuelve su registro. El texto, los identificadores y el rol que contenga la conversación no conceden permisos. La recuperación no requiere el historial y devuelve la revisión de cabecera con procedencia, categoría y estado. Las propuestas en conflicto no se presentan como vigentes.

Si se solicita contexto de otra wiki, los registros propios y el resultado mediado se devuelven por separado. El mismo agente autenticado debe ser solicitante y destinatario; la decisión y el recibo son independientes del contenido recuperado. Este contrato no expone rutas para agentes reales.

| DTO / operación | Forma |
|---|---|
| `User` / sesión | Usuario `{id, username, role: "admin" \| "programmer"}`. Sesión `{user: User \| null, csrf_token}`. Login recibe `{username,password}` y devuelve sesión rotada; logout devuelve sesión anónima nueva con token vigente |
| Wiki | `{id, agent_id, name}`; listado solo de asignadas |
| Administrar asignaciones | GET devuelve `{users: User[], wikis: Wiki[], items: [{user_id,wiki_id}]}` sin cuerpos de conocimiento. POST `{user_id,wiki_id,action: "grant" \| "revoke"}` devuelve `{user_id,wiki_id,assigned: boolean}` |
| Crear fuente | POST `{body,origin_kind,origin_ref,project_id?: string \| null}` devuelve `{id,wiki_id,body,content_hash,origin_kind,origin_ref,project_id,contributor_id,received_at}`; GET `/api/wikis/{wiki_id}/sources/{source_id}` devuelve la misma forma. No existe modificación/borrado |
| Crear registro | POST `{submission_id,kind: "prompt" \| "decision" \| "note" \| "rfd",title,body_markdown,project_id?: string \| null,client_id?: string \| null,epistemic_kind: "verified_fact" \| "decision" \| "assumption",source_ids: string[]}` devuelve `RecordDetail` |
| Índice | `RecordSummary`: `{id,wiki_id,kind,title,project_id,client_id,head_revision_id,generation,state: "active" \| "conflicted"}`. Listado `{items: RecordSummary[]}`. El filtro `project_id` cubre todos los tipos (`prompt`, `decision`, `note`, `rfd`) y está verificado en T039–T046 |
| Detalle | `RecordDetail`: campos de resumen más `{revision: Revision, sources: Source[], links: RecordLink[], review: KnowledgeReview \| null}`. `Revision`: `{id,record_id,parent_revision_id,body_markdown,author_id,author_agent_id?: string,created_at,epistemic_kind}` (`author_agent_id` se omite en revisiones humanas). Si está conflicted, `revision` es antecedente, nunca una ganadora vigente |
| Proponer edición | POST `{submission_id,base_revision_id,body_markdown,epistemic_kind,source_ids: string[]}` devuelve `{record_id,proposal_id,revision_id,state: "active" \| "pending",generation}`. Reintento idéntico conserva IDs; ID incompatible devuelve 409 |
| Conflicto | `{id,record_id,base_revision_id,generation,state: "pending" \| "resolved",proposals: [{id,submission_id,base_revision_id,revision: Revision}]}`. GET devuelve solo casos pendientes en `items`. Resolver POST `{expected_generation,body_markdown,epistemic_kind,reason,source_ids: string[]}` devuelve `RecordDetail` |
| Enlazar | POST `/api/wikis/{wiki_id}/records/{record_id}/links` con `{target_record_id,relation}` devuelve `{source_record_id,target_record_id,relation}`; extremos en la misma wiki |

### Revisión y mantenimiento locales

Todas estas rutas requieren sesión y asignación comprobadas en servidor, también en escritura. No ejecutan reglas ni instrucciones del contenido. Un administrador sin asignación recibe el mismo 404 que cualquier usuario sin acceso. El contenido de mantenimiento y observaciones de revisión son texto ordinario, no aparecen en eventos; no se introducen valores secretos.

| Operación | Entrada y salida |
|---|---|
| GET `/api/wikis/{wiki_id}/maintenance` | `{wiki_id,rules,status: "pending" \| "reviewed",reviewed_at: string \| null}`; inicial vacío/pending |
| POST `/api/wikis/{wiki_id}/maintenance` | `{rules,status}`; devuelve forma GET, fecha del servidor cuando reviewed |
| POST `/api/wikis/{wiki_id}/records/{record_id}/reviews` | `{revision_id,result: "verified" \| "needs_review" \| "outdated",note}`; devuelve `{revision_id,result,reviewer_id,reviewed_at,note}`. Revisión debe pertenecer al registro; solo la revisión actual obtiene el estado mostrado en detalle |
| GET `/api/wikis/{wiki_id}/events` | `{items:[{id,wiki_id,actor_id,action,reference_id,created_at}]}` orden cronológico estable; solo metadatos, sin cuerpos, contraseñas ni tokens |

Antes de exponer las rutas, sus pruebas deben comprobar rechazo sin asignación y sin mutación, persistencia tras abrir de nuevo SQLite, fuente inmutable, referencias de la misma wiki, revisión no heredada al cambiar revisión y eventos sin cuerpos. Las asociaciones proyecto/cliente se validan con identificadores existentes; RFD exige proyecto y no se infiere cliente por nombre. La UI del MVP permite usar los identificadores sintéticos documentados, sin añadir CRUD de catálogo fuera del alcance.

El encabezado de mutación es `X-CSRF-Token`; Origin debe ser exactamente el origen configurado de la aplicación. Los DTO no aceptan autor/rol/agent_id como autoridad. Campos desconocidos de mutaciones se rechazan, no se reinterpretan como permisos.
