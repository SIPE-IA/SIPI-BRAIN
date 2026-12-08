# Feature Specification: Mapa visual por cuadros de capas de memoria y reglas de destino

**Feature Branch**: `007-layered-memory-ui` (identificador de directorio Spec Kit: `002-layered-memory-ui`)

**Created**: 2026-12-07

**Status**: Draft

**Input**: Descripción del usuario e imagen de referencia adjunta: «quiero que lleves la UI a la siguiente forma ya que esto permite una mejor visualizacion de todo lo que se esta guardando dentro de todas las UI lo idea sera facil de identificar pero solo debe ser cuadros y en el caso de los llmwiki con espacio para cada empresa ahi deberia hacer que cuando lo toque se despliguieguen todas las empresas y bueno lo demas tambien deberian hacer lo mismo de la deeph wiki privada por agente y la local tambien una opcion dende permite decidir que va en cada llmwiki por ejemplo capa llmwiki por empresa va la logica privada de cada empresa , llmwiki pero de deeph local deben ir la logica propia de cada agente despues la global es la logica que se reparte por cada empresa pero creo que aun debemnos aclarar y mejorar esto porque hay que explorar esos limitwes».

Esta especificación extiende la definición base de tres capas de memoria establecida en `specs/001-sipibrain-collective-memory/spec.md` para dotar a la interfaz de SIPI-brain de una vista estructural basada exclusivamente en cuadros desplegables (agentes, `LLMWiki` con compartimentos por empresa, `DepthWiki privado` y `DepthWiki global`) y de una opción explícita para gobernar qué tipo de conocimiento corresponde a cada capa, respetando el aislamiento por agente, los compartimentos empresariales, la mediación de SIPI Nexus y la exclusión absoluta de secretos.

## Clarifications

### Session 2026-12-07

