# Feature Specification: Conexión de SIPI Manager con SIPI-brain v0

**Feature Branch**: `018-manager-brain-connection`

**Created**: 2026-12-14

**Status**: Draft

**Input**: User description: "Especificación: Conexión de SIPI Manager con SIPI-brain v0" (documento de negocio con objetivo,
usuarios, HU1–HU5, RF1–RF10, RN1–RN7, CA1–CA9, CL1–CL7, fuera de alcance y preguntas abiertas PA1–PA4).

## Contexto

Hoy SIPI Manager muestra en su sección de contexto (memorias y grafo de dependencias) datos locales de demostración,
mientras el conocimiento real de clientes, proyectos, memorias y dependencias técnicas vive en SIPI-brain. Esta
funcionalidad convierte una instancia real de SIPI-brain en la fuente viva de contexto de SIPI Manager, manteniendo
ambos sistemas desacoplados para que SIPI-brain pueda actualizarse sin detener ni romper el resto de la fábrica
agéntica.

**Usuarios**:

- **Administrador de plataforma**: configura y comprueba la conexión, y revisa la compatibilidad tras una
  actualización. No modifica código para cambiar la conexión.
- **Líder técnico / ingeniero de fábrica**: consulta el impacto, revisa contradicciones y cura memorias de sus clientes
  asignados.
- **Operador de soporte**: consulta impacto y antecedentes de un cliente asignado, sin ver otros clientes.
- **Consumidores indirectos**: agentes de SIPI Manager (reciben contexto verificado) y directorio/clientes (ven
  trazabilidad real sin operar la conexión).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Configurar y comprobar la conexión (Priority: P1)

Como administrador de plataforma, configuro la ubicación de una instancia de SIPI-brain y compruebo que ambos sistemas
están enlazados y son compatibles antes de usarlos en operación. (HU1)

**Why this priority**: sin conexión comprobada ninguna otra historia puede funcionar.

**Independent Test**: registrar la ubicación de una instancia activa, probar la conexión y comprobar el estado y que
persiste tras reiniciar SIPI Manager.

**Acceptance Scenarios**:

1. **Given** SIPI Manager sin conexión configurada, **When** se abre la configuración, **Then** se muestra «No
   configurado» y las demás pantallas operan con normalidad. (CA1)
2. **Given** un administrador y una instancia activa y compatible, **When** guarda la ubicación y prueba la conexión,
   **Then** se muestra «Conectado» con fecha y hora, y persiste tras recargar o reiniciar. (CA2)
3. **Given** un usuario sin rol de administrador, **When** intenta modificar o guardar la ubicación, **Then** no puede.
   (CA3)

---

### User Story 2 - Ver el grafo de impacto real del cliente activo (Priority: P1)

Como líder técnico, veo en la sección de contexto las entidades técnicas, sus relaciones de impacto, su propietario y
las disputas abiertas de mi cliente y proyecto activos, para evaluar riesgos reales antes de aprobar un cambio. (HU2)

**Why this priority**: es el primer valor operativo de la conexión y sustituye los datos de demostración.

**Independent Test**: con la conexión en «Conectado», abrir el grafo de un cliente autorizado y compararlo con lo
registrado en SIPI-brain.

**Acceptance Scenarios**:

1. **Given** conexión «Conectado» y un cliente autorizado, **When** se abre el grafo, **Then** se muestran sus
   entidades, dependencias, propietarios, radio de impacto y disputas abiertas, y cero elementos de otros clientes.
   (CA4)
2. **Given** una relación en disputa, **When** se muestra, **Then** tiene una alerta visible y conserva ambas
   evidencias sin elegir ganadora. (CL5)
3. **Given** un proyecto sin entidades ni memorias, **When** se abre, **Then** se muestra «Sin contexto registrado para
   este proyecto», sin datos de demostración. (CL4)

---

### User Story 3 - No operar sobre datos falsos cuando SIPI-brain falla (Priority: P1)

