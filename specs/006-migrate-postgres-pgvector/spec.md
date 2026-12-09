# Especificación: Migración de SQLite a PostgreSQL con pgvector

**Rama de la feature**: `codex/006-migrate-postgres-pgvector`

**Creada**: 2026-11-30

**Estado**: Borrador

**Entrada**: «se quiere mirgrar todo de sqlite a possgress + pgvector»

## Aclaraciones

### Sesión 2026-11-30

- Q: ¿Quién debe poder usar la búsqueda semántica en la primera entrega? → A: Usuarios en la interfaz web y agentes autorizados.
- Q: ¿Podemos reabrir SIPI-brain después de migrar los datos si la búsqueda semántica todavía no está lista? → A: Sí. Reabrir tras validar los datos y los flujos existentes; habilitar la búsqueda semántica en ambos canales solo después de validarla.
- Q: ¿Qué contenido debe poder encontrar la búsqueda semántica en la primera entrega? → A: Solo entradas vigentes de la wiki, con enlaces a sus fuentes originales.

## Escenarios de usuario y pruebas

### Historia 1 — Conservar los datos al cambiar de almacenamiento (P1)

Como operador, quiero trasladar todos los datos persistentes de SIPI-brain y comprobarlos antes de reabrir el servicio.

**Por qué es prioritaria**: Sin datos completos, no hay continuidad operativa.

**Prueba independiente**: Migrar una copia autorizada y representativa de una instalación existente a un destino aislado. Comparar el inventario y los contenidos antes de habilitar el destino.

1. **Dado** un origen con datos, **cuando** el operador ejecuta y valida el traslado, **entonces** conserva registros, identificadores, referencias, permisos, estados e historial, y recibe un informe de conciliación.
2. **Dada** una interrupción o una diferencia entre origen y destino, **cuando** falla la validación, **entonces** el destino no entra en servicio; el origen queda recuperable y repetir el traslado no duplica registros.
3. **Dado** que el destino ya aceptó escrituras, **cuando** se necesita revertir, **entonces** no se reabre el origen como si estuviera actualizado; se recuperan o concilian esas escrituras antes de restablecer el servicio.

### Historia 2 — Mantener los flujos existentes y habilitar instalaciones nuevas (P1)

Como usuario o agente autorizado, quiero seguir trabajando con las mismas wikis y permisos. Como operador, quiero instalar y mantener el sistema sin depender de un archivo SQLite.

**Por qué es prioritaria**: Migrar las filas no basta si se pierden los controles de acceso o dejan de funcionar los flujos existentes.

**Prueba independiente**: Probar las mismas operaciones en una copia migrada y preparar en paralelo una instalación vacía sin archivos SQLite.

1. **Dada** una instalación migrada, **cuando** usuarios y agentes se autentican y usan sus wikis, **entonces** conservan sus permisos y pueden leer, guardar y recuperar información con las mismas referencias; un agente no asignado sigue sin acceso.
2. **Dada** una instalación vacía, **cuando** el operador la inicializa, **entonces** puede configurar usuarios, agentes y wikis y verificar los flujos principales sin SQLite.
3. **Dado** un destino no disponible o sin la capacidad vectorial requerida, **cuando** se verifica que la instalación está lista, **entonces** el estado no indica que el servicio está listo y no se usa SQLite como alternativa silenciosa.
4. **Dados** un destino con la capacidad vectorial requerida y los datos y flujos existentes ya validados, **cuando** la preparación semántica sigue pendiente, **entonces** el operador puede reabrir el servicio con la búsqueda actual y sin exponer resultados semánticos parciales en ningún canal.

### Historia 3 — Recuperar conocimiento por significado dentro del ámbito autorizado (P2)

Como usuario en la interfaz web o agente autorizado mediante sus herramientas, quiero encontrar conocimiento relevante aunque la consulta use palabras distintas, sin recibir contenido ni referencias de wikis ajenas.

**Por qué es prioritaria**: La búsqueda por significado añade valor sin sustituir la búsqueda existente ni cambiar quién puede acceder a los datos.

**Prueba independiente**: Consultar, tanto desde la interfaz web como desde las herramientas de agentes autorizados, una wiki de prueba con registros migrados y nuevos, variaciones de frases y otra wiki con coincidencias más cercanas pero no autorizadas.