- Q: ¿Cuál es el alcance exacto de `DepthWiki global` respecto a las empresas? → A: Opción A. `DepthWiki global` es estrictamente transversal y agnóstica de empresa: solo admite patrones generalizados y aprobados que aplican de forma transversal, sin datos privados, sin referencias a fuentes privadas y sin distribución selectiva por empresa (en línea con `001 FR-017`).
- Q: ¿Qué alcance operativo debe tener la opción para decidir qué va en cada capa? → A: Opción A. El administrador del piloto define y edita las reglas o criterios de gobierno de cada capa (visibles en cada cuadro), y al aportar conocimiento nuevo el usuario autorizado selecciona la capa destino (`LLMWiki` + empresa, `DepthWiki privado` del agente o propuesta para `DepthWiki global` sujeta a aprobación explícita). La reclasificación o promoción de registros ya existentes queda fuera de este alcance.
- Q: ¿Qué visibilidad por rol debe aplicar en el mapa por cuadros y al consultar `DepthWiki privado` desde la interfaz? → A: Opción A. Visibilidad estrictamente autorizada para todos los roles (programadores y administrador): cada usuario ve únicamente las columnas de agentes, los compartimentos de empresa y las entradas de `DepthWiki privado` correspondientes a los agentes y ámbitos empresariales que tiene asignados y autorizados, además de los patrones aprobados en `DepthWiki global`. Los agentes, empresas o entradas no autorizadas no se muestran en el mapa ni revelan metadatos de su existencia.
- Q: Cuando una persona autorizada guarda o consulta conocimiento en `DepthWiki privado`, ¿la asociación a una empresa debe ser opcional y quién puede escribir allí desde la interfaz? → A: En la interfaz actual, `DepthWiki privado` almacena la lógica operativa y forma de trabajar propia de cada agente (cómo trabaja o desarrolla proyectos ese agente), no lógica privada empresarial; por ello no requiere vincularse a una empresa al guardarse desde la UI y permite escritura/consulta a los usuarios asignados a ese agente (manteniendo el filtro de aislamiento si existiera alguna entrada heredada o registrada por el agente con ámbito de empresa). `DepthWiki global` reúne la lógica generalizada y aprobada reciclable en todo el flujo agéntico.
- Q: ¿Quién debe poder aprobar o rechazar las propuestas enviadas a `DepthWiki global` desde la nueva interfaz, y debe poderse revisar esa cola al desplegar el cuadro `DepthWiki global`? → A: Opción A. Solo una cuenta designada como aprobadora de publicación global (autoridad independiente del rol de administrador del piloto) puede ver y aprobar o rechazar propuestas pendientes al desplegar el cuadro `DepthWiki global`; cualquier usuario autenticado puede consultar los patrones aprobados y enviar nuevas propuestas.
- Q: ¿Cómo deben operar las reglas de gobierno por capa que edita el administrador para decidir qué va en cada capa? → A: Opción A. El administrador edita criterios descriptivos y ejemplos por capa (visibles en cada cuadro y junto al selector de destino al guardar), mientras las validaciones estructurales críticas (empresa obligatoria en `LLMWiki`, aislamiento por agente en `DepthWiki privado`, y confirmación de ausencia de datos privados más aprobación designada en `DepthWiki global`) las hace cumplir siempre el sistema de forma fija.
- Q: Al tocar un cuadro del mapa (`LLMWiki`, `DepthWiki privado` o `DepthWiki global`), ¿cómo debe desplegarse su contenido? → A: Opción A. El mapa de cuadros permanece visible arriba como referencia fija; tocar cualquier cuadro lo marca como activo y abre un único cuadro desplegable de inspección debajo del mapa (en `LLMWiki` despliega primero los cuadros de empresa y, al elegir una empresa, sus registros). Seleccionar otro cuadro sustituye por completo el detalle anterior para evitar mezclar contextos.
- Q: ¿En qué idioma deben mostrarse las etiquetas y textos visibles de la nueva interfaz por cuadros? → A: Opción B. Las etiquetas y textos visibles del mapa por cuadros y sus vistas asociadas deben presentarse en español profesional coherente con el diagrama de referencia (`Agente`, `Identidad + puerto`, `LLMWiki`, `DepthWiki privado`, `Experiencias locales`, `DepthWiki global`, `Empresa`), como excepción explícita solicitada por el usuario respecto al inglés por defecto del piloto anterior; el código y los identificadores internos permanecen en inglés.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Visualizar el mapa general de capas de memoria por cuadros (Priority: P1)

Como usuario autorizado de SIPI-brain, quiero visualizar la memoria del sistema mediante un esquema limpio compuesto únicamente por cuadros organizados por agente y por capa (`Agente` con identidad y puerto, `LLMWiki` con espacio por empresa, `DepthWiki privado` por agente y `DepthWiki global` transversal), para identificar de un vistazo dónde se guarda cada tipo de conocimiento sin sobrecarga visual.

**Why this priority**: Es la estructura central solicitada; transforma una navegación fragmentada en un mapa mental inmediato y verificable de todas las capas de memoria del sistema.

**Independent Test**: Abrir la vista principal con varios agentes registrados y datos ficticios en las tres capas; comprobar que cada agente se muestra como una columna de cuadros (identidad y puerto, `LLMWiki`, `DepthWiki privado`) sobre el cuadro transversal de `DepthWiki global`, manteniendo una presentación limpia basada solo en cuadros y respetando las restricciones de acceso vigentes.

**Acceptance Scenarios**:

