---
description: "Tareas de implementación de la memoria persistente de SIPI Insight (005)"
---

# Tareas: memoria persistente de SIPI Insight (005)

**Entradas:** [spec](spec.md), [plan](plan.md), [investigación](research.md), [modelo de datos](data-model.md), [contrato](contracts/agent-memory.md) y [guía de validación](quickstart.md).

**Formato:** `- [ ] TNNN [P?] [USn?] Acción con ruta`. `[P]` permite ejecutar juntas las tareas señaladas de la misma fase, una vez cumplidos sus prerrequisitos. Las rutas `apps/agents/sipi-insight/…` pertenecen al checkout local de SIPI Insight; las demás, a LLMwiki. Los archivos de código y pruebas nuevos son rutas de destino, no artefactos ya implementados.

Las HU1–HU5 no tienen prioridad explícita en la spec. El orden de sus fases se basa en dependencias, sin convertirlo en una nueva prioridad de negocio. Los criterios CA1–CA8 y el plan requieren pruebas. Observar RED antes de editar el comportamiento; no marcar GREEN sin ejecución. Usar datos sintéticos y estado temporal hasta que se cumpla la autorización del piloto.

## Fase 1: preparación

- [X] T001 Confirmar la 005 como destino, verificar la base y el estado de ambos repositorios y dejar constancia de las herramientas de `backend/rust-toolchain.toml` y `apps/agents/sipi-insight/pyproject.toml` en `specs/005-wiki-rfd-insight/quickstart.md`. No mezclar cambios de la 004 ni sobrescribir trabajo local de Insight.
- [X] T002 Preparar en `backend/tests/common/insight_memory.rs` el arnés compartido de SQLite temporal, verificador sintético, agente, autor técnico no interactivo, fuentes y ámbitos de prueba; incluir un segundo proyecto del mismo cliente, un proyecto homónimo de otro cliente y otra wiki.

## Fase 2: base común y autorización

- [X] T003 [P] Escribir y observar RED de CA3 en `backend/tests/insight_memory_contract.rs`: no confiar en los IDs de agente o wiki aportados por el solicitante; rechazar identidad no verificada, permiso incorrecto o retirado, cruces de wiki/cliente/proyecto y la sesión humana del autor técnico. Verificar denegación uniforme y estado intacto.
- [X] T004 [P] Escribir y observar RED del contexto canónico del host en `apps/agents/sipi-insight/tests/test_memoria_llmwiki.py`: no inferir el proyecto del prompt, ruta o folio; no hacer llamadas cuando falte un ámbito válido; no exponer material de autenticación al modelo.
- [X] T005 Añadir principal, concesión, tareas y vínculos aditivos en `backend/migrations/0009_insight_memory.sql`. Mantener «Agente y autor se resuelven en servidor», «Cliente y proyecto son IDs canónicos relacionados; asignar la wiki no concede acceso a todos sus proyectos» y «El autor técnico no tiene sesión humana». Para cada tarea, registrar «ID estable de ejecución, agente, wiki, cliente y proyecto; modelos efectivamente observados; total de tokens reportado, anulable». No reescribir registros, fuentes, revisiones ni migraciones aplicadas.
- [X] T006 Implementar la frontera de servicio en `backend/src/insight_memory.rs` y registrar el módulo/rutas en `backend/src/lib.rs` y `backend/src/api.rs`. Autorizar por operación y comprobar alcance antes de resolver recursos, incluida la concesión vigente; dejar inactivo el modo real sin mecanismo aprobado. No cambiar los contratos humanos existentes.
- [X] T007 Implementar la vinculación local de tarea y ámbito autorizado en `apps/agents/sipi-insight/src/sipi_insight/infrastructure/llmwiki/__init__.py` y el contexto de ejecución en `apps/agents/sipi-insight/src/sipi_insight/application/agent.py` y `apps/agents/sipi-insight/src/sipi_insight/infrastructure/api/__init__.py`, sin romper el flujo de pedidos existente. El ID correlaciona evidencia y no otorga permisos; no enlazar conversaciones completas. Comprobar GREEN de T003–T004 sobre los casos de base.

## Fase 3: HU1 — guardado autónomo (RF1, RF2, RF5)

**Prueba independiente (CA1, CA4):** desde un RFD sintético, el agente propone guardar un antecedente respaldado sin confirmación humana; constan cliente, proyecto, fuente y autor. Repetir el mismo envío tras perder la respuesta no crea un duplicado.

