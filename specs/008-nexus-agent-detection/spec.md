# Feature Specification: Detección de agentes desde SIPI Nexus (reemplazo de Manage Assignments)

**Feature Branch**: `008-nexus-agent-detection` (identificador de directorio Spec Kit: `003-nexus-agent-detection`)

**Created**: 2026-12-08

**Status**: Draft

**Input**: Descripción del usuario: «los agentes que SIPI brain detecta los agentes que estan dentro de sipi-nexus eso debe ser una regla que cambia lo que previamente habiamos dialogado y MAnage Assignments ya no funcionaria sino un detect para sipinexus C:\Users\kfernandez\projects\sipe-sipi-nexus junto con es configuracion puede ver los agentes».

### Cambio de regla respecto a especificaciones previas (`001` y `002`)

Esta especificación modifica explícitamente la regla previa de administración manual de wikis (`Manage assignments`) definida en `specs/001-sipibrain-collective-memory/spec.md` y heredada por `specs/002-layered-memory-ui/spec.md`:

- **Regla sustituida**: Anteriormente, SIPI-brain mantenía un catálogo estático propio de agentes y exigía que un administrador asignara manualmente cada wiki a cada programador mediante la sección «Manage assignments».
- **Nueva regla**: **SIPI Nexus es la fuente autorizada de catálogo de agentes**. SIPI-brain ya no ofrece «Manage assignments»; en su lugar incorpora una sección de configuración y detección de SIPI Nexus («Detectar en SIPI Nexus») que lee los agentes registrados en la instancia configurada de SIPI Nexus (por ejemplo, la configuración local de `sipe-sipi-nexus`) y refleja dichos agentes en el mapa visual por cuadros de SIPI-brain, creando o vinculando el espacio lógico de memoria (`LLMWiki` y `DepthWiki privado`) correspondiente a cada agente detectado, sin leer ni exponer jamás credenciales o huellas secretas de los agentes.

Esta nueva regla **no deroga** los principios constitucionales de SIPI-brain: cada agente mantiene su memoria aislada, los secretos locales continúan excluidos, las fuentes originales no se destruyen y los intercambios entre agentes siguen sujetos a autorización verificable.

## Clarifications

### Session 2026-12-08

- Q: Al retirar «Manage assignments» y detectar los tres tipos registrados en SIPI Nexus (`a2a`, `foundry` y `cli`), ¿qué regla de acceso humano debe aplicar sobre los agentes detectados en la interfaz de SIPI-brain? → A: Opción A. Todos los usuarios autenticados ven automáticamente en el mapa los tres tipos de entidades detectados desde SIPI Nexus (`a2a`, `foundry` y `cli`) junto con su `DepthWiki privado` y `DepthWiki global`, mientras que los compartimentos privados dentro de `LLMWiki` siguen exigiendo permiso empresarial explícito (`001 FR-014`).
- Q: Cuando un agente previamente detectado se revoca o desaparece en SIPI Nexus (o figura como `foundry` con conexión no disponible), ¿cómo debe mostrarse en el mapa por cuadros mientras se conserva su memoria histórica? → A: Opción A. El mapa principal muestra por defecto las entidades vigentes de SIPI Nexus (`a2a` y `cli` activos, y `foundry` con indicador «Conexión no disponible»); los agentes revocados o ausentes en Nexus se ocultan por defecto y pueden consultarse en modo solo lectura mediante un filtro explícito («Mostrar revocados/inactivos»), bloqueando nuevas escrituras y conservando intactas sus fuentes originales e historial.
- Q: ¿Quién debe poder configurar la ubicación de SIPI Nexus y cómo debe dispararse la detección de agentes? → A: Opción A. Únicamente el administrador puede configurar o modificar la ubicación/origen de SIPI Nexus y ejecutar el diagnóstico en «Detectar en SIPI Nexus»; una vez guardada una configuración válida, abrir o actualizar el mapa sincroniza automáticamente los agentes detectados. Los programadores no pueden alterar la configuración de origen y ven el estado de última detección en solo lectura.
- Q: Al configurar la carpeta local de SIPI Nexus, ¿SIPI-brain debe detectar leyendo directamente la configuración y registro local sin exigir que el servidor de Nexus esté encendido o consultando solo al servicio en marcha? → A: Opción A. Lectura local en modo solo lectura directamente desde la carpeta/configuración local de SIPI Nexus (admitiendo opcionalmente indicar un directorio de datos específico de Nexus si difiere del predeterminado), sin exigir que el servicio de Nexus esté en ejecución ni almacenar tokens de red de Nexus en SIPI-brain.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Configurar el origen de SIPI Nexus y detectar agentes registrados (Priority: P1)

