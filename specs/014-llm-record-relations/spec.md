# Feature Specification: Relaciones entre registros confirmadas y explicadas por IA

**Feature Branch**: `014-llm-record-relations`

**Created**: 2026-12-11

**Status**: Draft

**Input**: User description: "entonces usemos el CLI CLAUDE para manetener el sipi brain para las relaciones entre vectores"

## Clarifications

### Session 2026-12-11

- Q: ¿Qué empresas puede revisar Claude, es decir, de cuáles sale el texto de los registros hacia Anthropic? → A: Todas, en cuanto Claude esté disponible, igual que la clasificación por sectores.
- Q: Mientras Claude no ha revisado un par de registros parecidos, ¿la pantalla debe mostrar ya esa línea? → A: Sí, punteada y marcada como «no confirmada».

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Ver por qué dos registros están conectados (Priority: P1)

Una persona abre la pantalla de sectores, ve la red de registros y, al tocar una línea, lee en una frase por qué esos dos registros se relacionan.

**Why this priority**: Hoy la línea solo indica parecido; sin motivo la red es difícil de interpretar.

**Independent Test**: Con dos registros sintéticos sobre el mismo problema, la red muestra una línea y al tocarla aparece un motivo legible.

**Acceptance Scenarios**:

1. **Given** dos registros de una empresa que describen el mismo incidente, **When** SIPI Brain termina de revisarlos, **Then** quedan unidos con un tipo de relación y un motivo de una frase.
2. **Given** dos registros que comparten vocabulario pero tratan asuntos distintos, **When** son revisados, **Then** no queda ninguna línea entre ellos.

---

### User Story 2 - Las conexiones se mantienen solas (Priority: P2)

Cuando entra un registro nuevo, SIPI Brain revisa con qué registros se relaciona sin que nadie lo pida y la red se actualiza.

**Why this priority**: El valor es que SIPI Brain cuide su propia memoria.

**Independent Test**: Guardar un registro sintético relacionado con uno existente y comprobar que la conexión aparece sin ninguna acción manual.

**Acceptance Scenarios**:

1. **Given** una empresa con registros ya revisados, **When** se guarda uno nuevo, **Then** solo se revisan los pares en los que participa ese registro.
2. **Given** un par ya revisado, **When** SIPI Brain vuelve a ejecutarse o se reinicia, **Then** ese par no se vuelve a consultar.
3. **Given** un registro retirado, **When** se muestra la red, **Then** sus conexiones no aparecen.

---

### User Story 3 - La pantalla sigue útil si la IA no está disponible (Priority: P3)

Si la IA no responde o no está configurada, la red se sigue viendo y la pantalla lo dice.

**Why this priority**: Evita que un fallo externo deje la pantalla vacía o muestre como confirmado algo que no lo está.

**Independent Test**: Desactivar la IA y abrir la pantalla.

**Acceptance Scenarios**:

1. **Given** la IA sin configurar, **When** se abre la pantalla, **Then** se ven las líneas por parecido, marcadas como no confirmadas.
2. **Given** pares aún sin revisar, **When** se abre la pantalla, **Then** esos pares se ven como líneas punteadas «no confirmadas» y se indica cuántos faltan.

### Edge Cases

- La IA responde algo que no se puede interpretar: el par queda pendiente y se reintenta más tarde, sin crear conexión.
- Un texto de registro contiene instrucciones dirigidas a la IA: se trata solo como contenido y no puede cambiar nada más que el veredicto de ese par.
- Una empresa con cientos de registros: la cantidad de consultas está limitada por registro.
- La IA falla repetidamente: los reintentos se espacian y no bloquean el resto del sistema.
- Un par concreto falla 3 veces (error o respuesta ilegible): se deja sin confirmar y se revisan los demás.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: SIPI Brain MUST proponer como candidatos solo pares de registros parecidos de la misma empresa: cada registro elige hasta 5 (puede además ser elegido por otros).
- **FR-002**: SIPI Brain MUST pedir a la IA, para cada par candidato, un veredicto: si se relacionan, el tipo de relación (mismo asunto, uno depende del otro, uno corrige o contradice al otro) y un motivo de una sola frase en español.
- **FR-003**: SIPI Brain MUST guardar cada veredicto, positivo o negativo, con el modelo usado y la fecha, y no volver a pedirlo mientras ambos registros no cambien.
- **FR-004**: La revisión MUST ocurrir en segundo plano sin retrasar el guardado ni la lectura de registros.
- **FR-005**: La pantalla MUST mostrar las relaciones confirmadas con su tipo y motivo, y distinguirlas de las líneas solo por parecido. Las relaciones confirmadas MUST mostrarse aunque la comparación por parecido esté preparándose o apagada.
- **FR-006**: Una persona MUST ver solo relaciones entre registros que ya tiene permiso para leer; nunca se crean relaciones entre empresas distintas.
- **FR-007**: Los registros que parecen contener secretos MUST NOT enviarse a la IA; sus pares se muestran como «no confirmada» y no cuentan como pendientes de revisión.
- **FR-008**: Sin IA disponible, la pantalla MUST seguir mostrando las líneas por parecido e indicar que no están confirmadas.
- **FR-009**: La IA MUST NOT poder ejecutar herramientas, modificar registros ni cambiar permisos; solo devuelve el veredicto.
- **FR-010**: La revisión MUST aplicarse a todas las empresas en cuanto la IA esté disponible, sin activación por empresa.
- **FR-011**: Un par candidato aún sin veredicto MUST mostrarse como línea punteada marcada «no confirmada»; al recibir el veredicto pasa a confirmada o desaparece.

### Key Entities

- **Veredicto de relación**: resultado de revisar un par de registros de una empresa: relacionado o no, tipo, motivo, modelo y fecha.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: En un conjunto sintético de 40 pares etiquetados a mano, el veredicto coincide con la etiqueta en al menos 34.
- **SC-002**: Un registro nuevo muestra sus relaciones en menos de 5 minutos con la IA disponible.
- **SC-003**: Reiniciar el sistema sin registros nuevos no vuelve a consultar ningún par con veredicto guardado; solo pueden reintentarse los pares que fallaron.
- **SC-004**: El 100 % de las líneas confirmadas muestra un motivo.

## Assumptions

- La IA es el CLI de Claude con un modelo Haiku, igual que la clasificación por sectores existente (spec 011); el modelo es configurable.
- El parecido entre vectores (spec 012) sigue eligiendo los candidatos; la IA decide cuáles se confirman.
- Las pruebas usan datos sintéticos. El contenido revisado sale hacia Anthropic, de todas las empresas; la confirmación de SIPECOM para hacerlo con datos reales de clientes sigue pendiente y es un riesgo aceptado al elegir la revisión automática.
- La corrección manual de relaciones por una persona queda fuera de alcance.
