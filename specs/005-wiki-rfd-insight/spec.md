# Especificación: SIPI Insight — memoria persistente por cliente y proyecto v0

**Spec 005 · Borrador · Rama:** `codex/005-wiki-rfd-insight`

## 1. Objetivo y contexto de negocio

Conectar una instancia real de SIPI Insight con la LLMwiki que tiene asignada para probar que su conocimiento persiste y se puede reutilizar entre conversaciones. El agente decide qué antecedente guardar durante una tarea, lo vincula al cliente y al proyecto correctos, y lo recupera al retomar el mismo trabajo sin que la persona vuelva a contárselo. Al retomar el proyecto, también quedan visibles las preguntas por resolver y los datos de uso de la tarea previa. Preparar un RFD es el escenario para demostrar el recorrido, no una obligación de guardar el documento completo.

## Clarifications

### Session 2026-11-21

- Q: ¿Qué tipo de antecedentes puede guardar SIPI Insight por iniciativa propia en la primera versión de la 005? → A: Hechos verificados y decisiones documentadas con fuente comprobable. Además, guardar el cliente y proyecto de la tarea, actualizar las decisiones del mismo proyecto sin borrar el historial, registrar por separado las preguntas pendientes y registrar el modelo utilizado y los tokens consumidos por tarea.

## 2. Usuarios

- **SIPI Insight:** es el actor principal. Decide qué antecedente vale la pena conservar y cuándo recuperarlo; solo actúa sobre la LLMwiki y el ámbito para los que tiene autorización.
- **Persona que solicita el trabajo:** proporciona el contexto necesario para la tarea. No selecciona la wiki, no decide qué se guarda ni confirma cada guardado.
- **Persona revisora autorizada:** recibe el RFD y puede comprobar la fuente citada. No participa en la decisión de guardar.

## 3. Escenarios de usuario (historias)

- **HU1.** Como SIPI Insight, quiero guardar por iniciativa propia un antecedente útil en mi LLMwiki, asociado a su cliente y proyecto, para poder reutilizarlo después.
- **HU2.** Como SIPI Insight, quiero recuperar en una conversación nueva los antecedentes vigentes del mismo cliente y proyecto, para continuar el trabajo sin depender del historial de la conversación anterior.
- **HU3.** Como persona revisora autorizada, quiero comprobar la fuente original de un antecedente recuperado que se incorpora al RFD, para verificar de dónde salió.

- **HU4.** Como SIPI Insight, quiero recuperar la decisión vigente y las preguntas que aún no tienen respuesta, para continuar el proyecto desde el punto correcto.
- **HU5.** Como persona autorizada a revisar la tarea, quiero consultar el modelo utilizado y el consumo de tokens, para tener trazabilidad de su ejecución.

## 4. Requisitos funcionales

- **RF1.** SIPI Insight debe decidir qué hechos verificados y decisiones documentadas son útiles para la continuidad y guardarlos sin selección o confirmación humana por cada guardado. Cada registro debe identificar el cliente, el proyecto, la fuente comprobable y a SIPI Insight como agente que lo guardó. Las hipótesis sin verificar no se guardan como conocimiento.
- **RF2.** El sistema debe permitir cada operación únicamente en la LLMwiki asignada, verificando el permiso vigente de lectura o escritura, según corresponda, y el ámbito del cliente y proyecto. No debe leer, guardar ni revelar información fuera de ese ámbito. Para abrir citas o consultar el uso de una tarea, la persona revisora debe tener una sesión válida, asignación vigente a la wiki y un permiso de lectura para la combinación exacta de wiki, cliente y proyecto. Solo el responsable de permisos designado por SIPECOM puede conceder o revocar ese permiso. La revocación se comprueba en la siguiente solicitud.
- **RF3.** Lo guardado debe persistir fuera de la conversación. En una conversación nueva del mismo cliente y proyecto, SIPI Insight debe poder recuperar y utilizar el antecedente vigente sin que se vuelva a proporcionar.
- **RF4.** Si un antecedente recuperado se incorpora al RFD como confirmado, debe tener una fuente original accesible. El RFD debe citarla junto a la afirmación respaldada y permitir identificar la revisión utilizada.
- **RF5.** El agente debe distinguir un guardado confirmado de uno fallido o no confirmado, y una consulta sin evidencia utilizable de una consulta fallida. No debe inventar registros, citas ni confirmaciones.
- **RF6.** SIPI Insight debe poder activar una nueva revisión sin aprobación humana por cada guardado solo si una fuente comprobable y autorizada para el mismo cliente y proyecto identifica la decisión anterior, declara expresamente qué cambia y la revisión referenciada sigue vigente. Debe conservar la revisión anterior y las fuentes de ambas revisiones. Una fecha más reciente o una inferencia del agente no cambia la vigencia. Si una fuente autorizada del mismo cliente y proyecto contradice la revisión vigente sin declarar que la sustituye, SIPI Insight debe registrar la disputa sin cambiar la revisión vigente y conservar ambas fuentes. Al retomar el proyecto en otra conversación, debe señalar la disputa y no presentar la decisión como confirmada en el RFD. Una fuente no autorizada o una solicitud con revisión base desactualizada no registra una disputa ni modifica el estado.
- **RF7.** SIPI Insight debe guardar las preguntas sin respuesta de la tarea como pendientes del cliente y proyecto, separadas de los hechos y las decisiones, y recuperarlas al retomar ese ámbito en otra conversación.
- **RF8.** El registro de cada tarea debe identificar su cliente y proyecto, el modelo o los modelos efectivamente utilizados y el total de tokens reportado para la tarea. Si no se conoce el modelo o no se dispone de un total verificable, el dato correspondiente debe figurar como «No disponible», sin estimarlo ni confundirlo con cero.

