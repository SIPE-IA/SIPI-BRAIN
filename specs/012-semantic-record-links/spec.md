# Feature Specification: Relaciones entre registros por significado

**Feature Branch**: `012-semantic-record-links`

**Created**: 2026-12-10

**Status**: Draft

**Input**: User description: "Relaciones semánticas entre registros visibles como red de grafos en la pantalla Sectors de SIPI Brain: activar la búsqueda semántica en el entorno local, generar los embeddings de los registros y dibujar líneas entre registros parecidos, incluso de sectores distintos, respetando los permisos y el aislamiento entre empresas. Si hace falta usar un modelo, avisar al usuario antes de elegirlo."

## Clarifications

### Session 2026-12-10

- Q: ¿Con qué método se comparan los registros? → A: Con un modelo local real (`multilingual-e5-small`), descargado una sola vez. Se descartan el método simplificado incluido y el uso de un servicio externo.
- Q: ¿Se deben dibujar líneas entre registros parecidos de empresas distintas? → A: No. Solo entre registros de la misma empresa. La DepthWiki global no necesita grafo propio, porque es lógica de flujos.
- Q: ¿Cómo se divide la vista de red? → A: Primero por sector y, dentro de cada sector, una sección por empresa.
- Q: ¿Al activar las líneas de parecido se enciende también la búsqueda por significado y la recuperación 70/30 para los agentes? → A: Sí, todo junto, y solo si pasa la evaluación de calidad y aislamiento de la especificación 006.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Ver qué registros hablan de lo mismo (Priority: P1)

Una persona abre la pantalla de sectores y, en la vista de red, ve líneas entre los registros que tratan temas parecidos, además de la pertenencia de cada registro a su sector.

**Why this priority**: Es el valor pedido: ver cómo se relaciona y se agrupa la información.

**Independent Test**: Con dos registros de una empresa sobre el mismo tema y uno sobre otro distinto, solo los dos primeros aparecen unidos.

**Acceptance Scenarios**:

1. **Given** dos registros parecidos que la persona puede leer, **When** abre la vista de red, **Then** ve una línea entre ellos, distinta de las líneas de pertenencia al sector.
2. **Given** dos registros parecidos de la misma empresa asignados a sectores distintos, **When** abre la vista de red, **Then** la línea cruza de un sector al otro.
3. **Given** un registro sin parecidos, **When** se muestra la red, **Then** aparece unido solo a su sector.
4. **Given** un sector con registros de dos empresas, **When** se abre la vista de red, **Then** cada empresa aparece en su propia sección con su nombre, y ninguna línea de parecido pasa de una a otra.
5. **Given** un registro abierto en la ventana flotante, **When** tiene relacionados, **Then** la ventana los lista y permite abrir cualquiera de ellos.

---

### User Story 2 - Las relaciones se mantienen solas (Priority: P2)

Al guardar o corregir un registro, sus relaciones se actualizan sin que nadie lo pida.

**Why this priority**: Una red desactualizada induce a error, pero la primera versión ya aporta valor con los registros existentes.

**Independent Test**: Guardar un registro parecido a otro existente y, pasado el tiempo de preparación, actualizar la pantalla.

**Acceptance Scenarios**:

1. **Given** la función activada, **When** se guarda un registro nuevo, **Then** aparece relacionado con sus parecidos en un máximo de un minuto.
2. **Given** registros anteriores a la activación, **When** se activa, **Then** quedan preparados sin modificar su contenido.
3. **Given** un registro retirado o sustituido por una versión nueva, **When** se actualiza la red, **Then** las relaciones reflejan solo la versión vigente.

---

### User Story 3 - Saber por qué no hay líneas (Priority: P3)

Cuando las relaciones no se pueden calcular, la pantalla lo dice y el resto sigue funcionando.

**Why this priority**: Distingue «no hay parecidos» de «la función no está disponible».

**Independent Test**: Apagar la función de significado y abrir la pantalla.

**Acceptance Scenarios**:

1. **Given** la función desactivada o no disponible, **When** se abre la red, **Then** se muestran sectores y registros con un aviso, sin líneas de parecido.
2. **Given** registros todavía en preparación, **When** se abre la red, **Then** se indica cuántos faltan.

### Edge Cases

