---
description: "Tareas de implementación de la especificación 003"
---

# Tareas: alta de agentes y prueba de conexión

**Entradas:** [especificación](spec.md), [plan](plan.md), [investigación](research.md), [modelo](data-model.md), [contrato API/panel](contracts/agent-onboarding.md) y [guía de validación](quickstart.md).
**Estado:** las casillas marcadas tienen evidencia registrada. Las rutas de archivo son relativas a la raíz; los archivos nuevos se indican explícitamente.
**Pruebas:** Rust/Axum con SQLite temporal y Vue/Vitest. Para comportamiento nuevo, observar RED antes de implementar, luego GREEN y refactor con pruebas verdes. Si el comportamiento reutilizado ya pasa, registrar la línea base en vez de fabricar un fallo.
**Formato:** `T### [P?] [US#?]`. `[P]` identifica trabajo sobre archivos distintos que puede empezar en paralelo al cumplir su prerrequisito.

## Fase 1 — Preparación

- [X] T001 Preparar el entorno aislado de la guía, confirmar la línea base de alta de wikis y registrar los resultados de Rust y Vue, sin semillas para el caso de instalación vacía; seguir `specs/003-admin-agent-onboarding/quickstart.md`, `backend/rust-toolchain.toml` y `frontend/package.json`.

## Fase 2 — Base compartida

- [X] T002 Comprobar que `backend/tests/common/mod.rs` y `frontend/src/tests/setup.ts` permiten probar con base temporal, sesiones administradora y no administradora y respuestas controladas de la API; reutilizar los arneses y guardas de sesión/origen/CSRF existentes en `backend/src/api.rs` y `backend/src/access.rs`, sin introducir un subsistema nuevo.

## Fase 3 — US1: Registrar un agente desde el panel (P1, MVP)

**Prueba independiente:** Desde una instalación sin agentes, registrar el primero, recargar y comprobar que sigue elegible. Duplicados, datos inválidos y solicitudes no autorizadas no alteran los datos.

### Pruebas

- [X] T003 [P] [US1] Escribir y observar RED en el contrato de `GET/POST /api/admin/agents`: catálogo vacío, `201` persistido tras reapertura, elegibilidad, normalización, campos vacíos, duplicado secuencial y concurrente sin sobrescritura, denegación por sesión/rol/origen/CSRF y sin asignación nueva, en `backend/tests/agent_onboarding_registration.rs` (nuevo). FR-001, FR-004, SC-002.
- [X] T004 [P] [US1] Escribir y observar RED para **Register agent** desde catálogo vacío, duplicado, confirmación solo tras éxito, actualización de elegibilidad y aviso separado si falla el refresco posterior, en `frontend/src/tests/agent-onboarding-registration.spec.ts` (nuevo). FR-001.

### Implementación

- [X] T005 [US1] Implementar alta y listado sobre la tabla existente en `backend/src/services.rs`: «Identificador y nombre no vacíos tras quitar espacios exteriores. Alta activa. PK existente; un duplicado no cambia la fila. No incorporar otra operación de edición o baja.» Reutilizar el control administrativo vigente y no crear asignaciones.
- [X] T006 [US1] Exponer `GET/POST /api/admin/agents` en `backend/src/api.rs` conforme al contrato: `Cache-Control: no-store`, `409 agent_already_exists` y `201` solo después del commit; proyectar `connection: null` mientras no exista configuración. Llevar T003 a GREEN.
- [X] T007 [US1] Conectar **Register agent** en `frontend/src/views/WikiAdminCreateView.vue` mediante `frontend/src/api.ts`; mostrar y actualizar listado y elegibilidad, sin edición o baja. Llevar T004 a GREEN.

## Fase 4 — US2: Crear la wiki del agente (P2)

**Prueba independiente:** Con un agente activo sin wiki preparado por el arnés, crearla y recargar. Sin configuración ni asignación, el alta funciona pero la lectura continúa denegada.

### Pruebas

- [X] T008 [P] [US2] Fijar el contrato reutilizado de `POST /api/admin/wikis` en `backend/tests/wiki_admin/create.rs`: cubrir con un agente sin configuración el `201`, asociación y persistencia; comprobar rechazo para inactivo, con wiki, sin rol o CSRF, unicidad concurrente y ausencia de permiso automático. Reutilizar casos existentes antes de añadir solo los que falten. FR-002, FR-004, SC-002.
- [X] T009 [P] [US2] Probar que un agente elegible sin conexión puede seleccionarse, crear la wiki y ver su asociación al recargar; comprobar que la confirmación no implica acceso y que los errores no insertan una fila optimista, en `frontend/src/tests/wiki-admin-create.spec.ts`. FR-002, FR-004.