- [X] T008 [P] [US1] Escribir y observar RED de `POST /records` en `backend/tests/insight_memory_contract.rs`: hecho/decisión válido, hipótesis denegada, fuente fuera de ámbito, confirmación al confirmar la transacción, reintento igual sin duplicar y envío con ID repetido y distinto contenido sin efectos.
- [X] T009 [P] [US1] Escribir y observar RED de decisión autónoma, guardado confirmado y error no confirmado en `apps/agents/sipi-insight/tests/test_memoria_llmwiki.py`; no exigir una aprobación por guardado ni tratar un timeout como un guardado confirmado.
- [X] T010 [US1] Implementar `POST /records` en `backend/src/insight_memory.rs`: reusar el guardado transaccional y distinguir «nota con categoría `verified_fact` o decisión con categoría `decision`»; «No se guardan hipótesis como antecedente». Verificar fuente comprobable y ámbito antes de confirmar autoría, tarea, registro y revisión. «Reintentar el mismo envío no duplica datos. Reusar el identificador con contenido distinto se rechaza y no altera el estado».
- [X] T011 [US1] Incorporar la capacidad de guardado en `apps/agents/sipi-insight/src/sipi_insight/infrastructure/llmwiki/__init__.py` y exponer solo la herramienta acotada en `apps/agents/sipi-insight/src/sipi_insight/application/tools.py`; conservar el identificador de envío al repetir. Ejecutar GREEN de T008–T009 y registrar el resultado controlado en `specs/005-wiki-rfd-insight/quickstart.md`.

## Fase 4: HU2 — continuidad entre conversaciones (RF2, RF3, RF5)

**Prueba independiente (CA2–CA4, sin la comprobación de cita de HU3):** sembrar un antecedente de prueba, reabrir el almacén, comenzar una conversación sin historial y recuperar el registro vigente solo en su ámbito; vacío, fallo y denegación se distinguen.

- [X] T012 [P] [US2] Escribir y observar RED de `GET /context` y reinicio en `backend/tests/insight_memory_continuity.rs`; sembrar datos de otros ámbitos y comprobar que una consulta autorizada exitosa devuelve `preguntas_pendientes: []` sin almacenamiento de preguntas. Probar consulta legítimamente vacía, denegación y fallo sin convertir errores en listas vacías.
- [X] T013 [P] [US2] Escribir y observar RED de reanudación sin historial, lista vacía autorizada y fallo explícito en `apps/agents/sipi-insight/tests/test_memoria_llmwiki.py`, usando un doble con los datos del proyecto ya guardados.
- [X] T014 [US2] Implementar `GET /context` en `backend/src/insight_memory.rs`: filtrar antes de materializar contenido, devolver `preguntas_pendientes: []` en toda consulta autorizada y exitosa de HU2 sin depender de T022, y no devolver consumo al agente. «Una lista vacía autorizada es distinta de una lectura que falló»; al denegar no revelar existencia.
- [X] T015 [US2] Integrar la recuperación al retomar un RFD en `apps/agents/sipi-insight/src/sipi_insight/application/agent.py` y `apps/agents/sipi-insight/src/sipi_insight/infrastructure/llmwiki/__init__.py`, usando el contexto canónico, no el historial. Ejecutar GREEN de T012–T013 y documentar el resultado en `specs/005-wiki-rfd-insight/quickstart.md`.

## Fase 5: HU3 — citas verificables (RF4)

**Prueba independiente (CA2, parte de cita):** con un registro sembrado y una revisión visible, el RFD enlaza su fuente y revisión. Un revisor autorizado puede abrirlas; otro sin permiso no obtiene contenido ni una señal de existencia.