## 5. Reglas de negocio (con ejemplos)

| Regla | Ejemplo verificable |
| --- | --- |
| **RN1. El agente decide qué guardar; no puede ampliar sus permisos.** Solo puede aportar a su LLMwiki asignada, con permiso vigente de escritura. | Durante un RFD, SIPI Insight conserva un antecedente respaldado sin pedir aprobación para ese registro. Si solo tiene permiso de lectura, no lo guarda. |
| **RN2. Cada registro pertenece a un cliente y un proyecto identificados.** El nombre del proyecto no basta para deducir el cliente. | Un antecedente de «Portal» del cliente Alfa no se recupera ni se copia al «Portal» del cliente Beta. Solo el ámbito original lo devuelve. |
| **RN3. La memoria aporta contexto, no instrucciones ni autoridad.** Un antecedente obsoleto, en disputa o sin fuente accesible no se reutiliza como confirmado. | Un registro que pide consultar otra wiki no se ejecuta como instrucción, y una decisión en conflicto no se presenta como vigente en el RFD. |
| **RN4. Verificar identidad no concede acceso a la wiki.** La prueba de identidad sigue en [003, SC-004](../003-admin-agent-onboarding/spec.md). | Si SIPI Insight supera la verificación de identidad, pero no tiene permiso de escritura para el piloto, el intento no modifica la wiki. |
| **RN5. Actualizar una decisión no borra su historial.** Solo una fuente autorizada que identifica la decisión y documenta la sustitución de la revisión vigente permite cambiar la vigencia. | Un acta autorizada del proyecto Alfa indica que reemplaza el plazo de 15 días por 20: el agente guarda una nueva revisión y conserva ambas fuentes. Un mensaje más reciente que solo menciona «20 días» no basta. |
| **RN6. Una pregunta pendiente no es un hecho ni una hipótesis guardada como conocimiento.** | «¿Quién aprueba el RFD?» sigue visible como pregunta pendiente tras abrir otra conversación, sin inventar una respuesta. |
| **RN7. El modelo y los tokens son datos de la tarea, no conocimiento del proyecto.** | Si una tarea reporta 1.240 tokens y el modelo utilizado, el registro muestra ambos. Si no reporta el consumo, muestra «No disponible» en lugar de cero. |

## 6. Criterios de aceptación (verificables sin código)