### Integración

- [X] T010 [US2] Reutilizar **Create wiki** y el catálogo de elegibles en `frontend/src/views/WikiAdminCreateView.vue`; comprobar la integración con el alta, o mantener el flujo sin cambios si ya satisface T009. Conservar en `backend/src/services.rs` y `backend/migrations/0002_wikis.sql` el contrato: «FK y unicidad sobre `agent_id`; solo agente activo elegible. No depende de conexión y no crea asignaciones.»
- [X] T011 [US2] Ejecutar T008 y T009 con el agente de prueba sin pasar por US1 ni US3 y comprobar la integración US1 → **Create wiki** tras T007; registrar la evidencia en `specs/003-admin-agent-onboarding/quickstart.md`.

## Fase 5 — US3: Configurar y probar la conexión (P3)

**Prueba independiente:** Con un agente de prueba ya registrado, pero sin wiki, guardar un destino aprobado y lanzar la prueba con un doble local. Distinguir identidad correcta, plazo vencido, identidad inválida y aprobación retirada. La aceptación real se valida por separado.

### Pruebas locales

- [X] T012 [P] [US3] Escribir y observar RED para el contrato de `GET /api/admin/connection-destinations`, `PUT /api/admin/agents/{agent_id}/connection` y `POST /api/admin/agents/{agent_id}/connection/test` en `backend/tests/agent_onboarding_connection.rs` (nuevo): permisos y CSRF, catálogo vacío/filtrado, actualización y persistencia de revisión, rechazo sin contacto, cuatro resultados, redirección no seguida, carrera de revisión/aprobación y ausencia de cambios de contenido o permisos y de secretos en respuestas/trazas. Usar un doble local con conteo de contactos y control del plazo. En un mismo proceso, probar con sincronización controlada: (1) activar la revocación antes del contacto, con solicitud ya en cola: `not_testable` y cero contactos; comprobar también que GET omite el destino, PUT rechaza seleccionarlo y la configuración se conserva; (2) activar la revocación durante la espera: `not_testable` aunque responda la identidad correcta; (3) revocar y volver a aprobar la misma clave durante la prueba: `not_testable` para esa prueba. FR-003 a FR-007, SC-003. Con un agente que ya tiene una wiki, capturar el estado persistido de ambos antes de ejecutar una prueba de conexión. Forzar una identidad distinta con el doble local, comprobar que el resultado es `identity_unverified` y volver a leer ambos registros. Verificar que siguen existiendo, que ninguno cambió y que la wiki conserva su asociación con el agente.
- [X] T013 [P] [US3] Escribir y observar RED en `frontend/src/tests/agent-onboarding-connection.spec.ts` (nuevo): selector solo de aprobados, catálogo vacío, configuración guardada, **Test connection** explícito, cuatro resultados, descarte de respuesta fuera de orden o de otra revisión/agente, y resultado no restaurado tras recarga. FR-003, FR-005, FR-006.

### Implementación local