1. **Given** al menos tres agentes asignados al usuario con identidad, puerto y memoria en distintas capas, **When** el usuario abre la vista principal de SIPI-brain, **Then** visualiza un mapa estructurado solo por cuadros donde cada agente autorizado muestra su cuadro de identidad y puerto, su cuadro de `LLMWiki` (indicando compartimentos de empresa autorizados), su cuadro de `DepthWiki privado` y, en la base transversal, el cuadro de `DepthWiki global`.
2. **Given** un cuarto agente registrado y asignado al usuario, **When** se abre la vista principal, **Then** el mapa incorpora la nueva columna de cuadros sin limitarse a tres agentes de ejemplo ni alterar los permisos existentes; un agente no asignado no aparece en el mapa.
3. **Given** una sesión activa con agentes visibles, **When** el usuario inspecciona las conexiones estructurales entre cuadros, **Then** distingue claramente qué capas pertenecen a un agente y qué transferencias requieren autorización mediada, sin dar a entender que existe intercambio libre entre agentes.

---

### User Story 2 - Desplegar los compartimentos de empresa dentro del cuadro LLMWiki (Priority: P1)

Como usuario autorizado, quiero que al tocar o seleccionar el cuadro `LLMWiki` de un agente se desplieguen todas las empresas autorizadas dentro de ese espacio, para consultar la lógica privada y los registros de cada empresa por separado sin mezclar clientes ni agentes.

**Why this priority**: Permite inspeccionar el núcleo del conocimiento de trabajo por empresa dentro de la wiki única de cada agente, haciendo visible y navegable la separación empresarial.

**Independent Test**: Con un agente que dispone de compartimentos para Empresa A, Empresa B y Empresa C con registros ficticios distintos, seleccionar el cuadro `LLMWiki` del agente, comprobar que se despliegan los compartimentos de empresa autorizados y abrir Empresa A verificando que solo muestra el contenido de Empresa A y conserva su procedencia.

**Acceptance Scenarios**:

1. **Given** el cuadro `LLMWiki` de un agente con compartimentos configurados para varias empresas, **When** el usuario selecciona ese cuadro, **Then** se despliega la lista de empresas autorizadas pertenecientes a la `LLMWiki` de ese agente.
2. **Given** los compartimentos desplegados de un agente, **When** el usuario selecciona una empresa concreta, **Then** visualiza los registros (y proyectos cuando corresponda) asociados exclusivamente a esa empresa y agente, conservando autoría y procedencia, sin incluir registros de otras empresas ni de otros agentes.
3. **Given** un agente sin empresas asociadas o una empresa sin registros guardados, **When** el usuario despliega el cuadro `LLMWiki` o abre esa empresa, **Then** el sistema muestra un estado vacío explícito sin contenido inventado.

---

### User Story 3 - Desplegar DepthWiki privado por agente y DepthWiki global (Priority: P1)

Como usuario autorizado, quiero que al tocar o seleccionar el cuadro `DepthWiki privado` de un agente o el cuadro `DepthWiki global` ambos se desplieguen con la misma mecánica clara que el cuadro `LLMWiki`, para inspeccionar respectivamente la lógica y experiencias propias de cada agente y el conocimiento global aprobado.

**Why this priority**: Completa la visibilidad uniforme de las tres capas de memoria definidas en la arquitectura de referencia sin introducir patrones de navegación inconsistentes.

**Independent Test**: Seleccionar el cuadro `DepthWiki privado` de un agente para comprobar que despliega sus experiencias locales autorizadas aisladas de otros agentes, y seleccionar el cuadro `DepthWiki global` para comprobar que despliega únicamente patrones aprobados y generalizados sin datos privados ni secretos.

**Acceptance Scenarios**:

1. **Given** un agente asignado al usuario con entradas de lógica operativa propia en su `DepthWiki privado`, **When** el usuario selecciona el cuadro `DepthWiki privado` de ese agente, **Then** se despliegan las formas de trabajo y lógica propia de ese agente sin exigir contexto de empresa y sin mostrar entradas de otros agentes (y si existiera alguna entrada vinculada a una empresa específica, solo se muestra si el usuario también tiene permiso sobre esa empresa).
2. **Given** patrones aprobados y candidatos pendientes o con datos privados en el sistema, **When** un usuario autenticado sin designación de aprobador global selecciona el cuadro `DepthWiki global`, **Then** se despliegan únicamente los patrones aprobados que cumplen las reglas de publicación global, sin exponer candidatos pendientes, material privado ni referencias a fuentes privadas.
3. **Given** propuestas pendientes de publicación global, **When** una cuenta designada como aprobadora de publicación global despliega el cuadro `DepthWiki global`, **Then** puede revisar dichas propuestas y aprobarlas o rechazarlas confirmando ausencia de información privada; una cuenta sin esa designación (incluido un administrador no designado) no puede ver la cola ni emitir decisiones.
4. **Given** un cuadro `DepthWiki privado` o `DepthWiki global` sin entradas disponibles, **When** el usuario lo selecciona, **Then** se informa explícitamente de que no existen registros en esa capa.