1. **Dados** un registro accesible y otro no autorizado con significado similar, **cuando** se realiza una consulta semántica, **entonces** el resultado accesible conserva sus referencias y no se revela el ajeno, ni siquiera a través de recuentos o sugerencias.
2. **Dado** un registro nuevo, editado o retirado, **cuando** se actualiza su disponibilidad para búsqueda, **entonces** el contenido vigente se puede recuperar y una versión retirada o cuyo permiso se revocó no vuelve a aparecer.
3. **Dado** un fallo en la preparación de un registro para búsqueda semántica, **cuando** se consulta su estado, **entonces** el fallo se puede detectar y reintentar; la búsqueda existente y la lectura directa siguen disponibles.
4. **Dado** un pasaje de una fuente que coincide con una consulta, **cuando** se realiza la búsqueda semántica, **entonces** el pasaje no aparece como resultado independiente; si una entrada vigente y autorizada de la wiki es pertinente, esa entrada devuelve las referencias originales que se pueden mostrar.

### Casos límite

- Una base vacía debe migrarse y validarse sin introducir datos de negocio.
- Un origen ilegible, de versión no admitida o con referencias inválidas debe producir un diagnóstico sin cambiar el sistema activo.
- Un destino con datos no atribuibles a una ejecución previa de la misma migración debe rechazarse sin sobrescribirlos.
- Si existen sesiones activas al corte, ningún cambio puede reactivar sesiones vencidas ni ampliar permisos. Si se requiere iniciar sesión de nuevo, se comunica antes del corte.
- Si no hay coincidencias autorizadas, la búsqueda devuelve un resultado vacío sin indicar la existencia de contenido ajeno.

## Requisitos

### Requisitos funcionales

- **FR-001**: PostgreSQL con pgvector DEBE ser el único almacenamiento de base de datos en ejecución normal, tanto en instalaciones nuevas como migradas. SQLite solo puede usarse como origen histórico o copia de recuperación conservada para la transición.
- **FR-002**: El traslado DEBE abarcar todos los datos persistentes de aplicación: identidad, credenciales almacenadas en su forma protegida, agentes, wikis y asignaciones; conocimiento, proyectos, fuentes originales, revisiones y enlaces; mantenimiento, conflictos, eventos y auditoría; conexiones, registros de SIPI Insight e intercambios. DEBE conservar identificadores y relaciones, y documentar el tratamiento de sesiones y metadatos internos.
- **FR-003**: Antes de habilitar el nuevo destino, el operador DEBE disponer de un respaldo recuperable y un informe de conciliación que compare cantidades, identificadores, contenidos y relaciones por tipo de registro. Cualquier discrepancia no explicada DEBE bloquear el corte.
- **FR-004**: El corte DEBE evitar escrituras divergentes, mantener intacto el origen y permitir reintentar el traslado sin duplicar registros ni sobrescribir datos ajenos. El operador autorizado DEBE bloquear los escritores del origen y verificar la conciliación antes de habilitar escrituras en el destino mediante un paso explícito. Si no puede demostrar cuál es el destino autorizado, ambos DEBEN permanecer cerrados a escrituras. La recuperación DEBE distinguir los fallos antes y después de habilitar escrituras en el destino y conservar los cambios confirmados en el alcance de SC-004.
- **FR-005**: Los flujos existentes DEBEN conservar sus resultados y reglas de acceso: autenticación, administración y asignaciones, lectura y escritura de wikis, búsqueda existente, trazabilidad, guardado y recuperación para agentes e intercambio mediado donde ya esté disponible. El cambio de almacenamiento no concede accesos nuevos.
- **FR-006**: La preparación de instalaciones, verificaciones locales y automatizadas, comprobación de disponibilidad y documentación de operación DEBEN usar el almacenamiento nuevo para la ejecución normal. Si falta un prerrequisito del destino, DEBE informarse sin revelar secretos.
- **FR-007**: La búsqueda por significado DEBE estar disponible en la interfaz web y en las herramientas de agentes autorizados, y buscar exclusivamente en entradas vigentes de la wiki, sean migradas o nuevas. DEBE devolver sus referencias originales autorizadas y respetar los permisos vigentes en cada consulta. Las fuentes originales se conservan, pero sus pasajes no se incluyen en la búsqueda semántica ni se devuelven como resultados independientes. DEBE excluir contenido retirado, versiones obsoletas y cualquier resultado cuyo acceso haya sido revocado.
- **FR-008**: Los fallos de preparación semántica DEBEN ser detectables y reintentables sin alterar fuentes, revisiones ni la recuperación existente. El operador autorizado DEBE poder identificar entradas elegibles pendientes o fallidas por wiki y perfil y solicitar el reintento de su revisión vigente sin duplicar el trabajo. Una vez validados los datos y flujos existentes, la preparación semántica pendiente no DEBE bloquear la reapertura. La búsqueda semántica DEBE permanecer deshabilitada en ambos canales del servicio hasta comprobar cobertura en el destino y acreditar SC-003 en ambos canales de un candidato aislado con la misma versión y perfil de modelo.