Como responsable autorizado de SIPI-brain, quiero reemplazar «Manage assignments» por una opción de configuración y detección de SIPI Nexus donde pueda indicar la ubicación/configuración de SIPI Nexus y ejecutar una detección, para que SIPI-brain descubra automáticamente todos los agentes registrados en SIPI Nexus sin darlos de alta manualmente.

**Why this priority**: Establece la nueva regla fundamental de arquitectura: SIPI-brain deja de inventar o administrar manualmente su propio catálogo de agentes y pasa a detectar directamente los agentes declarados en SIPI Nexus.

**Independent Test**: Configurar una ubicación válida de SIPI Nexus con tres agentes registrados de prueba (con distintos tipos de conexión y uno con dirección/puerto explícito), ejecutar «Detectar en SIPI Nexus» y verificar que SIPI-brain informa los agentes detectados con su identidad, nombre, tipo de conexión y estado, sin exponer ninguna credencial ni huella secreta y sin que exista la vista «Manage assignments».

**Acceptance Scenarios**:

1. **Given** la interfaz autenticada de SIPI-brain, **When** el usuario inspecciona la navegación principal, **Then** la sección «Manage assignments» ya no existe y en su lugar se muestra la opción de configuración y detección de SIPI Nexus.
2. **Given** una configuración válida apuntando a una instancia local de SIPI Nexus con agentes registrados, **When** se ejecuta la detección de agentes, **Then** SIPI-brain descubre todos los agentes presentes en SIPI Nexus (identidad, nombre visible, tipo de conexión, puerto o dirección cuando corresponda y estado de vigencia) y muestra el resumen de agentes detectados sin revelar credenciales ni huellas.
3. **Given** una ruta o configuración de SIPI Nexus inexistente, ilegible o sin registro de agentes válido, **When** el administrador ejecuta la detección, **Then** SIPI-brain informa un diagnóstico claro del fallo sin inventar agentes, sin borrar memoria previa y sin exponer datos internos sensibles.
4. **Given** un programador sin rol de administrador, **When** intenta modificar la configuración de ubicación de SIPI Nexus o ejecutar una detección administrativa, **Then** la operación se deniega y la configuración vigente permanece sin cambios.

---

### User Story 2 - Visualizar en el mapa por cuadros los agentes detectados desde SIPI Nexus (Priority: P1)

Como usuario de SIPI-brain, quiero que los agentes detectados desde SIPI Nexus aparezcan directamente como columnas en el mapa visual por cuadros (cada uno con su identidad, puerto/tipo de conexión, su `LLMWiki` y su `DepthWiki privado`), para explorar y trabajar con la memoria de los agentes reales de la fábrica agéntica.

**Why this priority**: Conecta la detección desde SIPI Nexus con la vista principal por cuadros (`002`), haciendo visible de inmediato la memoria asociada a cada agente detectado.

**Independent Test**: Tras detectar dos nuevos agentes registrados en SIPI Nexus, abrir el mapa visual por cuadros y comprobar que ambos aparecen como columnas independientes con sus cuadros `LLMWiki` y `DepthWiki privado` listos para inspeccionar, conservando la separación estricta entre agentes y la exclusión de secretos.

**Acceptance Scenarios**:

1. **Given** agentes activos detectados desde SIPI Nexus, **When** un usuario autorizado abre el mapa de capas de memoria, **Then** visualiza una columna por cada agente detectado con su identidad, puerto o estado de conexión, su cuadro `LLMWiki` y su cuadro `DepthWiki privado`, sobre el cuadro transversal `DepthWiki global`.
2. **Given** un agente nuevo registrado en SIPI Nexus que antes no existía en SIPI-brain, **When** se vuelve a ejecutar la detección, **Then** SIPI-brain incorpora el nuevo agente con su espacio lógico de `LLMWiki` y `DepthWiki privado` vacío (sin mezclar registros de otros agentes ni alterar permisos empresariales previos).
3. **Given** un agente de SIPI Nexus sin puerto explícito (por ejemplo un agente de tipo CLI o sin dirección configurada), **When** se muestra en el mapa por cuadros, **Then** indica claramente su tipo de conexión y ausencia de puerto sin inventar un número de puerto.

---

### User Story 3 - Reflejar cambios y revocaciones de agentes desde SIPI Nexus sin perder memoria (Priority: P2)

Como responsable de SIPI-brain, quiero que al volver a detectar sobre SIPI Nexus se reflejen los cambios en nombre, tipo de conexión o revocación de agentes sin perder nunca el historial ni las fuentes originales ya guardadas en SIPI-brain, para mantener coherencia con el plano de control sin comprometer la trazabilidad.

**Why this priority**: En SIPI Nexus los agentes pueden actualizarse o revocarse en cualquier momento; SIPI-brain debe mantenerse sincronizado sin violar la preservación constitucional de fuentes originales e historial.

**Independent Test**: Detectar un agente activo, guardar una entrada ficticia en su memoria, revocar ese agente en SIPI Nexus y ejecutar una nueva detección; verificar que SIPI-brain refleja el cambio de estado conforme a la política acordada y conserva intacta la memoria histórica sin eliminación silenciosa.

**Acceptance Scenarios**:

1. **Given** un agente previamente detectado con conocimiento guardado en SIPI-brain, **When** se modifica su nombre o dirección en SIPI Nexus y se ejecuta una nueva detección, **Then** SIPI-brain actualiza los metadatos del agente conservando toda su memoria e historial previos.
2. **Given** un agente previamente detectado que posteriormente es revocado o deja de estar activo en SIPI Nexus, **When** se ejecuta una nueva detección, **Then** SIPI-brain conserva intactas sus fuentes originales y registros históricos, lo oculta de la vista activa por defecto y permite consultarlo en modo solo lectura mediante el filtro «Mostrar revocados/inactivos», impidiendo nuevas aportaciones o intercambios activos para ese agente.
3. **Given** una detección ejecutada dos veces seguidas sin cambios en SIPI Nexus, **When** finaliza la segunda ejecución, **Then** el resultado es idempotente: no se duplican agentes ni espacios de memoria.

---

### Edge Cases

