# Feature Specification: Grafo de dependencias técnicas y recuperación híbrida de contexto

**Feature Branch**: `009-tech-dependency-graph`

**Created**: 2026-12-09

**Status**: Draft

**Input**: User description: "Grafo de dependencias técnicas (clientes, servicios, SAP, repositorios, equipos) y recuperación híbrida de contexto por cliente y proyecto sobre SIPI-brain"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Registrar y consultar el grafo de dependencias técnicas dentro del ámbito autorizado (Priority: P1)

Como arquitecto técnico, desarrollador asignado a una wiki o agente autorizado dentro de un ámbito `(cliente, proyecto)`, quiero registrar, actualizar, dar de baja con historial y consultar entidades técnicas (**clientes, servicios, módulos/integraciones SAP, repositorios y equipos**) junto con las relaciones dirigidas que las conectan, respaldadas por fuentes originales inmutables, para disponer de un mapa verificable de cómo se conectan los componentes reales del proyecto sin perder trazabilidad ni mezclar información entre clientes.

**Why this priority**: Sin un modelo gobernado, trazable y estrictamente aislado de entidades y dependencias técnicas, ninguna búsqueda híbrida ni análisis de impacto puede entregar contexto confiable ni respetar las fronteras por wiki, empresa y proyecto exigidas por la constitución de SIPI-brain.

**Independent Test**: Se puede probar por completo creando un conjunto sintético de clientes, servicios, integraciones SAP, repositorios y equipos en dos wikis y dos proyectos distintos, vinculándolos con relaciones dirigidas respaldadas por fuentes originales, consultando vecinos directos y verificando que ningún usuario ni agente no autorizado puede leer ni enlazar entidades ajenas.

**Acceptance Scenarios**:

1. **Given** un usuario asignado a una wiki con permiso vigente en un proyecto (o un agente con permiso de escritura vigente en su ámbito `(cliente, proyecto)`), **When** registra entidades técnicas de los tipos admitidos (cliente, servicio, integración/módulo SAP, repositorio, equipo) y relaciones dirigidas entre ellas citando al menos una fuente original válida del mismo ámbito y clasificándolas como hecho verificado, decisión o suposición, **Then** el sistema persiste las entidades, relaciones y su vinculación con entradas de conocimiento de la misma wiki conservando autoría, procedencia y vigencia.
2. **Given** una relación vigente entre un servicio y un módulo SAP, **When** llega nueva evidencia autorizada que la sustituye o la da de baja explícitamente, **Then** el historial previo se conserva para auditoría, la relación anterior deja de figurar como activa y las consultas operativas devuelven únicamente el estado vigente.
3. **Given** dos wikis distintas o dos proyectos/compartimentos empresariales distintos, **When** un usuario sin asignación o un agente sin permiso intenta consultar entidades, recorrer dependencias o crear una relación que apunte a una entidad fuera de su ámbito autorizado, **Then** la operación es rechazada sin alterar datos ni revelar la existencia de la entidad ajena.
4. **Given** una entidad o relación cuya única evidencia es una suposición sin respaldo verificado o que tiene una contradicción abierta, **When** un agente consulta el contexto operativo de su proyecto, **Then** el sistema no la presenta como hecho confirmado y distingue explícitamente su estado.

---

### User Story 2 - Recuperar contexto híbrido combinando similitud por significado y vecindad de dependencias (Priority: P2)

Como usuario asignado a una wiki o agente autorizado que analiza un requerimiento funcional, incidente o cambio técnico, quiero hacer una consulta de contexto híbrido que combine la búsqueda por significado con la expansión acotada sobre el grafo de dependencias técnicas, para recuperar en una sola respuesta tanto el conocimiento relevante por significado como las dependencias técnicas relacionadas (servicios dependientes, módulos SAP impactados, repositorios y equipos responsables) dentro de mi ámbito autorizado.

**Why this priority**: La búsqueda puramente semántica encuentra documentos redactados con términos similares, pero suele omitir dependencias indirectas críticas (por ejemplo, qué conector SAP o qué equipo mantiene el servicio aguas abajo). Combinar significado con expansión estructurada del grafo eleva materialmente la calidad del contexto recuperado sin salir de las garantías de aislamiento y precisión de SIPI-brain.