- [X] T014 [US3] Crear `backend/migrations/0007_agent_connections.sql`: «`agent_id` PK/FK, `destination_id`, `expected_identity`, `revision` opaca.» Una fila por agente; no modificar filas existentes ni crear tabla de resultados.
- [X] T015 [US3] Incorporar el catálogo del entorno, vacío por defecto, en `backend/src/agent_connection.rs` (nuevo) y enlazarlo al arranque/estado en `backend/src/lib.rs` y `backend/src/main.rs`. Permitir activar atómicamente nuevas versiones en el proceso en ejecución, fuera del panel y sin reiniciar; no depender de una lectura exclusiva al arranque. Una reaprobación de la misma clave usa una nueva versión de aprobación. Respetar: «Clave y etiqueta no sensible, alcance del destino efectivo, contrato/adaptador e identidad verificable; canal autorizado si aplica.» y «Fuera de administración web. La aprobación es autoritativa; un destino retirado puede seguir referenciado en SQLite, pero no se puede volver a seleccionar ni contactar. No enviar datos internos ni autenticación al navegador.» Proveer `scripts/local-connection-fixture.cjs` (nuevo) con `serve --port --catalog` para escuchar solo en `127.0.0.1`, publicar el catálogo temporal y mostrar conteos por destino; `revoke --catalog --destination` publica una nueva versión fuera del panel. Confirmar la activación en el backend sin revelar datos sensibles.
- [X] T016 [US3] Implementar guardado y lectura de `ConnectionSummary` en `backend/src/services.rs`; integrar la proyección de T006. Aplicar: «Identidad no vacía, compatible con el contrato de identidad. Guardar solo una clave de catálogo aprobada y compatible. Generar revisión nueva en cada cambio efectivo en la misma escritura atómica; guardar los mismos valores no invalida. No guardar URL, secreto ni copia de la aprobación.» Guardar no contacta el destino.
- [X] T017 [US3] Implementar la verificación acotada en `backend/src/agent_connection.rs` y su coordinación en `backend/src/services.rs`: ordenar de forma inequívoca la activación del catálogo, el inicio del contacto y la confirmación del resultado. Revalidar la revisión de configuración y la versión de aprobación del destino antes de contactar y antes de confirmar éxito. No iniciar contacto si la aprobación vigente no es comprobable; devolver `not_testable` si la aprobación falta o dejó de ser la misma antes de confirmar, incluso si se reaprobó la clave o respondió la identidad correcta. Solo confirmar éxito con identidad comprobada y coincidente. Fuera de transacciones de escritura, límite total inicial 10 s y conexión hasta 3 s si el transporte lo permite; sin reintentos, redirecciones, descubrimiento ni intercambio. Respetar «Revisión probada y código cerrado: `verified`, `unreachable`, `identity_unverified`, `not_testable`.» y «Fuera de SQLite. No incluir respuestas remotas. Solo es aplicable a la revisión y aprobación vigentes; el panel no restaura resultados tras recargar.» Incluir el adaptador sintético solo con la opción `local-connection-fixture` en `backend/Cargo.toml` y habilitarlo solo con `SIPIBRAIN_LOCAL_FIXTURE_CATALOG` explícita en `backend/src/main.rs`. Restringirlo a loopback y sin credenciales reales; el arranque normal no registra destinos del doble.
- [X] T018 [US3] Conectar las tres rutas de T012 en `backend/src/api.rs`, con la misma sesión, rol, origen/CSRF y proyección segura del contrato. No iniciar contactos si la autorización o configuración no es válida. Llevar T012 a GREEN; no introducir un protocolo SIPI supuesto.
- [X] T019 [US3] Integrar listado, selector de aprobados, guardado y **Test connection** en `frontend/src/api.ts` y `frontend/src/views/WikiAdminCreateView.vue`; invalidar por revisión/agente/solicitud y no acoplar al alta ni a la wiki. Llevar T013 a GREEN.

### Integración y aceptación real

- [X] T020 [US3] Obtener del responsable del entorno el contrato compatible, el destino aprobado de SIPI Insight con su puerto, el método de verificación de identidad y la autorización explícita para el destino, la operación y el canal de autenticación. Confirmar quién está autorizado a publicar y activar una versión aprobada del catálogo real, qué canal se usa para cada operación y cómo se comprueba que el backend activó la versión esperada. Publicar no equivale a activar. Registrar solo referencias no sensibles al procedimiento y a la evidencia observable de activación en `specs/003-admin-agent-onboarding/quickstart.md`. Sin estos insumos y sin confirmación de la activación, no contactar el destino real ni cerrar SC-004. La validación sintética de SC-005 puede avanzar por separado.
- [X] T021 [US3] Con T018 y T020 cumplidas, implementar la comprobación de identidad conforme al contrato proporcionado en `backend/src/agent_connection.rs` y fijar su comportamiento con un doble del contrato aprobado en `backend/tests/agent_onboarding_real_contract.rs` (nuevo; RED antes del adaptador). No agregar lecturas de wikis, acciones de intercambio ni credenciales al código.
- [X] T022 [US3] Con T019–T021 cumplidas, demostrar **Test connection** exitoso desde el panel con un agente SIPI real autorizado. Registrar fecha, entorno, referencia, resultado y evidencia no sensible de ausencia de intercambio o cambios de permisos en `specs/003-admin-agent-onboarding/quickstart.md`. Solo esta evidencia aprueba SC-004. FR-006, FR-007.