- **SIPI Nexus sin agentes registrados aún**: la detección se completa con éxito informando explícitamente que existen 0 agentes registrados en SIPI Nexus, sin inventar agentes ficticios.
- **Agente en estado no disponible (por ejemplo, tipo Foundry en SIPI Nexus)**: se detecta su identidad y tipo indicando que su conexión no está disponible, sin asumir ni simular conectividad.
- **Credenciales o huellas presentes en el origen de SIPI Nexus**: SIPI-brain lee únicamente metadatos de catálogo necesarios (identidad, nombre, tipo de conexión, dirección/puerto y estado de revocación) y nunca importa, almacena ni muestra credenciales ni huellas criptográficas.
- **Ubicación de SIPI Nexus mal configurada o inaccesible**: la detección falla de forma controlada con un mensaje comprensible y conserva el último estado válido de memoria en SIPI-brain sin corromper datos.
- **Agentes legados del piloto anterior que no existen en SIPI Nexus**: sus registros históricos y fuentes originales no se eliminan automáticamente al adoptar la detección desde SIPI Nexus; su tratamiento visual sigue la misma política definida para agentes ausentes/inactivos.
- **Cambio de configuración hacia otra carpeta o instancia de SIPI Nexus**: se valida la nueva configuración antes de aplicarla y, si es inválida, no sobrescribe la configuración anterior.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema DEBE retirar la funcionalidad y la navegación de «Manage assignments» de la interfaz de SIPI-brain y sustituirla por una vista de configuración y detección de agentes de SIPI Nexus («Detectar en SIPI Nexus»).
- **FR-002**: El sistema DEBE permitir configurar la ruta local de la instancia de SIPI Nexus (y opcionalmente un directorio de datos explícito de SIPI Nexus cuando no utilice la ubicación predeterminada de esa instancia) y realizar la detección mediante lectura local en modo solo lectura sin exigir que el servicio de SIPI Nexus esté en ejecución ni almacenar credenciales de red de SIPI Nexus, validando que la configuración apunta a una fuente legible de registro de agentes antes de guardarla o aplicarla.
- **FR-003**: Al ejecutar la detección sobre SIPI Nexus, el sistema DEBE descubrir los agentes declarados en SIPI Nexus obteniendo únicamente metadatos no sensibles (identificador único del agente, nombre visible, tipo de conexión, puerto o dirección cuando exista, y estado activo/revocado) y NUNCA DEBE leer, copiar, persistir ni mostrar credenciales, tokens ni huellas criptográficas de agentes.
- **FR-004**: Para cada agente activo detectado desde SIPI Nexus, el sistema DEBE crear o actualizar de forma idempotente su representación en SIPI-brain y su espacio lógico propio (`LLMWiki` y `DepthWiki privado`), preservando la separación estricta entre agentes y la continuidad de sus datos previos.
- **FR-005**: Al retirarse «Manage assignments», todo usuario autenticado en SIPI-brain DEBE ver automáticamente en el mapa visual las columnas de las entidades activas detectadas desde SIPI Nexus en sus tres tipos registrados (`a2a` agente local, `foundry` y `cli` de usuario) junto con acceso a su `DepthWiki privado` (lógica operativa del agente) y a `DepthWiki global` aprobado; sin embargo, el acceso a los compartimentos empresariales dentro de `LLMWiki` DEBE continuar exigiendo permiso empresarial explícito y vigente por usuario (`001 FR-014`), sin revelar empresas ni registros no autorizados.
- **FR-006**: Cuando un agente previamente detectado es revocado o deja de figurar en SIPI Nexus, SIPI-brain DEBE conservar intactas sus fuentes originales y registros históricos (sin borrado automático), marcarlo como revocado/inactivo impidiendo nuevas aportaciones o intercambios activos, ocultarlo del mapa activo por defecto y permitir su consulta en modo solo lectura mediante un filtro explícito («Mostrar revocados/inactivos»). Los agentes de tipo `foundry` detectados vigentes DEBEN mostrarse en el mapa con indicador explícito de «Conexión no disponible» sin simular conectividad.
- **FR-007**: Únicamente un administrador DEBE poder configurar o modificar la ubicación de origen de SIPI Nexus y ejecutar el diagnóstico manual «Detectar en SIPI Nexus»; cualquier intento de un usuario sin rol de administrador DEBE rechazarse sin alterar la configuración. Una vez guardada una configuración válida de SIPI Nexus, abrir o actualizar el mapa visual DEBE sincronizar automáticamente el catálogo de agentes detectados (en solo lectura respecto a SIPI Nexus).
- **FR-008**: La detección de agentes desde SIPI Nexus NO DEBE conceder automáticamente permisos sobre compartimentos empresariales (`LLMWiki` por empresa), NO DEBE habilitar acceso entre agentes sin mediación autorizada, NO DEBE publicar entradas en `DepthWiki global` y NO DEBE exponer secretos locales.
- **FR-009**: Cuando el origen configurado de SIPI Nexus no exista, esté mal formado o resulte inaccesible, el sistema DEBE informar claramente la causa del error sin exponer credenciales ni rutas internas no autorizadas, sin inventar agentes y sin alterar ni borrar registros existentes en SIPI-brain.
- **FR-010**: Todos los textos, etiquetas y mensajes visibles de la nueva vista de configuración y detección de SIPI Nexus DEBEN presentarse en español profesional coherente con el mapa visual por cuadros (`002 FR-011`).