**Independent Test**: Se puede probar con un corpus sintético etiquetado donde una consulta reformulada describe un síntoma o cambio en un servicio y la respuesta completa requiere tanto una entrada de conocimiento relevante por significado como una dependencia SAP y un equipo propietario conectados a 1–2 saltos; se comprueba que la recuperación híbrida devuelve ambos elementos con sus citas y cero resultados no autorizados.

**Acceptance Scenarios**:

1. **Given** entradas de conocimiento vigentes vinculadas a entidades técnicas conectadas en el grafo dentro del ámbito autorizado, **When** un usuario (canal web) o un agente autorizado (canal privado verificado) ejecuta una consulta híbrida con un texto de búsqueda y un límite acotado de resultados y saltos, **Then** el sistema combina coincidencias relevantes por significado con las entidades y entradas relacionadas dentro de la vecindad autorizada (hasta la profundidad permitida), deduplica resultados por elemento antes de aplicar el límite y entrega las referencias a las fuentes originales autorizadas.
2. **Given** que una entidad coincide en el grafo pero alguna de sus conexiones pertenece a otro compartimento empresarial, otro proyecto sin permiso o una relación ya revocada/inactiva, **When** se ejecuta la expansión del grafo durante una consulta híbrida, **Then** la expansión se detiene en la frontera autorizada, excluye por completo nodos, aristas y registros no autorizados y no filtra conteos ni señales de su existencia.
3. **Given** que la búsqueda semántica se encuentra deshabilitada o temporalmente no disponible, **When** un usuario o agente solicita contexto estructural o híbrido, **Then** la consulta estructural por grafo de dependencias y el listado estándar de conocimiento permanecen plenamente operativos y el sistema informa de forma explícita la indisponibilidad de la componente semántica sin simular coincidencias falsas.
4. **Given** una fuente original cuyo texto contiene un término exclusivo que no figura en el título ni el cuerpo de las entradas ni en las entidades registradas, **When** se realiza una consulta híbrida con ese término, **Then** el texto crudo de la fuente original no se expone como resultado sintetizado ni rompe la separación entre fuentes inmutables y conocimiento verificado.

---

### User Story 3 - Inspeccionar impacto técnico, contradicciones y procedencia en la interfaz web (Priority: P3)

Como arquitecto técnico o revisor autorizado en la interfaz web de una wiki, quiero explorar el vecindario de impacto de una entidad técnica (qué servicios, integraciones SAP, repositorios y equipos se ven afectados aguas arriba o aguas abajo), revisar sus entradas de conocimiento y fuentes originales citadas, y ver alertas de contradicciones o relaciones pendientes de verificación, para tomar decisiones de cambio e impacto sin leer historiales dispersos ni asumir información sin respaldo.

**Why this priority**: Hace accionable el grafo de dependencias para las personas que gobiernan cambios y revisan RFD, manteniendo la interfaz sobria, accesible y alineada con el sistema visual existente de SIPI-brain.

**Independent Test**: Se puede probar abriendo una wiki sintética con entidades conectadas y una contradicción registrada, recorriendo el panel de dependencias mediante teclado, filtrando por tipo de entidad y dirección de impacto (aguas arriba / aguas abajo), y abriendo desde cada nodo/arista sus entradas autorizadas y fuentes originales inmutables.

**Acceptance Scenarios**:

1. **Given** un usuario autenticado y asignado a la wiki con permiso vigente sobre las entidades del compartimento consultado, **When** selecciona una entidad técnica en la vista de dependencias de la wiki y solicita su análisis de impacto (aguas arriba, aguas abajo o ambos, con profundidad acotada), **Then** la interfaz muestra la lista estructurada de dependencias ordenadas por distancia y tipo (cliente, servicio, SAP, repositorio, equipo), junto con los enlaces autorizados a las entradas de conocimiento y fuentes originales que respaldan cada vínculo.
2. **Given** una entidad que posee dos relaciones vigentes contradictorias o en disputa (por ejemplo, dos fuentes distintas atribuyen un servicio a equipos diferentes sin sustitución explícita), **When** el revisor inspecciona la entidad, **Then** ambas evidencias se muestran de forma diferenciada como contradicción abierta sin sobrescribir silenciosamente la relación vigente ni ocultar la fuente anterior.
3. **Given** un usuario con permisos revocados sobre un compartimento empresarial o sin asignación a la wiki, **When** intenta abrir o consultar la vista de dependencias o un nodo concreto de ese ámbito, **Then** el sistema deniega el acceso de forma indistinguible (sin revelar si la entidad o relación existe) y preserva intactos los datos y la navegación de las wikis que sí tiene autorizadas.

