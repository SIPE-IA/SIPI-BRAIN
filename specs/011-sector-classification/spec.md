# Feature Specification: Clasificación automática del conocimiento por sector

**Feature Branch**: `011-sector-classification` (sin crear; la 010 tiene cambios sin commit)

**Created**: 2026-12-10

**Status**: Draft

**Input**: User description: "Clasificación automática del conocimiento por sector de negocio (médico, bancario, etc.) en la DepthWiki. Cada registro nuevo de una LLMwiki de empresa se clasifica solo según el tipo de lógica de negocio que contiene, la clasificación queda guardada en el registro, y los procesos reutilizables se agrupan por sector en la DepthWiki privada sin exponer datos del cliente de origen. Incluir una auditoría de todos los flujos actuales."

Situación de partida: [audit.md](audit.md).

## Clarifications

### Session 2026-12-10

- Q: ¿Qué inteligencia artificial debe leer cada registro para decidir su sector? → A: Primero se eligió un modelo en el propio servidor; el 2026-12-10, tras medirlo, el usuario lo cambió por Claude (CLI, modelo Haiku), sabiendo que el texto de los registros se envía a Anthropic.
- Q: ¿La primera versión incluye redactar procesos reutilizables? → A: No. Solo clasificar, ver los grupos por sector y corregirlos.
- Q: ¿El sector de un registro debe salir de lo que dice ese registro o del rubro de la empresa a la que pertenece? → A: Del rubro de la empresa. Todos sus registros van a ese sector y una persona puede cambiar un registro suelto.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Cada registro queda clasificado sin pedirlo (Priority: P1)

Una persona guarda un registro (un RFD, una decisión o una regla de negocio) en la LLMwiki de una empresa. El sistema lo coloca en el sector del rubro de esa empresa y deja esa clasificación guardada junto al registro.

**Why this priority**: Es la base. Sin registros clasificados no hay grupos que mostrar ni procesos que reutilizar.

**Independent Test**: Guardar en una empresa médica un registro sobre pedidos e inventario, y en un banco otro sobre conciliación; comprobar que aparecen en «Salud» y en «Banca y finanzas».

**Acceptance Scenarios**:

1. **Given** una empresa médica, **When** se guarda un registro suyo, aunque trate de pedidos o inventario, **Then** queda clasificado como «Salud» y marcado como clasificación automática.
2. **Given** una empresa cuyo rubro no se puede determinar, **When** se guarda un registro suyo, **Then** queda como «Sin clasificar» y no se le asigna un sector por aproximación.
5. **Given** una empresa de un rubro que no existe todavía (por ejemplo, logística), **When** se guarda un registro suyo, **Then** el sistema crea el sector, clasifica el registro en él y lo marca como sector nuevo.
3. **Given** que la clasificación no está disponible, **When** se guarda un registro, **Then** el registro se guarda igual y queda pendiente de clasificar.
4. **Given** registros anteriores a esta función, **When** se activa, **Then** quedan clasificados sin modificar su contenido.

---

### User Story 2 - Ver el conocimiento agrupado por sector (Priority: P2)

Una persona abre la DepthWiki y ve los grupos por sector, cuántos registros tiene cada uno y cuáles son, limitado a lo que tiene permiso de leer.

**Why this priority**: Hace visible lo que la clasificación produce.

**Independent Test**: Con registros de dos sectores, abrir la vista y comprobar los grupos y sus conteos con dos usuarios de permisos distintos.

**Acceptance Scenarios**:

1. **Given** registros de Salud y Banca, **When** se abre la vista, **Then** aparecen dos grupos con sus registros.
2. **Given** un usuario sin permiso sobre una empresa, **When** abre la vista, **Then** los registros de esa empresa no aparecen ni cuentan.

---

### User Story 3 - Corregir una clasificación (Priority: P2)

Una persona autorizada cambia el sector de un registro mal clasificado. La corrección manda sobre la automática.

**Why this priority**: La clasificación automática se equivocará y debe poder arreglarse.

**Independent Test**: Cambiar el sector de un registro, forzar una nueva clasificación y comprobar que la corrección permanece.

**Acceptance Scenarios**:

1. **Given** un registro clasificado automáticamente, **When** una persona con permiso de escritura cambia el sector, **Then** queda registrado quién lo cambió y cuándo.
2. **Given** un sector corregido a mano, **When** se vuelve a clasificar, **Then** no se sobrescribe.
3. **Given** una empresa clasificada en un rubro equivocado, **When** una persona administradora cambia el sector de la empresa, **Then** sus registros no corregidos a mano pasan a ese sector y los nuevos lo heredan.

---

### User Story 4 - Proponer un proceso reutilizable desde un sector (Fuera de la primera versión)

Aplazada: no se planifica ni se implementa en esta versión. Los requisitos FR-012 y FR-013 y el criterio SC-004 se aplican cuando se retome.

Cuando varios registros de un sector describen el mismo tipo de proceso, el sistema propone un proceso reutilizable sin nombres de clientes ni datos propios. Una persona lo revisa y aprueba antes de que sea visible para otras empresas.

**Why this priority**: Es el mayor beneficio, pero también el mayor riesgo de filtrar datos; requiere las historias anteriores.

**Independent Test**: Con registros de salud de dos empresas, generar una propuesta, comprobar que no contiene datos de ninguna y que no es visible hasta aprobarla.

**Acceptance Scenarios**:

1. **Given** registros afines de un sector, **When** se genera una propuesta, **Then** no incluye nombres de empresa, cliente, proyecto, personas, códigos ni cifras de origen.
2. **Given** una propuesta sin aprobar, **When** otra empresa consulta la DepthWiki, **Then** no la ve.