---

### User Story 4 - Decidir y gobernar qué conocimiento va en cada capa (Priority: P2)

Como responsable autorizado o colaborador de SIPI-brain, quiero contar con una opción explícita que permita definir y aplicar qué tipo de lógica o conocimiento corresponde a cada capa (`LLMWiki` por empresa, `DepthWiki privado` de cada agente y `DepthWiki global`), para establecer límites claros y evitar que la información privada empresarial, la lógica local del agente y el conocimiento global se mezclen por error.

**Why this priority**: Sin reglas claras y visibles sobre qué pertenece a cada capa, la visualización por cuadros pierde valor de gobierno y aumenta el riesgo de contaminar capas entre empresas o agentes.

**Independent Test**: Abrir la opción de gobierno/clasificación de capas, revisar o configurar los criterios asignados a cada capa (por ejemplo: lógica privada de empresa en `LLMWiki`, lógica propia del agente en `DepthWiki privado` y patrones compartidos aprobados en `DepthWiki global`) y comprobar que la clasificación guía o controla la ubicación de registros sin permitir publicación privada directa en `DepthWiki global`.

**Acceptance Scenarios**:

1. **Given** un usuario autorizado en la opción de definición de contenido por capa, **When** consulta las reglas vigentes, **Then** visualiza con claridad los criterios definidos para `LLMWiki` por empresa, `DepthWiki privado` por agente y `DepthWiki global`, reflejados también en sus respectivos cuadros.
2. **Given** un administrador del piloto editando las reglas de gobierno por capa, **When** guarda los criterios actualizados, **Then** las nuevas reglas persisten y se muestran en la vista de los cuadros correspondientes.
3. **Given** un usuario autorizado aportando conocimiento nuevo, **When** selecciona la capa destino (`LLMWiki` con empresa, `DepthWiki privado` o propuesta para `DepthWiki global`), **Then** el sistema valida los datos requeridos para ese destino y, si el destino es `DepthWiki global`, registra el aporte como propuesta pendiente de aprobación sin publicarlo automáticamente ni exponer lógica privada de una empresa.
4. **Given** un usuario sin rol de administrador intentando modificar las reglas de gobierno de capas, **When** solicita guardar cambios de reglas, **Then** la operación se deniega y las reglas vigentes permanecen intactas.

---

### Edge Cases