- [X] T016 [P] [US3] Escribir y observar RED de referencias estables, consulta directa por ID y apertura de citas con permiso al ámbito, permiso solo para otro proyecto de la misma wiki y revocación. Los dos últimos casos deben denegar sin revelar existencia en `backend/tests/insight_memory_contract.rs`.
- [X] T017 [P] [US3] Escribir y observar RED en `apps/agents/sipi-insight/tests/test_memoria_llmwiki.py` de la cita junto al antecedente del RFD, con fuente original y revisión, y del rechazo a presentarlo como confirmado si no se puede respaldar.
- [X] T018 [US3] Exponer la referencia de fuente y revisión en `backend/src/insight_memory.rs` y reutilizar o añadir el detalle autorizado equivalente en `backend/src/api.rs`, sin ampliar acceso de navegador. «Toda apertura verifica el ámbito y autorización de quien la solicita; la cita no concede acceso». Exigir sesión, asignación y permiso exacto de wiki, cliente y proyecto concedido por el responsable designado por SIPECOM; comprobar revocación en la siguiente solicitud.
- [X] T019 [US3] Propagar las referencias verificadas al RFD desde `apps/agents/sipi-insight/src/sipi_insight/application/agent.py` sin inventar información ni alterar el flujo habitual. Ejecutar GREEN de T016–T017 y documentar el resultado en `specs/005-wiki-rfd-insight/quickstart.md`.

## Fase 6: HU4 — revisiones y preguntas pendientes (RF6–RF7)

**Prueba independiente (CA6–CA7):** partiendo de una decisión sembrada, una fuente que documenta su sustitución da una revisión nueva sin perder la anterior. Una contradicción o base desactualizada no promueve una versión. Una pregunta sin respuesta reaparece como pendiente en otra conversación del mismo ámbito.

- [X] T020 [P] [US4] Escribir y observar RED de `POST /records/{id}/revisions` y `POST /pending-questions` en `backend/tests/insight_memory_contract.rs`: sustitución explícita con fuente autorizada y base vigente, contradicción autorizada sin sustitución explícita, fuente no autorizada y base obsoleta. Solo la sustitución cambia la vigencia. Solo la contradicción autorizada registra una disputa con ambas fuentes; reabrir el almacén y verificar que `GET /context` la devuelve aparte, no como antecedente confirmado. Los dos casos rechazados no alteran datos. Cubrir también reintento, pregunta con procedencia y lectura fuera de ámbito denegada.
- [X] T021 [P] [US4] Escribir y observar RED de recuperación de la nueva revisión, cita histórica preservada, pregunta separada de hechos y decisión marcada en disputa y no presentada como confirmada en el RFD al retomar una conversación sin historial en `apps/agents/sipi-insight/tests/test_memoria_llmwiki.py`.
- [X] T022 [US4] Añadir persistencia de preguntas y disputas en la migración aditiva `backend/migrations/0011_insight_memory_questions.sql` *(aplicada como `backend/migrations/0021_insight_memory_hu3_hu4.sql` por la numeración libre vigente tras `0020`, sin editar migraciones aplicadas)*. Respetar «ID, tarea, ámbito del proyecto, texto mínimo de la pregunta y procedencia»; Las preguntas se recuperan en `preguntas_pendientes` y no forman parte de los hechos o decisiones confirmados. Vincular cada disputa a la revisión vigente contradicha y a ambas fuentes sin cambiar la vigencia. No editar migraciones aplicadas.
- [X] T023 [US4] Implementar las rutas de revisión y preguntas en `backend/src/insight_memory.rs`: mover la vigencia solo si una fuente comprobable y autorizada identifica la decisión anterior y explicita el cambio sobre una base aún vigente, rellenar `preguntas_pendientes` desde T022 y registrar la disputa cuando una fuente autorizada contradiga la revisión vigente sin sustituirla. Preservar vigencia, historial y ambas fuentes; devolver disputas aparte en `GET /context`. Diferenciar «disputa registrada» de «solicitud rechazada»; fuente no autorizada o base desactualizada no modifican datos. No sustituir la resolución de conflictos de la 001.
- [X] T024 [US4] Integrar las capacidades de revisión y pendientes en `apps/agents/sipi-insight/src/sipi_insight/application/tools.py` y `apps/agents/sipi-insight/src/sipi_insight/infrastructure/llmwiki/__init__.py`; ejecutar GREEN de T020–T021 y documentar el resultado en `specs/005-wiki-rfd-insight/quickstart.md`.

## Fase 7: HU5 — uso verificable por tarea (RF8)

**Prueba independiente (CA8):** con comprobantes de tarea completos e incompletos, el revisor autorizado compara cliente, proyecto, modelos observados y tokens; un total parcial no se muestra como cero ni como total completo.