Como ingeniero de fábrica, si SIPI-brain no responde, está bloqueado o es incompatible, SIPI Manager me lo indica con
claridad y puedo seguir usando las demás secciones. (HU5)

**Why this priority**: protege las decisiones de la fábrica; debe existir desde que se muestran datos reales.

**Independent Test**: detener SIPI-brain o provocar su bloqueo y comprobar el estado mostrado, la ausencia de datos de
demostración y la recuperación posterior.

**Acceptance Scenarios**:

1. **Given** conexión «Conectado», **When** SIPI-brain deja de responder, **Then** se muestra «No disponible», sin datos
   de demostración presentados como reales, y se recupera solo al volver SIPI-brain. (CA6)
2. **Given** SIPI-brain bloqueado por falta de acceso autorizado (por ejemplo, sin SIPI Nexus), **When** SIPI Manager
   lo detecta, **Then** muestra «Bloqueado en origen» con el motivo informado e impide consultar y curar contexto. (CL1)
3. **Given** una versión incompatible, **When** se comprueba la conexión, **Then** se muestra «Incompatible» y se
   detienen las operaciones de contexto sin corromper datos ni cerrar la aplicación. (CA8)

---

### User Story 4 - Consultar y curar memorias (Priority: P2)

Como líder técnico, consulto y apruebo, descarto o revoco memorias de SIPI-brain desde SIPI Manager, para que el estado
de cada memoria sea único y consistente en ambos sistemas. (HU3)

**Why this priority**: añade escritura sobre la fuente de verdad; requiere que la lectura y los estados de conexión ya
sean fiables.

**Independent Test**: curar una memoria desde SIPI Manager y consultarla directamente en SIPI-brain.

**Acceptance Scenarios**:

1. **Given** una memoria pendiente de un cliente asignado, **When** el líder la aprueba o revoca, **Then** el nuevo
   estado se ve al consultar directamente en SIPI-brain. (CA5)
2. **Given** una acción que SIPI-brain rechaza (por ejemplo, falta de evidencia), **When** responde, **Then** se
   mantiene el estado anterior y se muestra el motivo. (CA5)
3. **Given** dos personas curando la misma memoria, **When** la segunda envía su decisión después de confirmada la
   primera, **Then** recibe el estado actualizado y no sobrescribe nada. (CL7)

---

### User Story 5 - Actualizar SIPI-brain sin reconstruir SIPI Manager (Priority: P2)

Como administrador de plataforma, actualizo SIPI-brain y SIPI Manager detecta por sí mismo si sigue siendo compatible.
(HU4)

**Why this priority**: protege la evolución independiente; el estado «Incompatible» ya queda cubierto en la historia 3.

**Independent Test**: actualizar a una versión compatible y comprobar que grafo y memorias siguen operando sin cambios
en SIPI Manager.

**Acceptance Scenarios**:

1. **Given** una actualización compatible (por ejemplo, con nuevos campos informativos), **When** se vuelve a comprobar,
   **Then** grafo y memorias siguen mostrándose sin cambios en SIPI Manager. (CA7)
2. **Given** un reinicio momentáneo durante una operación, **When** la operación falla, **Then** se informa que no se
   completó, se permite reintentar y se revalida la compatibilidad antes de reanudar. (CL2)

### Edge Cases

- El cliente activo no existe o no tiene permisos en SIPI-brain: estado vacío o de acceso denegado, sin revelar si el
  cliente existe y sin datos de otros clientes. (CL3)
- Búsqueda por significado desactivada o no disponible: grafo estructural y memorias siguen operativos, con aviso
  explícito de la limitación. (CL6, RF9)
- Reiniciar demo con conexión configurada: no borra, altera ni desconecta la configuración ni los datos de SIPI-brain.
  (CA9, RF10)
