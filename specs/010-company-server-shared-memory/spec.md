# Feature Specification: SIPI Brain como memoria compartida de la empresa

**Feature Branch**: `010-company-server-shared-memory`

**Created**: 2026-12-09

**Status**: Draft

**Input**: User description: "SIPI Brain como corazón del contexto de la empresa, desplegado junto con SIPI Nexus en un mismo servidor interno de Sipecom: acceso web de las personas por la red interna, agentes que entran solo por Nexus (CLI de programadores, agentes con IP y puerto, agentes de Foundry), edición simultánea sin pérdida de cambios, reutilización de conocimiento de dominio desde la DepthWiki privada hacia las LLMwikis de cada empresa, DepthWiki global con los flujos generales de Sipecom y agrupación automática de contextos."

## Clarifications

### Session 2026-12-09

- Q: ¿Cómo deben iniciar sesión las personas en la web de SIPI Brain dentro de la empresa? → A: Con usuario y contraseña propios de SIPI Brain, creados por un administrador.
- Q: ¿Cómo deben llegar los agentes de Foundry desde la nube hasta SIPI Nexus? → A: Foundry queda para una segunda entrega; la primera cubre las líneas de comandos y los agentes de la red interna.
- Q: ¿Quién debe aprobar que un proceso aprendido en una empresa se reutilice en otra? → A: Una persona con el rol de aprobación de SIPI Brain en la capa LLMwiki, que es quien aprueba el acceso a cada empresa. No existen encargados propios por empresa.
- Q: Cuando un programador agrega conocimiento desde su línea de comandos, ¿los demás lo ven de inmediato o tras una revisión? → A: De inmediato, marcado como «sin revisar» hasta que alguien lo confirme.
- Q: ¿Quién puede confirmar un aporte «sin revisar» y resolver un conflicto? → A: Todos los programadores tienen permiso de escritura (interpretación: cualquiera de ellos puede confirmar y resolver, incluido el autor). Mientras trabajan en su línea de comandos, SIPI Nexus capta automáticamente el contexto relevante del proyecto y lo lleva a SIPI Brain, que lo guarda en la empresa y el grupo correspondientes.
- Q: ¿Cómo debe saber SIPI Nexus a qué empresa pertenece el trabajo que un programador hace en su línea de comandos? → A: Por el RFD asignado, que está en la carpeta `docs/` del repositorio. La conexión MCP de Nexus lo lee, extrae lo esencial (empresa y proyecto) y con eso confirma el destino.
- Q: ¿Dejamos el MCP de Nexus como la única conexión MCP, sin crear uno propio para SIPI Brain? → A: Sí. Solo el MCP de Nexus, al que se le añade la lectura del RFD.
- Q: ¿Qué debe guardar SIPI Brain de lo que pasa en la sesión de un programador? → A: Solo resúmenes cortos de decisiones, soluciones a problemas y reglas de negocio.
- Q: Si SIPI Brain no responde mientras un programador trabaja, ¿qué pasa con lo que Nexus captó? → A: Nexus lo guarda en el servidor hasta 24 horas y reintenta automáticamente.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Acceso de las personas desde la red de la empresa (Priority: P1)

Un administrador instala SIPI Brain junto con SIPI Nexus en un servidor interno. Los programadores abren la web desde sus equipos, con conexión cifrada, e inician sesión.

**Why this priority**: Sin esto el producto solo sirve a quien está sentado frente al servidor.

**Independent Test**: Instalar en un servidor limpio, reiniciarlo y entrar desde otro equipo de la red.

**Acceptance Scenarios**:

1. **Given** un servidor con los requisitos previos, **When** el administrador ejecuta la instalación, **Then** el servicio queda disponible y arranca solo tras reiniciar.
2. **Given** un programador con cuenta, **When** abre la dirección interna desde su equipo, **Then** inicia sesión por conexión cifrada y ve solo las wikis que tiene autorizadas.
3. **Given** un intento de acceso sin cifrado o desde una dirección no autorizada, **When** llega al servidor, **Then** se rechaza sin revelar información.

---

### User Story 2 - Entradas para agentes, todas por SIPI Nexus (Priority: P1)

Los agentes consultan y alimentan la memoria desde dos orígenes en la primera entrega: la herramienta de línea de comandos de un programador y un agente alojado en una dirección y puerto de la red interna. Los agentes de Foundry se añaden en una segunda entrega. Todos pasan por SIPI Nexus.

**Why this priority**: Es lo que convierte a SIPI Brain en la fuente de contexto de la empresa.

**Independent Test**: Registrar un agente de cada tipo de la primera entrega, pedir contexto permitido y contexto prohibido, y revisar el registro.