- **Escalabilidad más allá de tres ejemplos**: Cuando existan más de tres agentes o más de tres empresas dentro de una `LLMWiki`, el mapa de cuadros y el despliegue de empresas deben seguir siendo legibles y navegables sin truncar ni ocultar elementos autorizados.
- **Permisos parciales o ausencia de autorización**: Si un usuario solo tiene asignados ciertos agentes o empresas, el mapa oculta completamente las columnas de agentes, los compartimentos empresariales y las entradas de `DepthWiki privado` no autorizados, sin revelar contenido ni metadatos de su existencia; si el usuario no tiene ningún agente asignado, solo visualiza el estado vacío correspondiente y el cuadro de `DepthWiki global` aprobado.
- **Intento de mezclar empresas en una misma vista**: Desplegar el compartimento de Empresa A en Agente A y luego abrir Empresa B o Agente B debe sustituir o separar inequívocamente el contexto activo para que no se atribuyan registros a la empresa o agente equivocados.
- **Publicación indebida hacia DepthWiki global**: Si alguien intenta clasificar información identificable de una empresa o una experiencia privada sin generalizar como contenido global, el sistema bloquea su publicación directa en `DepthWiki global`.
- **Presencia de secretos locales**: Los secretos registrados en la sección local de secretos nunca deben aparecer dentro de los cuadros de `LLMWiki`, `DepthWiki privado` ni `DepthWiki global`, ni al desplegarlos ni al clasificar contenido.
- **SIPI Nexus no disponible o transferencia no aprobada**: Los indicadores visuales de transferencia entre agentes o capas no habilitan intercambios automáticos ni permiten omitir la aprobación manual requerida en el piloto.
- **Conflictos de edición pendientes**: Si un registro dentro de un compartimento de empresa tiene propuestas concurrentes pendientes de resolución manual, al desplegar y abrir ese compartimento debe mantenerse visible el estado pendiente sin elegir automáticamente una propuesta vigente.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema DEBE presentar una vista principal basada exclusivamente en cuadros claramente identificables que reflejen la estructura de memoria: un cuadro superior por cada agente registrado (con identidad y puerto), debajo su cuadro de `LLMWiki` (con espacio lógico para sus compartimentos de empresa), debajo su cuadro de `DepthWiki privado` (experiencias locales) y un cuadro inferior transversal de `DepthWiki global`. La vista DEBE admitir N agentes de forma dinámica, tratando A, B y C únicamente como ejemplos ilustrativos.
- **FR-002**: Al seleccionar un cuadro `LLMWiki` de un agente, la interfaz DEBE mantener visible el mapa superior, marcar ese cuadro como activo y abrir debajo un único cuadro desplegable de inspección con los cuadros de compartimentos de empresa autorizados correspondientes a ese agente; al seleccionar una empresa, DEBE mostrar exclusivamente los registros (y proyectos cuando corresponda) de esa empresa y agente, conservando autoría, procedencia y separación estricta entre empresas y agentes.
- **FR-003**: Al seleccionar un cuadro `DepthWiki privado` de un agente o el cuadro `DepthWiki global`, la interfaz DEBE aplicar exactamente la misma mecánica de mapa superior fijo más un único cuadro desplegable de inspección debajo, marcando el cuadro activo, sustituyendo cualquier contexto previamente abierto e identificando claramente la capa activa, el agente propietario cuando corresponda y el ámbito de los registros mostrados.
- **FR-004**: El mapa visual por cuadros DEBE aplicar visibilidad estrictamente autorizada para todos los roles (incluidos programadores y administrador del piloto): cada usuario DEBE ver únicamente las columnas de agentes asignados, los compartimentos de empresa autorizados en `LLMWiki`, las entradas del `DepthWiki privado` de sus agentes asignados (filtrando además cualquier entrada vinculada a una empresa si el usuario carece de permiso sobre ella) y los patrones aprobados de `DepthWiki global`. Los agentes, empresas y entradas no autorizadas NO DEBEN mostrarse en el mapa ni exponer contenido o metadatos que revelen su existencia. El acceso humano al `DepthWiki privado` de un agente asignado NO habilita que otros agentes consulten ni reciban esas entradas.
- **FR-005**: El sistema DEBE mantener fronteras estrictas entre las tres capas: lógica y conocimiento privado de cada empresa en `LLMWiki` (dentro del compartimento de la empresa correspondiente); lógica operativa, formas de trabajo y manera específica de desarrollar proyectos propias de cada agente en `DepthWiki privado` (sin exigir asociación empresarial al registrarse desde la interfaz, y con lectura/escritura permitida a usuarios asignados a ese agente); y únicamente patrones generalizados, transversales y aprobados reciclables en todo el flujo agéntico en `DepthWiki global` —sin datos privados, sin referencias a fuentes privadas y sin destino selectivo a empresas particulares, en continuidad con `001 FR-017`. Ninguna entrada privada ni dato identificable de una empresa DEBE publicarse automáticamente en `DepthWiki global`.
- **FR-006**: La interfaz DEBE proporcionar una opción de gobierno y destino por capa con dos capacidades coordinadas: (1) permitir exclusivamente al administrador del piloto definir y editar criterios descriptivos y ejemplos de qué tipo de contenido corresponde a `LLMWiki` por empresa, `DepthWiki privado` por agente y `DepthWiki global`, mostrando esas reglas en cada cuadro correspondiente y junto al selector de destino; y (2) permitir a los usuarios autorizados seleccionar la capa destino al aportar nuevo conocimiento (`LLMWiki` con compartimento de empresa obligatorio, `DepthWiki privado` del agente sin exigir empresa, o propuesta para `DepthWiki global`). Las validaciones estructurales críticas (compartimento de empresa en `LLMWiki`, aislamiento por agente en `DepthWiki privado`, y confirmación explícita de ausencia de datos privados más aprobación previa en `DepthWiki global`) DEBEN permanecer fijas y aplicadas por el sistema independientemente del texto de las reglas editables. Las propuestas para `DepthWiki global` DEBEN quedar pendientes y solo una cuenta designada como aprobadora de publicación global (independiente del rol de administrador del piloto) DEBE poder verlas y aprobarlas o rechazarlas al desplegar el cuadro `DepthWiki global`, verificando la ausencia de datos privados. Un usuario sin rol de administrador no DEBE poder modificar las reglas de gobierno, y un usuario sin designación de aprobador global no DEBE poder revisar ni aprobar propuestas globales. La reclasificación o promoción de registros ya existentes entre capas queda fuera de este alcance.
- **FR-007**: El mapa visual DEBE representar la frontera de gobierno e intercambio autorizado (control de registro y aprobación asociado a SIPI Nexus y aprobación manual del piloto) diferenciando propiedad local de transferencia autorizada, sin permitir eludir la mediación ni asumir la disponibilidad real de SIPI Nexus.
- **FR-008**: El sistema DEBE excluir completamente los valores de secretos locales de todos los cuadros de memoria (`LLMWiki`, `DepthWiki privado` y `DepthWiki global`) y de cualquier flujo de despliegue o clasificación entre capas, manteniendo la gestión de secretos en su sección independiente.
- **FR-009**: El sistema DEBE mantener accesibles sin regresiones las operaciones vigentes del piloto (búsqueda manual, aportación colaborativa, gestión de asignaciones por el administrador, resolución manual de conflictos concurrentes y creación de secretos locales) junto con la nueva vista por cuadros.
- **FR-010**: Cuando un agente no tenga empresas asociadas o una capa/compartimento desplegado no contenga registros, el sistema DEBE mostrar un mensaje explícito de estado vacío y no generar contenido simulado.
- **FR-011**: Las etiquetas, encabezados y textos visibles del mapa visual por cuadros y de sus vistas de inspección y gobierno por capa DEBEN presentarse en español profesional coherente con el diagrama de referencia (`Agente`, `Identidad + puerto`, `LLMWiki`, `DepthWiki privado`, `Experiencias locales`, `DepthWiki global`, `Empresa`).