- Una acción de curación cuya respuesta se pierde: no se da por aplicada; se consulta el estado real en SIPI-brain
  antes de mostrarlo.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Un administrador MUST poder registrar, modificar y guardar la ubicación de la instancia de SIPI-brain, y
  la configuración MUST conservarse entre reinicios. Los demás usuarios MUST NOT poder hacerlo. (RF1)
- **FR-002**: El sistema MUST ofrecer una comprobación de conexión que muestre uno de estos estados: «No configurado»,
  «Conectado», «Bloqueado en origen», «Incompatible» o «No disponible», con fecha y hora de la última comprobación.
  (RF2)
- **FR-003**: El sistema MUST verificar la compatibilidad al conectar y periódicamente, y MUST seguir operando ante
  actualizaciones compatibles sin intervención manual. Las capacidades nuevas que no rompan el contrato vigente MUST
  NOT causar incompatibilidad. (RF3, RN7)
- **FR-004**: En estado «Conectado», el sistema MUST mostrar para el cliente y proyecto activos las entidades técnicas,
  relaciones de impacto, radio de impacto, propietario y contradicciones abiertas provenientes de SIPI-brain. (RF4)
- **FR-005**: En estado «Conectado», el sistema MUST consultar las memorias del cliente activo y aplicar en SIPI-brain
  las acciones de aprobar, descartar o revocar de usuarios autorizados; un cambio solo se muestra como hecho cuando
  SIPI-brain lo acepta. (RF5, RN1)
- **FR-005a**: SIPI-brain MUST incorporar en las memorias de cliente un estado de curación: «Pendiente», «Aprobada»,
  «Descartada» o «Revocada». Solo una memoria pendiente puede aprobarse o descartarse, y solo una aprobada puede
  revocarse. Una memoria descartada o revocada MUST NOT entregarse como contexto vigente, y se conserva con su
  historial (quién, cuándo y por qué).
- **FR-006**: Cada consulta o acción MUST llevar la identidad, el cliente y el proyecto del usuario autenticado, y el
  sistema MUST mostrar solo lo que SIPI-brain autorice. (RF6) [NEEDS CLARIFICATION: ¿cómo reconoce SIPI-brain al
  usuario de SIPI Manager: identidad corporativa compartida o tabla de equivalencia por entorno? (PA1)]
- **FR-007**: El sistema MUST NOT mostrar entidades, memorias, conteos ni menciones de un cliente o proyecto a quien no
  esté autorizado, en ninguna vista, aviso ni mensaje de error. (RN2) [NEEDS CLARIFICATION: ¿los identificadores de
  cliente y proyecto son los mismos en ambos sistemas (catálogo único) o se asocian desde SIPI Manager? (PA2)]
- **FR-008**: El sistema MUST distinguir en pantalla si la información proviene de SIPI-brain o del modo demostración,
  y MUST NOT sustituir datos reales por datos de demostración ante un fallo. (RF7, RN3)
- **FR-009**: En «No disponible», «Bloqueado en origen» o «Incompatible», el sistema MUST detener las lecturas y
  escrituras de contexto, mostrar el motivo conocido, mantener operativas las demás secciones y recuperarse sin
  intervención cuando SIPI-brain vuelva a estar disponible y compatible. (RN5)
- **FR-010**: El sistema MUST registrar en la auditoría inmutable de SIPI Manager cada cambio de configuración, cada
  cambio de estado de disponibilidad o compatibilidad y cada acción de curación (aceptada o rechazada), sin credenciales
  ni secretos. (RF8)
- **FR-011**: Las credenciales y certificados MUST gestionarse solo por referencia; ninguna pantalla, mensaje ni
  registro MUST mostrar valores secretos. (RN6)
- **FR-012**: El contexto recibido MUST tratarse como evidencia: MUST NOT aprobar por sí mismo escrituras externas ni
  ampliar permisos, incluidas las ejecuciones de agentes. (RN4)
- **FR-013**: Cuando la búsqueda por significado no esté disponible, el sistema MUST mantener el grafo estructural y las
  memorias vigentes e informar la limitación. (RF9)