**Acceptance Scenarios**:

1. **Given** un agente registrado y autorizado de cualquiera de los tipos admitidos, **When** pide contexto con un propósito aprobado, **Then** lo recibe con referencias a sus fuentes.
2. **Given** un agente sin autorización, **When** pide contexto, **Then** recibe una denegación que no revela si la información existe.
3. **Given** un agente que intenta llegar a SIPI Brain sin pasar por Nexus, **When** se conecta desde la red, **Then** no obtiene acceso.
4. **Given** que Nexus no está disponible, **When** un agente pide contexto, **Then** recibe un error claro, y las personas siguen usando la web.

---

### User Story 3 - Dos programadores alimentan la misma memoria sin pisarse (Priority: P1)

Dos programadores trabajan a la vez, cada uno con su línea de comandos, sobre la misma memoria. Mientras trabajan, SIPI Nexus capta el contexto relevante del proyecto y SIPI Brain lo guarda en la empresa que corresponde. Ambos agregan y editan sin perder lo del otro.

**Why this priority**: Una memoria compartida que pierde cambios deja de ser confiable.

**Independent Test**: Lanzar escrituras simultáneas desde dos clientes sobre registros distintos y sobre el mismo registro.

**Acceptance Scenarios**:

1. **Given** dos programadores que agregan conocimiento distinto, **When** envían a la vez, **Then** ambos aportes quedan guardados con su autor y visibles de inmediato para quienes tengan permiso, marcados como «sin revisar».
2. **Given** dos programadores que editan la misma versión de un registro, **When** el segundo envía, **Then** no sobrescribe al primero: se crea un conflicto visible que conserva ambas propuestas.
3. **Given** un conflicto abierto, **When** una persona autorizada lo resuelve, **Then** queda una versión vigente y el historial conserva las dos.
4. **Given** un envío reintentado por un corte de red, **When** llega dos veces, **Then** se registra una sola vez.
5. **Given** un programador trabajando en un repositorio cuyo RFD, en `docs/`, identifica la empresa y el proyecto, **When** surge contexto relevante en su sesión, **Then** queda guardado en esa empresa sin que tenga que pedirlo, con su autor y marcado como «sin revisar».
6. **Given** contexto cuya empresa no puede determinarse con certeza, **When** Nexus lo envía, **Then** no se guarda en ninguna empresa.

---

### User Story 4 - Reutilizar conocimiento de un dominio entre empresas (Priority: P2)

La DepthWiki privada de un agente acumula procesos de un dominio, por ejemplo banca. Una persona autorizada propone un proceso reutilizable y, tras la aprobación de quien tiene el rol de aprobación de SIPI Brain, se incorpora a la LLMwiki de otra empresa sin llevar datos de la empresa de origen.

**Why this priority**: Es el diferenciador del producto, pero depende de que el acceso y la escritura compartida funcionen.

**Independent Test**: Crear un proceso a partir de la empresa A, aprobarlo y aplicarlo en la empresa B; verificar que no aparece ningún dato de A.

**Acceptance Scenarios**:

1. **Given** experiencias acumuladas en una DepthWiki privada, **When** se propone un proceso reutilizable, **Then** la propuesta muestra el contenido exacto que se compartiría, sin datos identificativos de la empresa de origen.
2. **Given** una propuesta aprobada, **When** se aplica en la LLMwiki de otra empresa, **Then** queda registrada su procedencia y quién la aprobó, sin exponer contenido de origen.
3. **Given** una propuesta rechazada o sin aprobar, **When** otra empresa consulta, **Then** no la ve.
4. **Given** un flujo general de Sipecom aprobado para la DepthWiki global, **When** cualquier agente autorizado lo consulta, **Then** lo recibe como contexto, no como instrucción ni permiso.

---

### User Story 5 - Ver cómo se agrupan los contextos (Priority: P3)

Una persona ve el conocimiento agrupado automáticamente por afinidad, para entender qué temas se están formando y cuáles podrían convertirse en procesos reutilizables.

**Why this priority**: Aporta visibilidad; nada depende de ello.

**Independent Test**: Cargar registros de dos temas claramente distintos y comprobar que aparecen en grupos separados.

**Acceptance Scenarios**:

1. **Given** conocimiento de varios temas, **When** la persona abre la vista de grupos, **Then** ve cada grupo con un nombre descriptivo y sus registros.
2. **Given** una persona sin permiso sobre una empresa, **When** abre la vista, **Then** los registros de esa empresa no aparecen ni influyen en nombres o conteos.
3. **Given** conocimiento nuevo, **When** se actualiza la agrupación, **Then** los registros originales no se modifican.

### Edge Cases