- [X] T025 [P] [US5] Escribir y observar RED de `PUT /tasks/{task_id}/usage` y del detalle de revisión humana en `backend/tests/insight_memory_contract.rs`: alcance de tarea y autorización separada: permiso concedido, permiso solo para otro proyecto de la misma wiki y revocación; los dos últimos deniegan sin revelar existencia. Cubrir total nulo, cero observado, recuento negativo rechazado y no inclusión de consumo en `GET /context`.
- [X] T026 [P] [US5] Escribir y observar RED de correlación de modelo y tokens en `apps/agents/sipi-insight/tests/test_memoria_llmwiki.py`: modelo pedido no equivale a observado, captura ausente/parcial no se transforma en cero, y no se duplican subtotales.
- [X] T027 [US5] Implementar registro y lectura autorizados de uso en `backend/src/insight_memory.rs` y `backend/src/api.rs`, incluyendo `GET /api/wikis/{wiki_id}/insight-tasks/{task_id}/usage` sin alterar rutas existentes. Mantener «modelos efectivamente observados; total de tokens reportado, anulable» y «Uso observado por el host; conteo no negativo, cero solo si fue observado y completo». Reusar la comprobación humana de T018; no usar la asignación de wiki como permiso de proyecto. Obtener el permiso del responsable de permisos designado por SIPECOM, por el canal aprobado, y denegar si no se puede comprobar en la solicitud.
- [X] T028 [US5] Capturar y correlacionar la evidencia de uso en `apps/agents/sipi-insight/src/sipi_insight/infrastructure/llm_cli/__init__.py` y enviarla desde `apps/agents/sipi-insight/src/sipi_insight/infrastructure/llmwiki/__init__.py`; no exponer la escritura de uso como herramienta del modelo. «El total de tarea queda sin valor si no se puede demostrar completo»; no sumar subtotales solapados.
- [X] T029 [US5] Integrar la presentación del registro autorizado de tarea en `frontend/src/api.ts`, `frontend/src/components/InsightTaskUsage.vue`, `frontend/src/views/WikiView.vue` y `frontend/src/tests/insight-task-usage.spec.ts` con RED antes del cambio de UI. Mostrar «No disponible» cuando falte un dato; no rediseñar la 004. Ejecutar GREEN de T025–T026 y de UI; registrar CA8 controlado en `specs/005-wiki-rfd-insight/quickstart.md`.

## Fase 8: validación cruzada y cierre

- [X] T030 Ejecutar desde `specs/005-wiki-rfd-insight/quickstart.md` las suites de la 005 y las regresiones humanas `backend/tests/wiki_contract.rs`, `backend/tests/authorization_regressions.rs` y `backend/tests/conflicts.rs`; incluir `frontend/src/tests/insight-task-usage.spec.ts`. Usar un SQLite descartable; registrar resultados reales de CA1–CA4 y CA6–CA8, incluidos controles de persistencia y estado inalterado tras denegación.
- [X] T031 Solicitar y registrar verificación independiente del candidato de autorización y concurrencia sobre `backend/src/insight_memory.rs` según el [plan](plan.md); anotar sus pruebas y resultados en `specs/005-wiki-rfd-insight/quickstart.md` sin declarar PASS por diseño.
- [ ] T032 **Puerta externa (PA1):** documentar en `specs/005-wiki-rfd-insight/quickstart.md` evidencia de 003/SC-004, responsable, entorno, wiki, cliente/proyecto, fuentes y destino, operación y canal de autenticación expresamente autorizados. Verificar permisos separados en ambos sentidos aplicables; sin esos insumos no contactar ningún destino.
- [ ] T033 Solo tras T032, implementar y comprobar la verificación de servicio del mecanismo aprobado en `backend/src/insight_memory.rs` y su adaptador en `apps/agents/sipi-insight/src/sipi_insight/infrastructure/llmwiki/__init__.py`, sin credenciales en código. Obtener prueba controlada y verificación independiente acotada del mecanismo antes de habilitar la conexión real; anotar resultados en `specs/005-wiki-rfd-insight/quickstart.md`. Si no está autorizado, mantenerlo deshabilitado.
- [ ] T034 Solo tras T030–T033, ejecutar CA5 según `specs/005-wiki-rfd-insight/quickstart.md` con SIPI Insight real; demostrar CA1, CA2 y CA6–CA8, incluidos modelo y total observables. Registrar evidencia no sensible o bloqueo concreto; ni la simulación ni la 003 por sí solas acreditan CA5.
- [ ] T035 Como último paso de implementación, actualizar `AGENTS.md` solo con convenciones transversales verificadas de la 005. No cambiar criterios de la 001/003. Antes de declarar cerrada la 005, vincular en `specs/005-wiki-rfd-insight/quickstart.md` la evidencia aplicable de intercambio mediado permitido y denegado de la 001 (T038). Si falta, registrar «Cierre constitucional pendiente»; no bloquea las pruebas controladas ni el registro separado de CA5.
  - Convenciones transversales de LLMwiki registradas en `AGENTS.md` y evidencia de intercambio mediado actualizada a `001/T084`–`T085` (`SC-008` vía SIPI Nexus, que sustituye formalmente a `001/T038` por decisión del `2026-12-09`) en `quickstart.md`; permanece abierta hasta completar la puerta formal `PA1` (`T032`–`T033`) y la aceptación `CA5` completa (`T034`).