- **FR-014**: Reiniciar la demostración MUST NOT borrar, alterar ni desconectar la configuración ni los datos de
  SIPI-brain. (RF10)

### Key Entities

- **Conexión con SIPI-brain**: única por entorno; ubicación, referencia de credencial, estado, motivo y fecha de la
  última comprobación, compatibilidad.
- **Ámbito de contexto**: usuario autenticado, cliente y proyecto activos con los que se consulta o actúa.
- **Entidad técnica y relación de impacto**: elemento del grafo, su propietario y sus dependencias. Vive en SIPI-brain.
- **Disputa abierta**: contradicción sobre una relación, con las evidencias de cada parte.
- **Memoria**: conocimiento de un cliente/proyecto con su estado de curación y evidencia. Vive en SIPI-brain.
- **Evento de auditoría**: cambio de configuración o de estado, o acción de curación, en SIPI Manager.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un administrador configura y comprueba la conexión en menos de 5 minutos sin modificar código.
- **SC-002**: En las pruebas con dos clientes, se muestran 0 entidades, memorias, conteos o menciones de un cliente a un
  usuario no autorizado.
- **SC-003**: Una caída, bloqueo o recuperación de SIPI-brain se refleja en SIPI Manager en menos de 1 minuto, y en el
  100 % de esos casos no aparecen datos de demostración como reales.
- **SC-004**: El 100 % de las acciones de curación mostradas como aplicadas coinciden con el estado consultado
  directamente en SIPI-brain.
- **SC-005**: Tras una actualización compatible de SIPI-brain, grafo y memorias siguen operando con 0 cambios y 0
  reinicios de SIPI Manager.
- **SC-006**: Los criterios CA1–CA9 del documento de negocio se responden «Sí».

## Clarifications

### Session 2026-12-14

- Q: ¿Qué es la «memoria» que se cura desde SIPI Manager? → A: Las memorias de cada cliente; SIPI-brain debe añadir
  aprobar, descartar y revocar. Los candidatos a patrón global quedan como están.

## Assumptions

- Las memorias existentes y las nuevas empiezan como «Pendiente» y siguen disponibles como hoy; solo «Descartada» y
  «Revocada» dejan de entregarse.
- v0 lee el grafo y las memorias y cura memorias existentes; **no** crea ni edita entidades o relaciones desde SIPI
  Manager. (PA3)
- El botón «Reiniciar demo» sigue disponible y solo afecta datos locales de demostración, identificados como tales.
  (PA4)
- «Periódicamente» significa con una frecuencia suficiente para cumplir SC-003.
- SIPI Manager ya dispone de usuarios autenticados, roles (incluido administrador), clientes asignados, sección de
  contexto, auditoría inmutable y «Reiniciar demo». Su código está en otro repositorio y no se ha revisado.
- El radio de impacto se basa en las relaciones que SIPI-brain autoriza recorrer; no se amplía su alcance actual.

## Dependencies

- SIPI-brain debe ofrecer a SIPI Manager un contrato estable y con versión declarada, que permita comprobar
  compatibilidad, saber si está bloqueado y por qué, y si la búsqueda por significado está disponible.
- El bloqueo por falta de SIPI Nexus depende de la especificación 017; el grafo y las disputas, de la 009.
- La constitución de SIPI-brain exige aislamiento y acceso autorizado: que SIPI Manager actúe en nombre de un usuario
  no puede eludirlo ni ampliar permisos.

## Out of Scope

- Fusionar repositorios, bases de datos o despliegues de ambos sistemas.
- Administrar desde SIPI Manager la configuración interna de SIPI-brain (wikis, SIPI Nexus, migraciones, usuarios).
- Crear o editar secretos reales de SIPI-brain desde SIPI Manager.
- Conectar varias instancias de SIPI-brain a la vez (v0: una por entorno).
- Descubrir entidades automáticamente desde repositorios o ERP externos.