### Key Entities *(include if feature involves data)*

- **Cuadro de agente**: Representación visual de un agente registrado en el mapa; muestra su identidad y puerto y agrupa verticalmente sus capas propias (`LLMWiki` y `DepthWiki privado`).
- **Cuadro LLMWiki y compartimentos de empresa**: Representación de la memoria de trabajo de un agente; al desplegarse enumera los compartimentos de empresa autorizados (por ejemplo Empresa A, Empresa B, Empresa C o N empresas) y da acceso a los registros y proyectos de cada empresa de forma aislada.
- **Cuadro DepthWiki privado**: Representación de la lógica operativa, formas de trabajo y manera específica de abordar proyectos propias de un agente concreto, independiente de una empresa por defecto, aislada de otros agentes y respetuosa del aislamiento empresarial si alguna entrada estuviera asociada a una empresa.
- **Cuadro DepthWiki global**: Representación transversal en la base del mapa que agrupa la lógica y patrones aprobados y generalizados reciclables en todo el flujo agéntico, separados de las fuentes originales y de los datos privados de empresa.
- **Regla de destino por capa**: Criterios descriptivos y ejemplos gestionados por el administrador desde la interfaz que explican qué tipo de conocimiento pertenece a cada capa (`LLMWiki` por empresa, `DepthWiki privado` por agente y `DepthWiki global`); se muestran como guía en cada cuadro y junto al selector de destino, complementando las validaciones estructurales fijas del sistema.
- **Indicador de transferencia autorizada**: Señalización visual de la frontera mediada entre agentes y capas que distingue el acceso propio de la transferencia sujeta a registro y aprobación.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: En pruebas de uso con participantes autorizados, el 100 % identifica en menos de 15 segundos a qué agente, capa de memoria y empresa pertenece un registro mostrado desde la vista principal por cuadros.
- **SC-002**: En el 100 % de los escenarios de despliegue del cuadro `LLMWiki`, se muestran únicamente los compartimentos de empresa autorizados para ese agente y cero registros pertenecientes a otra empresa o a otro agente.
- **SC-003**: En el 100 % de los escenarios de despliegue de `DepthWiki privado` y `DepthWiki global`, ambos responden con el mismo flujo de interacción, con cero fugas de entradas privadas o pendientes dentro de `DepthWiki global` y cero apariciones de valores secretos en cualquier cuadro.
- **SC-004**: En el 100 % de los casos de capas o compartimentos sin contenido, la interfaz informa explícitamente la ausencia de registros y produce cero elementos inventados.
- **SC-005**: Al menos el 90 % de los usuarios de prueba comprende y aplica correctamente en su primer intento la regla de destino correspondiente a cada capa mediante la opción de clasificación, sin introducir información privada empresarial en `DepthWiki global`.
- **SC-006**: El 100 % de las capacidades base del piloto ya verificadas (búsqueda manual, aportación colaborativa, asignaciones de administrador, conflictos concurrentes y secretos locales) permanece accesible y funcional tras incorporar la vista por cuadros.