- Dos registros muy parecidos de **empresas distintas** no se unen.
- Una persona sin permiso sobre un registro no ve ni el registro ni sus líneas, ni puede deducir que existe por un contador o un aviso.
- Si se revoca un permiso, la siguiente consulta ya no muestra esas relaciones.
- Un registro con contenido contradictorio sin resolver no debe presentar la relación como confirmación de su contenido.
- Muchos registros parecidos entre sí no deben convertir la red en una maraña ilegible: cada registro muestra como máximo una relación.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema DEBE mostrar en la vista de red una línea entre dos registros de la misma empresa cuando su contenido vigente sea suficientemente parecido.
- **FR-002**: Las líneas de parecido DEBEN distinguirse visualmente de las de pertenencia a un sector, con una leyenda que lo explique.
- **FR-003**: El sistema NO DEBE relacionar registros de empresas distintas.
- **FR-004**: Una relación solo DEBE mostrarse a quien tenga permiso vigente para leer ambos registros, comprobado en cada consulta.
- **FR-005**: Dos registros DEBEN unirse solo cuando cada uno es el más parecido al otro y superan el umbral de parecido; cada registro muestra como máximo una relación. (Decisión del usuario del 2026-12-11 para cumplir SC-001.)
- **FR-006**: La ventana de detalle de un registro DEBE listar sus relacionados y permitir abrirlos.
- **FR-007**: Las relaciones DEBEN calcularse solo sobre el conocimiento vigente de la wiki; nunca sobre las fuentes originales, versiones obsoletas ni contenido retirado.
- **FR-008**: Los registros existentes y los nuevos DEBEN prepararse automáticamente, sin modificar su contenido; un fallo de preparación no DEBE impedir guardar y DEBE poder reintentarse.
- **FR-009**: Las líneas de parecido, la búsqueda por significado y la recuperación 70/30 DEBEN activarse y desactivarse juntas, y solo tras superar las comprobaciones de la especificación 006 (FR-008 y SC-003): al menos 90 % de aciertos en las consultas de prueba y ningún contenido sin permiso, en la web y en el canal de agentes.
- **FR-010**: Con la función desactivada o no disponible, la pantalla DEBE informarlo y conservar sectores, registros y lista.
- **FR-011**: Una línea de parecido es una sugerencia calculada: NO DEBE crear dependencias, enlaces ni conocimiento nuevo.
- **FR-012**: La comparación DEBE hacerse con un modelo de significado que se ejecute en el propio equipo; el texto de los registros NO DEBE salir de él. El modelo se descarga una sola vez, en la instalación, y no se descarga nada durante el uso.
- **FR-013**: La vista de red DEBE agrupar los registros primero por sector y, dentro de cada sector, en una sección identificada por empresa, de modo que la empresa se reconozca sin depender del color. La DepthWiki global no tiene vista de red.

### Key Entities

- **Registro**: conocimiento vigente de una empresa; pertenece a un sector.
- **Huella de significado**: representación calculada del contenido vigente de un registro, usada solo para comparar. Se descarta cuando el contenido deja de estar vigente.
- **Relación de parecido**: par de registros de la misma empresa con su grado de cercanía. Es derivada y se puede recalcular; no es un enlace creado por una persona.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: En un conjunto de prueba sintético de al menos 20 registros, 8 de cada 10 líneas mostradas unen registros que una persona considera del mismo tema.
- **SC-002**: Ninguna línea une registros de empresas distintas ni expone un registro sin permiso, en el 100 % de los casos probados.
- **SC-003**: Un registro nuevo aparece relacionado en menos de un minuto.
- **SC-004**: Con 100 registros visibles, la red se muestra en menos de 3 segundos.
- **SC-005**: Con la función desactivada, todas las tareas de la pantalla de sectores siguen disponibles.

## Assumptions

- El alcance es el entorno local; instalarlo en el servidor de la empresa queda fuera.
- El aislamiento entre empresas es el mismo que en el grafo de dependencias (especificación 009). Las líneas entre sectores aparecen solo dentro de una misma empresa, cuando un registro fue movido a mano a otro sector.
- La DepthWiki global queda fuera del alcance: no tiene vista de red.
- La función reutiliza la búsqueda por significado de la especificación 006 y la pantalla de sectores de la 011.
- La vista de red actual (registros alrededor de su sector) es la base; se reorganiza en secciones por empresa y sobre ella se dibujan las líneas.
- El grafo de dependencias técnicas no cambia. La recuperación 70/30 no cambia su lógica; al activar la función empieza a usar resultados por significado.
- Las pruebas automatizadas usan datos sintéticos.