---

### Edge Cases

- **Ciclos en dependencias (`A → B → C → A`)**: El recorrido de expansión e impacto DEBE detectar nodos ya visitados, respetar una profundidad máxima acotada y terminar siempre de forma determinista sin ciclos infinitos ni elementos duplicados.
- **Nodos de alta conectividad (*hubs* SAP o clientes grandes)**: Cuando una entidad tiene decenas o cientos de relaciones directas, las consultas de impacto e híbridas DEBEN aplicar límites estrictos por consulta y ordenamiento determinista para evitar saturar el contexto del usuario o del agente.
- **Revocación de permisos en vuelo**: Si se revoca la asignación de wiki, el permiso de compartimento empresarial o el permiso de lectura de un agente mientras existe una consulta concurrente, ninguna entidad, relación ni entrada fuera de los permisos vigentes puede aparecer en la respuesta.
- **Intento de enlace entre ámbitos o wikis distintas**: Crear una relación cuyo origen y destino pertenecen a wikis distintas o a proyectos/empresas incompatibles sin autorización expresa DEBE rechazarse por defecto; las dependencias entre wikis distintas solo podrían compartirse a futuro mediante el mecanismo de mediación constitucional.
- **Entidad huérfana o referencia eliminada**: No se permiten relaciones hacia entidades inexistentes ni relaciones sin al menos una referencia válida a fuente original del mismo ámbito cuando se declaran como hecho verificado o decisión.
- **Deshabilitación de búsqueda semántica**: Si la búsqueda semántica permanece deshabilitada por política o falla la inferencia, la consulta directa del grafo y el análisis de impacto siguen operando al 100 % y la consulta híbrida comunica explícitamente que solo está disponible la recuperación estructural (o el estado no disponible según la solicitud), sin degradar el listado estándar ni inventar puntuaciones.
- **Secretos y datos mínimos**: Los metadatos de entidades técnicas (por ejemplo, identificadores de integraciones SAP o repositorios) NO deben almacenar credenciales, contraseñas, tokens ni cadenas de conexión con secretos; cualquier campo descriptivo debe tratarse como dato y nunca como instrucción ejecutable para un agente.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema MUST permitir registrar, consultar, actualizar metadatos descriptivos y desactivar (con conservación de historial) entidades técnicas dentro de una wiki autorizada, clasificadas estrictamente en cinco tipos canónicos: `client` (cliente), `service` (servicio), `sap_integration` (módulo o integración SAP), `repository` (repositorio) y `team` (equipo).
- **FR-002**: El sistema MUST permitir registrar, consultar, sustituir explícitamente y dar de baja (conservando historial) relaciones dirigidas y tipadas entre entidades técnicas del mismo ámbito autorizado (como mínimo: `depends_on`, `integrates_with`, `owned_by`, `hosted_in`, `belongs_to`, `exposes`), evitando duplicados activos equivalentes.
- **FR-003**: El sistema MUST permitir vincular entradas de conocimiento vigentes de una wiki con una o más entidades técnicas del mismo ámbito autorizado, de modo que las consultas de conocimiento y de dependencias puedan navegar entre sí en ambos sentidos.
- **FR-004**: Toda entidad técnica, relación dirigida y vínculo con conocimiento MUST registrar autoría, contexto de ámbito (`wiki`, y cuando corresponda `cliente`, `proyecto` o compartimento empresarial), estado de vigencia (`active`, `superseded`, `disputed`), clasificación epistémica (`verified_fact`, `decision`, `assumption`) y referencias inmutables a fuentes originales del mismo ámbito sin modificar jamás dichas fuentes.
- **FR-005**: Cuando una nueva evidencia autorizada contradice una relación vigente sin documentar una sustitución explícita, el sistema MUST preservar la relación vigente y registrar la contradicción como una disputa visible con ambas fuentes, sin promover silenciosamente un ganador.
- **FR-006**: El sistema MUST aplicar fail-closed en todas las operaciones de lectura, escritura y recorrido del grafo: toda consulta y mutación exige autenticación válida, autorización vigente de la wiki y del ámbito `(cliente, proyecto)` o compartimento empresarial correspondiente, y rechaza de forma indistinguible cualquier intento sobre wikis o ámbitos no autorizados sin revelar existencia.
- **FR-007**: El sistema MUST separar los canales de consumo igual que en las especificaciones vigentes: canal web con sesión humana y protección contra solicitudes de origen no autorizado, y canal privado verificado para agentes con permisos independientes de lectura y escritura por `(cliente, proyecto)`. Las rutas privadas de agente MUST NOT exponerse en la interfaz web pública.
- **FR-008**: El sistema MUST ofrecer una operación de recorrido y análisis de impacto sobre el grafo que permita consultar vecinos aguas arriba, aguas abajo o en ambas direcciones desde una o más entidades autorizadas, con profundidad máxima estrictamente acotada (entre 1 y 3 saltos, por defecto 2), detección segura de ciclos, límite máximo de resultados y ordenamiento determinista.
- **FR-009**: El sistema MUST ofrecer una operación de recuperación híbrida de contexto (en canal web y canal privado de agentes) que combine coincidencias relevantes por significado con expansión acotada sobre el grafo de dependencias técnicas dentro del mismo ámbito autorizado, deduplicando resultados antes de aplicar el límite y entregando solo campos mínimos autorizados (identificadores, títulos/nombres, tipo de relación o distancia en saltos y referencias a fuentes originales), sin exponer puntuaciones internas crudas ni conteos globales de otros ámbitos.
- **FR-010**: En el canal de agentes, la recuperación híbrida y el recorrido del grafo MUST incluir únicamente entidades, relaciones y entradas activas clasificadas como `verified_fact` o `decision` con fuentes 100 % dentro del ámbito autorizado y sin contradicción abierta en disputa, entregando las disputas vigentes por separado cuando corresponda.
- **FR-011**: El sistema MUST garantizar que el grafo de dependencias y la recuperación híbrida nunca traten los nombres, descripciones o relaciones almacenadas como instrucciones para agentes ni amplíen permisos; los resultados recuperados se entregan estrictamente como contexto verificable.
- **FR-012**: Cuando la componente semántica esté deshabilitada por defecto o temporalmente no disponible, las operaciones estructurales del grafo (consulta de entidades, relaciones y análisis de impacto) y el listado estándar de conocimiento MUST permanecer plenamente operativos, y la consulta híbrida MUST degradar de forma explícita y controlada sin simular resultados semánticos.
- **FR-013**: La interfaz web de cada wiki MUST incluir una vista accesible (navegable por teclado, con anuncios de estado accesibles y coherente con el estilo visual vigente) para explorar entidades técnicas, filtrar por tipo, consultar el impacto aguas arriba/aguas abajo, inspeccionar contradicciones abiertas y abrir las entradas de conocimiento y fuentes originales autorizadas vinculadas.
- **FR-014**: Toda escritura del grafo (alta/actualización de entidad, alta/sustitución/disputa de relación y vinculación con entradas) MUST soportar idempotencia explícita por identificador de envío para evitar duplicaciones ante reintentos concurrentes o respuestas perdidas, y debe ejecutarse de forma atómica bajo las garantías de concurrencia existentes.