- El certificado del servidor vence o no es de confianza para un equipo.
- La instalación se ejecuta sobre un servidor que ya tiene una versión y datos.
- Un agente pierde su autorización mientras tiene una solicitud en curso.
- Un tercer envío llega mientras un conflicto sigue sin resolver.
- SIPI Brain sigue sin responder pasadas las 24 horas de reintentos.
- Un proceso reutilizable aprobado queda obsoleto o se descubre que contiene un dato de la empresa de origen: debe poder retirarse.
- Un grupo contiene un solo registro, o no hay datos suficientes para agrupar.

## Requirements *(mandatory)*

### Functional Requirements

**Despliegue y acceso**

- **FR-001**: Un administrador DEBE poder instalar y actualizar SIPI Brain como servicio permanente en un servidor interno sin perder datos.
- **FR-002**: Las personas DEBEN poder usar la web desde la red de la empresa únicamente por conexión cifrada.
- **FR-003**: El sistema DEBE aceptar solo las direcciones de acceso que el administrador haya declarado.
- **FR-004**: Cada persona DEBE autenticarse con usuario y contraseña propios de SIPI Brain, creados por un administrador, y ver solo lo que sus permisos permiten; los intentos fallidos repetidos DEBEN limitarse.
- **FR-005**: La instalación NO DEBE guardar contraseñas ni claves en el repositorio ni mostrarlas en registros.

**Agentes**

- **FR-006**: Los agentes DEBEN acceder exclusivamente a través de SIPI Nexus; SIPI Brain NO DEBE ofrecerles acceso directo desde la red ni una conexión MCP propia. La conexión MCP de Nexus es la única.
- **FR-007**: La primera entrega DEBE admitir dos tipos de entrada: línea de comandos de un programador y agente con dirección y puerto en la red interna. La entrada de agentes de Foundry queda para una segunda entrega y está fuera del alcance de la primera.
- **FR-008**: Cada solicitud DEBE identificar al solicitante, y para la línea de comandos también a la persona responsable. Cada credencial de línea de comandos DEBE estar vinculada por un administrador a un único usuario de SIPI Brain; sin ese vínculo no se aceptan aportes. **Sustituido el 2026-12-11 por la [especificación 013](../013-cli-user-memory/spec.md):** la persona se identifica por el correo que declara el CLI, asociado a un usuario por un administrador.
- **FR-009**: Solicitar NO equivale a autorizar: sin autorización comprobable no se entrega información.
- **FR-010**: Un administrador DEBE poder registrar, suspender y revocar cualquier agente, con efecto inmediato en solicitudes nuevas.
- **FR-011**: Cada intercambio DEBE registrar solicitante, origen, destinatario, propósito, decisión y referencias, sin copiar contenido ajeno.

**Escritura compartida**

- **FR-012**: Dos o más personas o agentes autorizados DEBEN poder escribir a la vez en la misma memoria.
- **FR-013**: Desde la web y desde la línea de comandos se DEBE poder editar un registro existente indicando la versión de partida. Una edición basada en una versión desactualizada NO DEBE sobrescribir; DEBE generar un conflicto que conserve todas las propuestas.
- **FR-014**: Los conflictos DEBEN poder consultarse y resolverse desde la web y desde la línea de comandos por cualquier programador con permiso de escritura.
- **FR-015**: Un envío repetido DEBE registrarse una sola vez.
- **FR-023**: Todo aporte nuevo DEBE ser visible de inmediato para quienes tengan permiso y DEBE mostrarse como «sin revisar», tanto en la web como a los agentes, hasta que una persona lo confirme.
- **FR-024**: Todos los programadores DEBEN tener permiso de escritura en las empresas a las que se les haya aprobado el acceso, y cualquiera de ellos puede confirmar aportes.
- **FR-029**: Todo aporte guardado o editado DEBE quedar disponible como contexto para los agentes autorizados, siempre en su versión vigente.
- **FR-025**: SIPI Nexus DEBE captar automáticamente, de las sesiones de línea de comandos, solo resúmenes cortos de decisiones, soluciones a problemas y reglas de negocio (nunca la conversación completa ni código fuente), y SIPI Brain DEBE guardarlo en la empresa del proyecto. Su agrupación por contexto es posterior (FR-021).
- **FR-027**: SIPI Nexus DEBE determinar la empresa y el proyecto a partir del RFD ubicado en la carpeta `docs/` del repositorio, extrayendo solo lo esencial. Sin RFD, con un RFD que no los identifique o con varios que se contradigan, no se guarda nada y se avisa al programador. El RFD NO concede permisos: la persona debe tener ya aprobado el acceso a esa empresa.
- **FR-028**: Si SIPI Brain no responde, SIPI Nexus DEBE conservar lo captado en el servidor un máximo de 24 horas y reintentar automáticamente, sin duplicados. Antes de entregar DEBE comprobar de nuevo el permiso; pasado el plazo, lo elimina y avisa al programador.
- **FR-026**: La captura automática NO DEBE guardar secretos ni datos innecesarios; si la empresa no puede determinarse con certeza, NO DEBE guardar nada. El programador DEBE poder ver lo capturado y retirarlo.
- **FR-030**: Un agente DEBE poder consultar, a través de SIPI Nexus, las reglas de memoria vigentes antes de guardar: qué se guarda, qué no se guarda, el tamaño máximo y qué ocurre sin RFD. Las reglas se definen en SIPI Brain y SIPI Nexus solo las entrega; no incluyen datos de ninguna empresa.