### Key Entities *(include if feature involves data)*

- **Configuración de origen de SIPI Nexus**: Parámetros persistidos en SIPI-brain por el administrador que señalan la carpeta local de SIPI Nexus (y, opcionalmente, su directorio de datos explícito) para lectura en modo solo lectura, junto con el estado y fecha de la última detección realizada.
- **Agente detectado de SIPI Nexus**: Agente descubierto en el registro de SIPI Nexus con su identificador único, nombre visible, tipo de conexión (`a2a`, `cli`, `foundry` u otro tipo declarado por Nexus), puerto o dirección opcional, estado de vigencia (`activo`, `revocado`, `no disponible`) y vínculo uno-a-uno con su espacio lógico (`LLMWiki` y `DepthWiki privado`) en SIPI-brain.
- **Resultado de detección**: Resumen observable de una ejecución de «Detectar en SIPI Nexus» que indica agentes nuevos incorporados, agentes actualizados, agentes revocados/ausentes, fecha de ejecución y cualquier error de validación sin datos sensibles.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: El 100 % de los agentes activos declarados en una instancia local válida de SIPI Nexus aparece en el mapa visual por cuadros de SIPI-brain tras ejecutar una única detección, en menos de 5 segundos para hasta 50 agentes.
- **SC-002**: En el 100 % de las pruebas de interfaz, la sección «Manage assignments» está completamente ausente y es reemplazada por la configuración y detección de SIPI Nexus con etiquetas en español profesional.
- **SC-003**: Ejecutar la detección dos o más veces consecutivas sobre el mismo estado de SIPI Nexus produce exactamente 0 agentes duplicados y 0 pérdidas de registros o fuentes originales existentes.
- **SC-004**: En el 100 % de las inspecciones de respuestas y vistas tras detectar agentes desde SIPI Nexus, se observan cero credenciales, cero huellas criptográficas de agentes y cero valores de secretos locales expuestos.
- **SC-005**: Al añadir un agente nuevo en SIPI Nexus y ejecutar una detección, el agente aparece en SIPI-brain sin conceder automáticamente acceso a compartimentos empresariales existentes (`0` permisos empresariales creados por la detección).
- **SC-006**: En el 100 % de los escenarios con configuración de SIPI Nexus inválida o inaccesible, SIPI-brain muestra un diagnóstico claro, no crea agentes ficticios y conserva intacto el 100 % de los registros previos.

## Assumptions

- Esta especificación reemplaza explícitamente el flujo de «Manage assignments» de `001` y `002`, manteniendo intactos el mapa visual por cuadros (`002`), las tres capas de memoria, la exclusión absoluta de secretos y la mediación constitucional de intercambios entre agentes.
- SIPI Nexus y SIPI-brain se ejecutan en el mismo dispositivo local durante el piloto sintético (coherente con las especificaciones vigentes de ambos sistemas); la detección desde instancias remotas en nube queda fuera del alcance de esta entrega.
- La detección es de **solo lectura** respecto a SIPI Nexus: SIPI-brain descubre agentes desde SIPI Nexus pero nunca crea, edita ni revoca agentes dentro de SIPI Nexus (eso sigue perteneciendo a la consola de SIPI Nexus).
- Las pruebas continuarán usando exclusivamente agentes, empresas, registros y secretos ficticios hasta aprobación formal de SIPECOM.
- Los textos visibles de la nueva funcionalidad se redactan en español profesional, mientras el código y los identificadores internos permanecen en inglés conforme a `AGENTS.md`.