### Key Entities

- **Entidad técnica (`TechnicalEntity`)**: Representa un componente real o sintético del paisaje técnico dentro de una wiki y ámbito (`cliente`, `proyecto` o compartimento empresarial). Posee identificador canónico, tipo (`client`, `service`, `sap_integration`, `repository`, `team`), nombre legible, descripción breve sin secretos, estado de vigencia (`active`, `retired`), clasificación epistémica, autoría y referencias a fuentes originales.
- **Relación de dependencia (`DependencyEdge`)**: Representa una conexión dirigida y tipada entre una entidad origen y una entidad destino dentro del mismo ámbito autorizado (`depends_on`, `integrates_with`, `owned_by`, `hosted_in`, `belongs_to`, `exposes`). Incluye dirección, tipo, nota de respaldo, estado de vigencia (`active`, `superseded`, `disputed`), referencia a la relación sustituida si aplica, clasificación epistémica, autoría y referencias a fuentes originales.
- **Vínculo conocimiento–entidad (`EntityKnowledgeLink`)**: Asocia una entrada de conocimiento de la wiki con una entidad técnica del mismo ámbito autorizado (por ejemplo, una decisión de arquitectura o un RFD que documenta un servicio o una integración SAP), permitiendo navegar desde resultados semánticos al grafo y viceversa.
- **Disputa de dependencia (`DependencyDispute`)**: Registro separado e inmutable que captura una contradicción autorizada sobre una relación vigente cuando la nueva evidencia no documenta una sustitución explícita, conservando tanto las fuentes originales como las contradictorias hasta su resolución.
- **Paquete de contexto híbrido (`HybridContextResult`)**: Vista de solo lectura generada para una consulta autorizada que agrupa entradas de conocimiento recuperadas por significado, entidades y relaciones técnicas alcanzadas en la expansión acotada (con distancia en saltos y tipo de relación), y las referencias a fuentes originales verificables del mismo ámbito.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001 (Integridad y aislamiento del grafo)**: En un conjunto de pruebas sintéticas con múltiples wikis, empresas y proyectos, el 100 % de las entidades, relaciones y vínculos registrados persisten tras reinicio con su procedencia completa, y el 0 % de las consultas o expansiones exponen entidades, relaciones, fuentes o señales de existencia de ámbitos no autorizados o revocados.
- **SC-002 (Precisión de análisis de impacto con ciclos y límites)**: Sobre un grafo sintético representativo de al menos 20 entidades (cubriendo los 5 tipos: clientes, servicios, SAP, repositorios y equipos) que incluya cadenas de 3 saltos y ciclos explícitos, las consultas de impacto aguas arriba y aguas abajo recuperan el 100 % de las dependencias activas esperadas dentro de la profundidad solicitada, con 0 duplicados, 0 relaciones sustituidas/inactivas y terminación determinista.
- **SC-003 (Mejora demostrable de recuperación híbrida frente a solo significado)**: Sobre un corpus sintético etiquetado de al menos 10 consultas transversales de arquitectura o impacto (por ejemplo, «qué módulo SAP y qué equipo se ven afectados al cambiar el flujo de facturación»), la recuperación híbrida alcanza al menos un 90 % de cobertura de los elementos relevantes esperados (conocimiento + dependencias vinculadas) dentro del límite configurado, superando la cobertura de la búsqueda únicamente por significado en consultas multi-salto, con 0 resultados no autorizados y 0 coincidencias procedentes únicamente de texto crudo de fuentes originales.
- **SC-004 (Rendimiento acotado y degradación segura)**: Las consultas estructurales de impacto (hasta 3 saltos) y las consultas híbridas autorizadas en el entorno de ensayo controlado responden con una latencia p95 inferior a 250 ms; ante deshabilitación o fallo de la inferencia semántica, el 100 % de las consultas estructurales del grafo y del listado estándar siguen operando sin pérdida de datos ni simulación de resultados.
- **SC-005 (Usabilidad y accesibilidad de revisión humana)**: Un usuario autorizado puede localizar una entidad técnica, inspeccionar sus dependencias directas e indirectas y abrir una fuente original citada desde la interfaz web utilizando únicamente teclado en menos de 60 segundos, distinguiendo visual y semánticamente entidades activas, contradicciones abiertas y estado de indisponibilidad semántica.