**Capas de conocimiento**

- **FR-016**: Cada empresa DEBE mantener su LLMwiki aislada.
- **FR-017**: La DepthWiki privada de un agente DEBE poder acumular conocimiento de un dominio a partir de su experiencia.
- **FR-018**: Pasar un proceso desde una DepthWiki privada a la LLMwiki de otra empresa DEBE requerir que una persona con el rol de aprobación de SIPI Brain en la capa LLMwiki, apruebe el contenido exacto y la empresa de destino. El rol es único para todas las empresas y aprueba también el acceso a cada una.
- **FR-019**: Un proceso compartido NO DEBE contener datos identificativos de la empresa de origen y DEBE poder retirarse.
- **FR-020**: La DepthWiki global DEBE contener solo flujos generales de Sipecom publicados con aprobación.

**Agrupación**

- **FR-021**: El sistema DEBE agrupar automáticamente el conocimiento por afinidad y asignar a cada grupo un nombre descriptivo.
- **FR-022**: La agrupación DEBE respetar los permisos de quien la consulta y NO DEBE modificar el conocimiento ni conceder acceso.

### Key Entities

- **Persona**: programador o administrador con cuenta y permisos.
- **Rol de aprobación (LLMwiki)**: rol interno de SIPI Brain, común a todas las empresas, que aprueba el acceso a cada una y los procesos reutilizables que entran en ellas.
- **Agente**: cliente automático con tipo de entrada, identidad, responsable y estado de autorización.
- **Wiki de empresa (LLMwiki)**: conocimiento aislado de una empresa, con fuentes y versiones.
- **DepthWiki privada**: experiencia acumulada por un agente.
- **Proceso reutilizable**: conocimiento depurado propuesto para otras empresas, con procedencia, aprobación y vigencia.
- **DepthWiki global**: flujos generales de Sipecom aprobados.
- **Conflicto de edición**: propuestas incompatibles sobre un mismo registro y su resolución.
- **Grupo de contexto**: conjunto de registros afines, derivado y recalculable.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un administrador completa la instalación en un servidor preparado en menos de 30 minutos siguiendo solo la guía.
- **SC-002**: Tras reiniciar el servidor, el servicio vuelve a estar disponible en menos de 5 minutos sin intervención.
- **SC-003**: Los dos tipos de agente de la primera entrega obtienen contexto autorizado, y el 100 % de las solicitudes no autorizadas se deniega.
- **SC-004**: En 100 ediciones simultáneas de prueba no se pierde ningún aporte.
- **SC-005**: 20 usuarios concurrentes consultan con el 95 % de las respuestas en menos de 3 segundos.
- **SC-006**: En las pruebas de reutilización entre dos empresas aparece 0 datos de la empresa de origen en la de destino.
- **SC-008**: En las pruebas de captura automática, 0 secretos quedan almacenados y 0 aportes terminan en una empresa equivocada.
- **SC-007**: Una persona identifica a qué tema pertenece un registro usando la vista de grupos en menos de 1 minuto.

## Assumptions

- SIPI Brain y SIPI Nexus se ejecutan en el mismo servidor Windows, accesible solo desde la red interna (no desde internet). La vía de red para agentes de Foundry se decidirá en la segunda entrega.
- El certificado para la conexión cifrada lo proporciona la empresa.
- Se reutilizan las cuentas, permisos, versiones, conflictos y aprobaciones que ya existen en SIPI Brain.
- Los cambios necesarios en SIPI Nexus se desarrollan en su propio repositorio; esta especificación define el comportamiento esperado.
- El procesamiento de la agrupación ocurre dentro del servidor, sin enviar conocimiento a servicios externos.
- Hasta que SIPECOM apruebe las políticas de datos que exige la constitución, las pruebas usan datos sintéticos.
- La entrega es por historias: primero P1 (1 a 3), después P2 y P3.
