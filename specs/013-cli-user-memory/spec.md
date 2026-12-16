# Feature Specification: Memoria de CLIs agrupada por persona

**Feature Branch**: `013-cli-user-memory`

**Created**: 2026-12-11

**Status**: Draft

**Input**: User description: "implementemos eso de esa forma para ver si mejora el orden", sobre la propuesta: separar la pantalla en dos zonas, agentes y CLIs de usuarios, y agrupar los CLIs por persona, de modo que cada persona acumule sus empresas y su contexto sin importar qué CLI use.

## Clarifications

### Session 2026-12-11

- Q: ¿Quién ve lo que una persona aportó desde su CLI? → A: Cualquiera con permiso sobre esa empresa; es memoria compartida.
- Q: ¿Cómo sabe el sistema de quién es cada uso de un CLI? → A: Cada herramienta tiene un registro compartido y el CLI declara el correo de quien lo usa. Sustituye, para esta función, la clave por persona de la especificación 010 (FR-008).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Ver agentes y CLIs por separado, agrupados por persona (Priority: P1)

Al abrir el mapa de memoria, la persona ve dos zonas: **Agentes** (los agentes propios de la empresa, como SIPI Insight) y **CLIs de usuarios**. En la segunda hay un bloque por persona, que indica qué CLIs usa. Cuatro herramientas usadas por una misma persona ocupan un solo bloque.

**Why this priority**: es el desorden actual: cada herramienta ocupa un bloque propio mezclado con los agentes, y empeora con cada persona que se suma.

**Independent Test**: con un agente y dos personas con varios CLIs cada una, abrir el mapa y comprobar que aparecen dos zonas, un bloque de agente y dos bloques de persona.

**Acceptance Scenarios**:

1. **Given** agentes y CLIs registrados, **When** la persona abre el mapa, **Then** ve las zonas «Agentes» y «CLIs de usuarios» claramente separadas.
2. **Given** una persona que ha usado tres CLIs, **When** se muestra la zona de CLIs, **Then** aparece un solo bloque con su nombre y la lista de sus tres herramientas.
3. **Given** un uso con un correo que no pertenece a ninguna persona, **When** un administrador abre el mapa, **Then** ve ese correo en un grupo «Sin persona asignada».

---

### User Story 2 - Asociar un correo a una persona (Priority: P2)

Cada CLI declara el correo de quien lo usa. Un administrador indica a qué persona de SIPI Brain pertenece cada correo, y desde entonces los usos de ese correo aparecen en su bloque.

**Why this priority**: sin esa asociación no hay forma de saber de quién es cada uso.

**Independent Test**: asociar a una persona un correo pendiente y comprobar que sus CLIs pasan a su bloque; quitar la asociación y comprobar que vuelve a «Sin persona asignada».

**Acceptance Scenarios**:

1. **Given** un correo sin persona, **When** un administrador lo asocia a una persona, **Then** sus CLIs aparecen en el bloque de esa persona.
2. **Given** un correo asociado, **When** el administrador cambia o quita la asociación, **Then** el mapa lo refleja y lo ya guardado sigue atribuido a quien lo aportó.
3. **Given** una persona que no es administradora, **When** intenta asociar un correo, **Then** no puede.

---

### User Story 3 - Cada persona acumula sus empresas y su contexto (Priority: P3)

Al abrir el bloque de una persona se ven las empresas en las que ha trabajado desde sus CLIs y, en cada una, el contexto que ha aportado, indicando con qué herramienta lo hizo.

**Why this priority**: es el valor final, pero depende de que los CLIs ya puedan guardar contexto atribuido a una persona.

**Independent Test**: con aportes de una misma persona desde dos CLIs en dos empresas, abrir su bloque y comprobar las dos empresas, sus registros y la herramienta de cada uno.

**Acceptance Scenarios**:

1. **Given** una persona con aportes en dos empresas, **When** se abre su bloque, **Then** ve las dos empresas y los registros de cada una.
2. **Given** aportes desde dos CLIs distintos sobre la misma empresa, **When** se abre esa empresa dentro del bloque, **Then** aparecen juntos, cada uno con el nombre de su herramienta.
3. **Given** quien mira tiene permiso sobre una empresa, **When** abre el bloque de un compañero, **Then** ve lo que ese compañero aportó sobre ella.
4. **Given** quien mira no tiene permiso sobre una empresa, **When** abre el bloque, **Then** no ve esa empresa, sus registros ni sus conteos.