### Edge Cases

- Un registro trata un tema de otro sector (pedidos en una empresa médica): sigue el rubro de la empresa.
- Una empresa opera en varios rubros: se usa el principal; una persona puede cambiar registros sueltos.
- El registro es genérico (convención de código, plantilla interna): sigue igualmente el rubro de su empresa.
- El sistema crea un sector casi igual a otro («Salud» y «Médico»): debe reutilizar el existente; si aun así se duplican, un administrador los fusiona.
- Se retira o revoca un registro: deja de contar en su grupo.
- Se edita un registro: se vuelve a clasificar, salvo corrección manual.
- El contenido de un registro pide ser clasificado de cierta forma: el texto se trata como dato, no como instrucción.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema DEBE clasificar automáticamente cada registro nuevo o editado de una LLMwiki de empresa en el sector del rubro de esa empresa. Todos los registros automáticos de una empresa DEBEN compartir sector.
- **FR-002**: La clasificación DEBE quedar guardada con el registro e indicar sector, si fue automática o manual, y la fecha.
- **FR-003**: El sistema DEBE partir de un catálogo inicial (Salud, Banca y finanzas, Comercio, Manufactura, Sector público y Sin clasificar) y DEBE crear un sector nuevo por sí mismo cuando el rubro de una empresa sea claro y ninguno lo cubra.
- **FR-004**: Una persona administradora DEBE poder crear, renombrar y fusionar sectores; al fusionar, ningún registro queda sin sector.
- **FR-016**: Antes de crear un sector, el sistema DEBE reutilizar uno existente si significa lo mismo.
- **FR-017**: El nombre y la descripción de un sector son visibles para todos, por lo que NO DEBEN contener nombres de empresa, cliente, proyecto o persona.
- **FR-005**: Si no puede determinar el rubro de la empresa con confianza suficiente, el sistema DEBE dejar sus registros «Sin clasificar».
- **FR-006**: Un fallo de clasificación NO DEBE impedir ni retrasar el guardado del registro.
- **FR-007**: La clasificación NO DEBE modificar el contenido del registro ni sus fuentes.
- **FR-008**: La clasificación NO DEBE conceder acceso; las vistas y conteos DEBEN respetar los permisos de quien consulta.
- **FR-009**: Una persona con permiso de escritura DEBE poder corregir el sector, y la corrección DEBE prevalecer.
- **FR-018**: Una persona administradora DEBE poder cambiar el sector de una empresa. El cambio se aplica a sus registros no corregidos a mano y a los futuros, y prevalece sobre el rubro deducido.
- **FR-010**: El sistema DEBE clasificar los registros existentes al activar la función.
- **FR-011**: La web DEBE mostrar los registros agrupados por sector en una sección propia, «Sectors».
- **FR-012** *(aplazado)*: Un proceso reutilizable NO DEBE contener datos que identifiquen la empresa, el cliente o el proyecto de origen.
- **FR-013** *(aplazado)*: Un proceso reutilizable DEBE ser aprobado por una persona antes de ser visible fuera de su origen.
- **FR-014**: La clasificación y la creación de sectores las hace Claude mediante su CLI instalado en el servidor. Para deducir el rubro se envían a Anthropic el nombre de la empresa y los títulos y textos de sus registros (hasta 8000 caracteres, de una sola empresa por consulta); sin `SIPIBRAIN_SECTOR_MODEL` no se envía nada. El modelo se invoca sin herramientas ni servidores MCP y sin guardar la sesión.
- **FR-015**: Cada clasificación y corrección DEBE quedar en el historial.

### Key Entities

- **Sector**: Categoría de lógica de negocio, con nombre y descripción de qué incluye.
- **Clasificación**: Relación entre un registro y un sector, con origen automático o manual, autor y fecha.
- **Rubro de la empresa**: Sector de una empresa dentro de una LLMwiki, deducido por el sistema o fijado por una persona administradora.
- **Propuesta de proceso reutilizable**: Texto generalizado de un sector, con estado propuesta, aprobada, rechazada o revocada.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Con el modelo disponible, cada registro nuevo tiene sector o «Sin clasificar» en menos de un minuto.
- **SC-002**: En un conjunto de prueba de al menos 20 empresas ficticias, al menos 80 % recibe el rubro esperado.
- **SC-003**: Ningún usuario ve en los grupos registros o conteos de empresas sin permiso (0 casos en las pruebas).
- **SC-004** *(aplazado)*: Ninguna propuesta aprobada en las pruebas contiene nombres de empresa, cliente o proyecto de origen (0 casos).
- **SC-005**: Una persona corrige un sector en menos de 30 segundos.
- **SC-006**: En el conjunto de prueba no se crean dos sectores con el mismo significado, y ningún sector nuevo lleva nombres de empresa o cliente (0 casos).

## Assumptions

- El sistema crea sectores nuevos sin aprobación previa (decisión del usuario, 2026-12-10); un administrador los corrige después.
- El rubro de la empresa lo deduce el sistema de su nombre y de sus registros; nadie tiene que declararlo.
- Esta función reemplaza la historia 5 de la spec 010 (agrupación por afinidad al vuelo). La spec 010 no se ha modificado todavía.
- La primera versión comprende las historias 1 a 3. La historia 4, cuando se retome, se apoyará en la aprobación de procesos reutilizables de la historia 4 de la spec 010.
- Los permisos y el aprobador global son los que ya existen.
- Las pruebas usan datos ficticios.
- La autorización de SIPECOM para usar datos reales cubre demostraciones; enviarlos a Anthropic en uso normal está pendiente de su confirmación.