### Entidades clave

- **Identidad y acceso**: usuarios, agentes, roles, asignaciones, permisos y sesiones; determinan quién puede actuar sobre cada wiki.
- **Wiki y conocimiento**: wikis, registros, fuentes originales, revisiones, referencias y enlaces; mantienen el contenido y su procedencia.
- **Operación e intercambio**: mantenimiento, conflictos, eventos, conexiones e intercambios; preservan estados, decisiones y trazabilidad.
- **Representación semántica**: derivada exclusivamente de una entrada vigente de la wiki y vinculada a su ámbito de acceso; conserva la trazabilidad a las fuentes sin incorporarlas como contenido buscable.
- **Conciliación de migración**: inventario, diferencias, estado del corte y resultado de recuperación, sin exponer datos sensibles.

## Criterios de éxito

### Resultados medibles

- **SC-001**: En el ensayo con una copia representativa, se conserva el 100 % de los registros de negocio elegibles y sus relaciones, con cero diferencias no explicadas, referencias rotas o duplicados después de reintentar.
- **SC-002**: El 100 % de los escenarios representativos de autenticación, administración, asignación, lectura, escritura, búsqueda existente y acceso de agentes conserva el resultado esperado en la copia migrada; en la instalación nueva se completan los flujos principales desde cero. Un ensayo de reapertura con preparación semántica pendiente comprueba que la búsqueda actual funciona y que no se muestran resultados semánticos en ninguno de los dos canales.
- **SC-003**: En cada canal (interfaz web y herramientas de agentes), al menos el 90 % de las consultas reformuladas de la batería acordada encuentra un resultado relevante entre los cinco primeros cuando existe. En ambos canales, el 100 % de los casos de aislamiento, revocación y retiro devuelve cero contenido o metadatos no autorizados, y las consultas cuya única coincidencia es un pasaje de una fuente original no devuelven ese pasaje.
- **SC-004**: En un ensayo de fallo antes de habilitar escrituras y otro después de aceptar escrituras, con el almacenamiento de PostgreSQL intacto en el segundo ensayo, el operador recupera el servicio siguiendo la guía. Un registro de ensayo independiente permite verificar el efecto de todas las escrituras confirmadas antes de reabrir. El resultado exigido es cero pérdidas, cero destinos no validados habilitados y cero intervalos con ambos destinos habilitados para escribir. La pérdida total del almacenamiento primario queda fuera de esta feature.

## Supuestos

- Se permite una ventana de mantenimiento acordada para el corte. La duración y el volumen representativo se fijarán en la planificación a partir de un ensayo; no se presupone una migración sin interrupciones.
- El operador contará con una copia autorizada del origen y un destino aislado para el ensayo. No se moverán datos reales ni se enviará contenido a terceros sin autorización explícita.
- Se preservan las cuentas y permisos; puede requerirse iniciar sesión de nuevo si se comunica antes del corte. El traslado no cambia los flujos existentes de la interfaz, el modelo de permisos ni los contratos vigentes. La búsqueda semántica se añade en ambos canales sin sustituir sus consultas actuales.
- La búsqueda semántica complementa la búsqueda actual. El modelo de representaciones, el mecanismo de traslado y el despliegue se decidirán en la planificación.