### Edge Cases

- Una persona sin ningún aporte: su bloque aparece con sus CLIs y el aviso de que todavía no hay contexto.
- Dos personas usan la misma herramienta (por ejemplo, Claude Code): el correo declarado las distingue y su contexto no se mezcla.
- Un CLI no declara correo, o declara uno que no está asociado: no se guarda contexto y se avisa a quien lo usa.
- Una persona declara el correo de otra: el sistema no puede detectarlo (riesgo aceptado).
- Un CLI revocado o ausente: se muestra como tal dentro del bloque y lo aportado se conserva.
- Una persona desactivada: su contexto se conserva y sigue disponible según los permisos de cada empresa.
- Muchas personas: la zona de CLIs sigue siendo recorrible y se puede buscar una persona por nombre.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El mapa de memoria DEBE separar los agentes de los CLIs de usuarios en dos zonas identificadas.
- **FR-002**: La zona de CLIs DEBE mostrar un bloque por persona, con los CLIs que ha usado, y no un bloque por herramienta.
- **FR-003**: Un administrador DEBE poder asociar cada correo declarado a una única persona, cambiar la asociación y quitarla. Cada cambio DEBE quedar registrado.
- **FR-004**: Los correos sin persona DEBEN mostrarse aparte, solo a administradores, y NO DEBEN poder aportar contexto.
- **FR-005**: El bloque de una persona DEBE mostrar las empresas en las que ha aportado desde sus CLIs y el contexto de cada una, con la herramienta de origen y la fecha.
- **FR-006**: Todo aporte DEBE quedar atribuido a la persona que lo hizo, aunque después cambie la asociación del correo, e indicar que la identidad fue declarada por el CLI.
- **FR-007**: Agrupar por persona NO DEBE ampliar el acceso de nadie: empresas, registros y conteos se muestran solo a quien tiene permiso sobre esa empresa.
- **FR-008**: Cualquier persona con permiso sobre una empresa DEBE poder ver lo que otras personas aportaron sobre ella, dentro del bloque de quien lo aportó.
- **FR-009**: Se DEBE poder buscar una persona por nombre en la zona de CLIs.
- **FR-010**: La información que ya existe DEBE conservarse sin cambios; esta función reorganiza cómo se presenta y a quién se atribuye.

### Key Entities

- **Persona**: usuario de SIPI Brain; puede tener uno o más correos asociados y usar varios CLIs.
- **CLI**: herramienta de línea de comandos registrada una sola vez y compartida por quienes la usan.
- **Asociación de correo**: relación entre un correo declarado y su persona, con quién la hizo y cuándo.
- **Aporte**: contexto guardado en una empresa, atribuido a una persona y a la herramienta usada.
- **Agente**: agente propio de la empresa, con su memoria, que no pertenece a una persona.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Con 10 personas que usan 4 CLIs cada una, la zona de CLIs muestra 10 bloques, no 40.
- **SC-002**: Una persona encuentra el contexto que un compañero concreto aportó sobre una empresa en menos de 1 minuto, cuando tiene permiso para verlo.
- **SC-003**: En las pruebas de acceso, ningún usuario sin permiso ve empresas, registros ni conteos ajenos.
- **SC-004**: Un administrador asocia un correo a su persona en menos de 30 segundos.

## Assumptions

- Las personas ya tienen usuario en SIPI Brain.
- La identidad es declarada y no verificada: quien tenga acceso a un CLI puede escribir el correo de otra persona y guardar contexto a su nombre. El usuario eligió esta opción el 2026-12-11 por facilidad de instalación; conviene revisarla antes de usarla fuera de un equipo de confianza.
- SIPI Brain ya puede recibir aportes de un CLI. La captura automática (especificación 010, FR-025) no está construida y queda fuera: el contexto aparece cuando el CLI lo envía.
- Los agentes siguen teniendo su propia memoria; su comportamiento no cambia.
- Las wikis vacías que hoy existen por herramienta dejan de mostrarse como bloques sueltos; no se borran.