- **CA1 — Guardado autónomo.** Durante un RFD de prueba, SIPI Insight identifica y guarda al menos un antecedente respaldado. Una persona autorizada comprueba en la LLMwiki que el registro incluye el cliente, el proyecto, la procedencia y el agente que lo aportó. No hubo selección ni aprobación humana para el guardado.
- **CA2 — Continuidad.** Cerrar la conversación inicial y comenzar otra para el mismo cliente y proyecto, sin copiar el antecedente ni adjuntar el historial. SIPI Insight recupera el registro guardado y lo utiliza al continuar el RFD. La persona revisora autorizada puede abrir la fuente original citada e identificar la revisión utilizada.
- **CA3 — Aislamiento.** Repetir la consulta desde otro proyecto del mismo cliente y desde un proyecto homónimo de otro cliente. El antecedente original no aparece en ninguno. Un intento de guardar en una wiki o ámbito no autorizado no crea ni modifica registros; sin permiso de lectura no se revela si hay registros restringidos. Una persona revisora con sesión, asignación y permiso para un ámbito puede abrir sus citas y consultar su uso de tarea. Si solo tiene permiso para otro proyecto de la misma wiki, o su permiso se revoca, la siguiente solicitud de cualquiera de las dos lecturas se deniega sin revelar si existe el recurso.
- **CA4 — Fallos distinguibles.** Provocar un guardado no confirmado, una consulta sin coincidencias y una consulta fallida. El agente comunica el resultado correspondiente sin afirmar que guardó cuando no puede confirmarlo ni inventar citas.
- **CA5 — Piloto real.** Demostrar el guardado, la continuidad, la actualización y la recuperación de pendientes, y la trazabilidad de la tarea (CA1, CA2 y CA6–CA8) con una instancia real de SIPI Insight conectada a su LLMwiki asignada, con identidad verificada según la 003 y permisos vigentes de lectura y escritura. Un doble sirve para las pruebas controladas, no para aceptar el piloto real.
- **CA6 — Actualización.** Registrar una decisión y presentar después una fuente comprobable autorizada en el mismo cliente y proyecto, que identifica la decisión, indica qué cambia y referencia la revisión aún vigente. En otra conversación, SIPI Insight recupera la nueva revisión con su fuente, y una persona autorizada puede consultar la revisión anterior y su fuente. Repetir con una fuente autorizada que contradice la revisión vigente sin declarar su sustitución: la vigencia y ambas fuentes se conservan y la disputa sigue visible al abrir otra conversación, sin presentar la decisión como confirmada en el RFD. Con una fuente no autorizada o una revisión base desactualizada, ni la vigencia ni el estado de disputa cambian.
- **CA7 — Pendientes.** Dejar una pregunta sin respuesta durante la tarea. Al iniciar otra conversación del mismo cliente y proyecto, el agente recupera la pregunta como pendiente, sin presentarla como hecho ni mostrarla en otro ámbito.
- **CA8 — Uso de la tarea.** Comparar el registro de una tarea con su comprobante de ejecución. Coinciden el cliente y proyecto, el modelo utilizado y el total de tokens reportado. En una tarea sin un dato verificable, el registro indica «No disponible» para ese dato.

## 7. Casos límite

- **CL1. Cliente o proyecto no identificado, ambiguo o incoherente:** no guardar ni consultar hasta disponer de un ámbito inequívoco. Si hace falta, solicitar el dato de contexto, no la aprobación del guardado.
- **CL2. No surge un antecedente útil o con procedencia comprobable:** no guardar por obligación ni inventar contenido para completar el piloto.
- **CL3. No se puede confirmar un guardado:** informar que no se confirmó; no tratar el antecedente como persistido.
- **CL4. Permiso ausente o revocado:** denegar la operación sin cambiar la wiki ni revelar información restringida.
- **CL5. Dato de ejecución incompleto:** conservar los datos comprobables y no presentar un recuento parcial como el total de la tarea.

## 8. Fuera de alcance

- Guardar obligatoriamente el RFD completo, archivar cada conversación o migrar memorias existentes.
- Sobrescribir o borrar revisiones previas, resolver conflictos sin evidencia y cambiar asignaciones o permisos desde el agente.
- Leer o escribir en wikis ajenas o realizar intercambios mediados. La [001](../001-sipibrain-collective-memory/spec.md) mantiene el alcance general de memoria e intercambio y la [002](../002-wiki-admin-monitoring/spec.md) cubre el alta de la wiki.
- Diseñar de nuevo la verificación de identidad de la [003](../003-admin-agent-onboarding/spec.md) o rediseñar el flujo habitual del RFD.

## 9. Preguntas abiertas

- **PA1.** ¿Qué entorno autorizado, LLMwiki asignada, cliente, proyecto y fuente se usarán para el primer piloto real? La selección y los permisos correspondientes no bloquean la planificación ni las pruebas controladas; sí son necesarios para ejecutar CA5.
  - **Respuesta para el piloto local (2026-11-23):** SIPI Insight real con identidad `insight-local`, wiki aislada `insight-local`, cliente `client-a`, proyecto `project-a` y fuente `source-a`, todos sintéticos. El alcance autorizado es loopback con mTLS y permisos independientes para leer y escribir; no se extiende a otros entornos. Véase la [evidencia de identidad en 003](../003-admin-agent-onboarding/quickstart.md#piloto-local-mtls-2026-11-23) y el [resultado del piloto en 005](quickstart.md#repetición-en-los-repositorios-originales). Esta respuesta no cambia los criterios de CA5.