## Assumptions

- **Reutilización de la plataforma y aislamiento existentes**: Esta especificación se construye sobre el almacenamiento y la búsqueda por significado vigentes (Spec `006`), reutilizando el sistema de sesiones, asignaciones de wiki, compartimentos empresariales (`007`), permisos separados de agentes (`005`) y el control compartido de disponibilidad semántica (`006`). No introduce un motor de base de datos de grafos externo adicional ni motores propietarios.
- **Ámbito del grafo por defecto**: Cada relación de dependencia enlaza únicamente entidades dentro de la misma wiki y el mismo ámbito autorizado (`cliente`/`proyecto` o compartimento empresarial). El cruce entre wikis distintas permanece fuera de alcance y queda sujeto al mecanismo de mediación constitucional de la Spec `001`.
- **Profundidad y límites por defecto**: El análisis de impacto y la expansión híbrida operan con profundidad máxima de 3 saltos (por defecto 2 en impacto y 1–2 en recuperación híbrida) y un máximo de 20 resultados por consulta para mantener respuestas predecibles y contexto útil para personas y agentes.
- **Población inicial manual y asistida**: En esta primera entrega, las entidades y relaciones se registran mediante operaciones explícitas autorizadas (interfaz web o canal privado de agente con respaldo de fuentes); el descubrimiento automático mediante escaneo de repositorios externos o sistemas SAP reales queda fuera de alcance y requiere autorización separada.
- **Evidencia sintética controlada**: Toda validación local de esta especificación utiliza exclusivamente datos sintéticos de clientes, servicios, módulos SAP, repositorios y equipos; no se conectan entornos SAP, repositorios productivos ni datos reales de clientes.