**Cierre del piloto local (2026-11-23 / 2026-12-09):** T020 cerrada con responsable y activación confirmados. T021 cerrada con excepción autorizada y [RED retrospectivo / GREEN](quickstart.md#verificación-controlada-del-contrato-t021), sin afirmar que el doble se ejecutó antes del adaptador. T022 y SC-004 cerradas para el piloto local sintético con [evidencia del panel](quickstart.md#resultado-de-identidad-t022). T025 cerrada para el piloto local sintético el `2026-12-09` al quedar formalmente superada `001/T038` por `001/T084`–`T085` (`SC-008` vía SIPI Nexus); despliegue en producción y datos reales siguen fuera de alcance.

## Fase 6 — Validación transversal

- [X] T023 Ejecutar suites Rust y Vue, comprobación de tipos y build según `backend/Cargo.toml`, `frontend/package.json` y `specs/003-admin-agent-onboarding/quickstart.md`; revisar que guardas, API de wikis/asignaciones y aislamiento preserven el comportamiento de la 002, y registrar resultados y verificaciones pendientes en la guía.
- [X] T024 Ejecutar el recorrido local desde instalación vacía y la prueba controlada, comprobar persistencia tras reinicio y anotar evidencia SC-001 a SC-003 en `specs/003-admin-agent-onboarding/quickstart.md`; conservar SC-004 pendiente mientras T022 no tenga evidencia. Repetir desde el panel los cuatro casos del doble documentados en la guía, incluida la revocación en caliente con cero contactos nuevos. Verificar por separado cuatro configuraciones: (1) arranque normal, sin la opción `local-connection-fixture` ni `SIPIBRAIN_LOCAL_FIXTURE_CATALOG`; (2) opción de compilación sin catálogo; (3) catálogo sin la opción de compilación; y (4) ambas condiciones presentes, pero con una configuración fuera de loopback. En ninguno de los casos debe quedar habilitado el doble ni producirse contacto con un destino sintético. Para el caso fuera de loopback, usar una configuración inválida controlada, sin contactar servicios externos. El recorrido manual complementa T012 y no acredita SC-004.
- [X] T025 Verificar el cierre constitucional en `specs/003-admin-agent-onboarding/quickstart.md`: revisar la evidencia de T024, confirmar SC-004 con T022 y vincular las pruebas aplicables al candidato para cada control. Registrar los controles no demostrados como pendientes o bloqueados. T025 no impide ejecutar T023–T024, pero debe completarse antes de cerrar la entrega.
  - Persistencia y recuperación verificadas: [reinicio aislado del candidato](quickstart.md#reinicio-aislado-del-candidato). Cerrada para el **piloto local sintético** (`2026-12-09`) al vincular `001/T084`–`T085` (`SC-008` vía SIPI Nexus, que sustituye formalmente el piloto directo legado `001/T038`) en [evidencia de cierre constitucional](quickstart.md#evidencia-de-cierre-constitucional). Producción y datos reales siguen fuera de alcance.

## Fase 7 — Ampliación de US3: Actualizar el puerto aprobado de SIPI Insight

**Prueba independiente:** Con una configuración existente, activar el cambio aprobado de A a B en un catálogo sintético y refrescar el panel. La selección y la identidad se conservan, el puerto visible cambia y el éxito anterior desaparece. Una nueva prueba contacta solo B y confirma éxito solo si coincide la identidad. La evidencia previa de SC-001 a SC-003 no acredita SC-005.

### Pruebas de la ampliación

- [X] T026 [P] [US3] Añadir pruebas RED en `backend/tests/agent_onboarding_connection.rs` con dos escuchas sintéticas, misma clave y contadores separados. Comprobar que solo la versión aprobada y activa proyecta `{ id, label, port }`; una edición no aprobada y una publicación sin activar no muestran ni contactan B. Tras activar B, conservar clave, identidad y revisión; una prueba nueva contacta solo B, con éxito únicamente para identidad coincidente. Cubrir una prueba ya vinculada a A en cola (cero contactos) y otra en curso (sin éxito obsoleto), incluso si se vuelve a aprobar A. Conservar los casos de T012 y fijar el rechazo de puertos enviados en guardado o prueba (FR-005, FR-008; SC-005).
- [X] T027 [P] [US3] Añadir pruebas RED en `frontend/src/tests/agent-onboarding-connection.spec.ts`: **Refresh connections** muestra el cambio de A a B bajo la misma clave, conserva la selección y la identidad guardada, limpia el resultado anterior y descarta las respuestas de pruebas iniciadas antes del refresco, aunque lleguen después y la clave no haya cambiado. El refresco no guarda ni prueba automáticamente. Si falla, el panel no confirma que el puerto esté vigente. Conservar las regresiones de T013 (FR-008; SC-005).

### Implementación y verificación de la ampliación

- [X] T028 [US3] Extender en `backend/src/agent_connection.rs` y `backend/src/api.rs` la lectura administrativa del catálogo activo con `port` de solo lectura. Aplicar «Puerto entero entre 1 y 65535; la aprobación abarca el destino efectivo, incluido el puerto. Una modificación aprobada conserva la clave y recibe una versión de aprobación distinta al activarse.» Reutilizar la activación y la revalidación antes del contacto y del éxito; no aceptar puertos del cliente en guardado ni prueba, cambiar SQLite, exponer host o credenciales ni usar el doble como catálogo real. Llevar T026 a GREEN.
- [X] T029 [US3] Exponer el campo `port` en `frontend/src/types.ts` y en la lectura administrativa de `frontend/src/api.ts`. Mostrar etiqueta y puerto vigente en **Approved destination** de `frontend/src/views/AgentConnectionForm.vue`; reutilizar **Refresh connections**, selección por clave y descarte de resultados anteriores. Mantener el puerto fuera de los formularios editables y de las solicitudes de guardado y prueba. Llevar T027 a GREEN.
- [X] T030 [US3] Ejecutar el recorrido de dos puertos de `specs/003-admin-agent-onboarding/quickstart.md#cambio-controlado-de-puerto-sc-005` y volver a ejecutar las regresiones afectadas de Rust y Vue con los comandos de la guía. Registrar puerto visible, versiones, contadores y resultados aplicables al candidato en esa guía, sin secretos ni contacto con SIPI real. Mantener SC-004 pendiente si falta su prueba autorizada.

## Fase 8 — Mantenimiento final

- [X] T031 Como último paso de implementación, registrar en `AGENTS.md` solo las decisiones nuevas y transversales que deje la ampliación, con referencia a la 003. No dar por cerrada la entrega por este cambio documental.

## Dependencias y orden de ejecución

| Línea | Orden |
| --- | --- |
| Base común | T001 → T002. |
| US1 | T002 → (T003 ∥ T004) → T005 → T006 → T007. |
| US2 | T002 → (T008 ∥ T009) → T010 → T011; la prueba independiente no requiere US1, la comprobación conjunta de T011 usa T007. |
| US3 local | T002 → (T012 ∥ T013) → T014 → T015 → T016 → T017 → T018 → T019. T016 requiere T006 para actualizar la proyección existente; la prueba independiente usa un agente del arnés y no requiere US2 ni alta desde la UI. |
| US3 real | T020 puede tramitarse en paralelo sin contacto remoto; T018 + T020 → T021; T019 + T021 → T022. |
| Validación local | T007 + T011 + T019 → T023 → T024. No esperar T020–T022 para verificar SC-001 a SC-003. Si el adaptador real se incorpora después, repetir los controles afectados. |
| US3 — Puerto aprobado | T012 + T013 + T018 + T019 → (T026 ∥ T027); T026 → T028; T027 + T028 → T029; T028 + T029 → T030. No depende de T020–T022 ni requiere repetir la evidencia histórica. |
| Cierre constitucional | T022 + T024 + T030 + evidencia constitucional aplicable → T025 para el candidato ampliado. SC-005 no sustituye SC-004. Si falta evidencia, informar avance parcial; no cerrar la entrega. |
| Mantenimiento | T031 se ejecuta al final de la implementación y no acredita T025. |

### Ejemplos de ejecución en paralelo

- **US1:** T003 (Rust) ∥ T004 (Vue), después de T002.
- **US2:** T008 (Rust) ∥ T009 (Vue), después de T002.
- **US3:** T012 (Rust) ∥ T013 (Vue), después de T002. Secuenciar los cambios que comparten API, servicios o vista entre historias y no ejecutar pruebas contra una base compartida.
- **US3 — Ampliación:** T026 (Rust) ∥ T027 (Vue). Completar T028 antes de integrar T029 para que la vista consuma el contrato aprobado.

## Estrategia de entrega

1. **MVP: US1.** Demostrar que el administrador registra el primer agente y lo encuentra tras recargar.
2. **Segundo incremento: US2.** Crear una wiki para ese agente sin exigir conexión ni conceder acceso.
3. **Tercer incremento: US3 local.** Configurar desde el catálogo aprobado y comprobar identidad con un doble; completar SC-001 a SC-003.
4. **Cierre de la primera entrega:** completar SC-004 con el agente SIPI real autorizado y verificar el cierre constitucional en T025. El MVP y el incremento con doble no equivalen a ese cierre.
5. **Ampliación del puerto:** entregar FR-008 con evidencia controlada de SC-005, sin alterar la línea base ya verificada. La validación puede avanzar mientras se tramita SC-004; el cierre del candidato ampliado exige ambas evidencias según las dependencias anteriores.