## Assumptions

- Esta especificación se apoya en el modelo base de tres capas, permisos del piloto y exclusión de secretos definidos en `specs/001-sipibrain-collective-memory/spec.md` y en `.specify/memory/constitution.md`; no deroga ningún principio constitucional.
- A, B y C en el diagrama de referencia son ejemplos ilustrativos; tanto agentes como empresas son colecciones dinámicas de tamaño N.
- La restricción visual «solo debe ser cuadros» se entiende como una presentación modular basada en contenedores limpios y claramente delimitados por agente y por capa, evitando decoración innecesaria que dificulte distinguir la ubicación de los datos.
- La integración en vivo con SIPI Nexus sigue fuera del alcance de implementación directa mientras no existan contratos y habilitación reales; el mapa refleja su frontera de gobierno y mantiene la aprobación manual del piloto.
- Por decisión explícita del usuario en esta especificación, las etiquetas y textos visibles del mapa por cuadros y de sus vistas asociadas se presentan en español profesional coherente con el diagrama de referencia (reemplazando el inglés por defecto de la interfaz anterior en estas vistas), mientras el código y los identificadores internos continúan en inglés conforme a `AGENTS.md`.
- Las pruebas continuarán usando exclusivamente datos y secretos ficticios hasta que SIPECOM valide formalmente políticas de protección de datos y roles productivos.
- La reclasificación o promoción de registros ya existentes de una capa a otra queda fuera de alcance en esta entrega; la elección de capa aplica al aportar conocimiento nuevo junto con el catálogo de reglas por capa.