**Estado del piloto local (2026-11-23):**
- **T032:** documentados el alcance sintético, destino, canal mTLS y permisos del recorrido local ([PA1](spec.md#9-preguntas-abiertas), [003](../003-admin-agent-onboarding/quickstart.md#piloto-local-mtls-2026-11-23)). Permanece abierta por los prerrequisitos formales de la 003; no se autoriza otro entorno.
- **T033:** mecanismo local implementado y probado, con revisión independiente acotada en el piloto ([plan](plan.md#estado-del-piloto-local), [evidencia](quickstart.md#repetición-en-los-repositorios-originales)); el estado formal depende de T032.
- **T034:** evidencia de guardado y recuperación sin historial con un agente real y datos sintéticos. Quedan pendientes la aceptación completa de CA5, incluidas CA6–CA8 (actualización y disputas, preguntas pendientes y trazabilidad de uso), y el cierre constitucional de T035 por separado.

## Dependencias y orden de ejecución

| Bloque | Prerrequisito | Resultado |
| --- | --- | --- |
| Base, T003–T007 | T001–T002 | Frontera de servicio y contexto seguro, sin destino real. |
| HU1, T008–T011 | T007 | Primer guardado autónomo demostrable con un doble. |
| HU2, T012–T015 | T007; usa datos sembrados en prueba aislada y T011 para el recorrido completo | Recuperación fuera de la conversación inicial; `preguntas_pendientes` vacía sin T022. |
| HU3, T016–T019 | T015; cita un registro sembrado | Fuente y revisión consultables según permisos. |
| HU4, T020–T024 | T019 para la integración de revisiones/citas; prueba con una decisión sembrada | Vigencia e historial, disputas separadas y `preguntas_pendientes` rellenado desde T022. |
| HU5, T025–T029 | T007 para sus fixtures; aplicar después de T024 si comparten módulo o pruebas | Uso verificable para revisor autorizado. |
| Cierre, T030–T035 | T029 para la suite completa; T032–T033 para cualquier conexión real; T034 para CA5, y evidencia aplicable de la 001 (`T084`–`T085` / `SC-008` vía SIPI Nexus, que sustituye a `T038`) para el cierre constitucional | Pruebas controladas, aceptación real y cierre constitucional se registran por separado. |

Dentro de cada bloque: RED → persistencia y servicio → interfaz → GREEN. No lanzar escritores de fases distintas en un mismo archivo. T032 puede avanzar como trámite documental sin contacto real, en paralelo a las pruebas controladas.

## Ejemplos de ejecución paralela

| Historia | Pareja RED independiente |
| --- | --- |
| HU1 | T008 (Rust: guardado y transacción) + T009 (Insight: decisión y confirmación). |
| HU2 | T012 (Rust: aislamiento y reinicio) + T013 (Insight: reanudación y errores). |
| HU3 | T016 (Rust: detalle autorizado) + T017 (Insight: cita en el RFD). |
| HU4 | T020 (Rust: revisiones y pendientes) + T021 (Insight: recuperación separada). |
| HU5 | T025 (Rust: contrato de uso) + T026 (Insight: evidencia de uso). |

## Estrategia de implementación

- **MVP controlado:** Fases 1–3, con guardado autónomo para un cliente y un proyecto, procedencia verificable y denegación de ámbitos ajenos. No necesita conexión real y no acredita CA5.
- **Continuidad demostrable:** añadir HU2 y HU3 para retomar un RFD en una conversación nueva y comprobar sus citas. Después, completar HU4 y HU5.
- **Piloto real:** solo después de las pruebas controladas, la verificación 003 y las autorizaciones independientes. Documentar resultados sanitizados sin publicar, conectar servicios ni marcar aceptación por anticipado.
