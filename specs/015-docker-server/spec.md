# Feature Specification: SIPI en Docker como servidor, probado con dos Codex en dos computadoras

**Feature Branch**: `015-docker-server`

**Created**: 2026-12-11

**Updated**: 2026-12-11

**Status**: Draft

**Input**: User description (original): "no el dokploy no lo ocupes aun entonces dejemos que el instalador y todo se vaya a docker para simular un servidor real porque el problema es que dockploy no tiene la vpn de la empresa pero este computador si entonces la conexion con otros CLI entonces esta spec sera llevar todo a docker porque si se instala en docker se puede instalar en todos lados o primero se instala docker y ahi se lo instala"

**Input (actualización)**: "probar con dos CLIs de Codex reales, el mío y el de Vanessa, desde dos computadoras distintas. Todo se levanta con un solo docker compose en mi PC: proxy HTTPS, SIPI Nexus, SIPI Brain y PostgreSQL. Sin túneles ni exposición a internet. Solo se accede por la red o VPN de la empresa, usando la IP de mi PC. Los CLIs se conectan únicamente a Nexus. La base de datos no es visible desde fuera. SIPI Insight queda fuera."

## Clarifications

### Session 2026-12-11

- Q: Cuando Kevin o Vanessa piden contexto, ¿de dónde sale y qué se ve distinto entre ellos? → A: Sale de SIPI Brain, con datos sintéticos cargados antes. El permiso es por proyecto: quienes tienen acceso a un mismo proyecto ven el mismo contexto; no hay contenido exclusivo por persona dentro de un proyecto.
- Q: ¿Vanessa debe poder abrir la pantalla web de SIPI Brain desde su computadora? → A: No. Solo Kevin, desde su PC. Desde la red solo se llega a Nexus.
- Q: Cuando Vanessa guarda un aporte, ¿Kevin debe recibirlo después al pedir contexto del mismo proyecto? → A: Sí, apenas se guarda, para quien tenga acceso a ese proyecto, sin aprobación previa.

## User Scenarios & Testing *(mandatory)*

Actores: **Kevin** (instala y administra el servidor en su PC, y además usa su propio Codex) y **Vanessa** (usa su Codex desde otra computadora).

### User Story 1 - Levantar todo con un solo comando (Priority: P1)

Kevin levanta el proxy HTTPS, SIPI Nexus, SIPI Brain y PostgreSQL con un solo `docker compose`, sin instalar nada más.

**Why this priority**: Es la base: sin esto no hay servidor que probar.

**Independent Test**: En un equipo que solo tenga Docker, ejecutar el comando, abrir la pantalla e iniciar sesión.

**Acceptance Scenarios**:

1. **Given** un equipo con Docker y sin PostgreSQL ni herramientas de desarrollo, **When** se ejecuta el comando de arranque, **Then** las cuatro partes quedan disponibles, el primer administrador se crea con un comando y puede iniciar sesión en la pantalla web.
2. **Given** el sistema con aportes, personas, agentes y autorizaciones, **When** se reinicia Docker o se vuelve a levantar, **Then** todo sigue ahí.
3. **Given** el equipo recién reiniciado, **When** Docker arranca, **Then** SIPI vuelve a quedar disponible sin intervención.

---

### User Story 2 - Dos personas usan su Codex contra el mismo servidor (Priority: P1)

Kevin y Vanessa, cada uno en su computadora, configuran su Codex con la URL de Nexus, su propia credencial y su correo. Cada uno guarda un aporte y pide contexto.

**Why this priority**: Es el objetivo de la prueba.

**Independent Test**: Seguir la [guía de conexión](./guia-vanessa.md) en las dos computadoras, guardar un aporte sintético desde cada una y pedir contexto desde cada una.

**Acceptance Scenarios**:

1. **Given** dos computadoras distintas en la red o VPN de la empresa, **When** cada persona configura su Codex con la URL de Nexus, su credencial y su correo, **Then** ambos Codex quedan conectados al mismo tiempo.
2. **Given** ambas personas con permiso de escritura vigente, **When** cada una guarda un aporte distinto, **Then** en Brain cada aporte aparece en el bloque de su autora o autor y en ningún otro.
3. **Given** ambas personas con acceso al mismo proyecto y contexto sintético cargado en Brain, **When** cada una pide contexto de ese proyecto con el mismo propósito, **Then** las dos reciben el mismo contexto.
4. **Given** un segundo proyecto al que solo una persona tiene acceso, **When** la otra pide su contexto, **Then** no recibe contenido y el rechazo queda registrado.
5. **Given** ambas personas con acceso al mismo proyecto, **When** una guarda un aporte y después la otra pide contexto de ese proyecto, **Then** lo recibe, sin que nadie tenga que aprobarlo.

---

### User Story 3 - Lo que no está permitido se rechaza (Priority: P1)

Una conexión sin credencial válida, sin cifrado o dirigida a algo que no sea la entrada prevista no obtiene nada.

**Why this priority**: El servidor queda visible en la red de la empresa; sin esto no se puede encender.

**Independent Test**: Desde la computadora de Vanessa, intentar conectar sin credencial, con una errónea, por conexión sin cifrar y directamente a Brain y a la base de datos.

**Acceptance Scenarios**:

1. **Given** una conexión cifrada sin credencial o con una errónea o revocada, **When** intenta usar Nexus, **Then** es rechazada.
2. **Given** una credencial válida, **When** se usa por una conexión sin cifrar, **Then** es rechazada.
3. **Given** otra computadora de la red, **When** intenta llegar a la pantalla web de Brain, a Brain o a la base de datos, **Then** no puede.
4. **Given** un equipo fuera de la red y la VPN de la empresa, **When** intenta conectarse, **Then** no puede.

---

### User Story 4 - Traer los datos actuales (Priority: P3)

Quien hoy usa la instalación local pasa sus datos al servidor en Docker. No es parte de la prueba con dos Codex.

**Why this priority**: Evita volver a cargar todo, pero la prueba no lo necesita.

**Independent Test**: Pasar los datos y comparar cantidades de usuarios, wikis y registros.

**Acceptance Scenarios**:

1. **Given** la instalación actual con datos sintéticos, **When** se pasan al servidor nuevo, **Then** las cantidades coinciden y las personas inician sesión con sus mismas contraseñas.

### Edge Cases

- La red o VPN no permite que el equipo de Vanessa llegue al de Kevin, o el firewall de Windows bloquea la entrada: la guía indica cómo distinguirlo. Sin ese camino, la prueba entre dos computadoras queda bloqueada.
- La IP del PC cambia al reconectar la red o VPN: la guía indica cómo actualizar la URL y el certificado.
- El equipo de Vanessa no confía en el certificado: la conexión falla y la guía indica cómo instalarlo; nunca se desactiva la verificación.
- Un correo que ningún administrador asoció a una persona intenta guardar: el aporte es rechazado.
- El puerto ya está ocupado: el arranque falla con un mensaje claro.
- Nexus o Brain tardan en estar listos: cada parte espera a la que necesita.
- El PC de Kevin apagado o suspendido deja el servicio caído: límite aceptado de usar un computador personal.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema MUST levantarse completo (proxy HTTPS, SIPI Nexus, SIPI Brain con su pantalla y su búsqueda por significado, y PostgreSQL) con un solo `docker compose` en un equipo que solo tenga Docker.
- **FR-002**: Los datos de Brain y de Nexus (aportes, personas, agentes, credenciales y autorizaciones) MUST persistir entre reinicios de Docker, reinicios del equipo y actualizaciones.
- **FR-003**: Desde la red, lo único accesible MUST ser Nexus, a través del proxy HTTPS. La pantalla web de Brain MUST abrirse solo desde el PC servidor; la base de datos, Brain y Nexus MUST NOT ser accesibles directamente.
- **FR-004**: El acceso MUST ser solo por la red o VPN de la empresa usando la IP del PC, sin túneles ni exposición a internet.
- **FR-005**: El proxy MUST poder llegar a Nexus dentro de Docker; la dirección en que Nexus escucha MUST ser configurable (por defecto `127.0.0.1`), sin dejar de rechazar conexiones sin cifrar que vengan de fuera.
- **FR-006**: Brain MUST aceptar conexiones de Nexus y del proxy dentro de Docker, sin quedar expuesto directamente.
- **FR-007**: Los CLIs MUST conectarse únicamente a Nexus; MUST NOT conectarse a Brain.
- **FR-008**: Cada persona MUST tener su propia credencial, identificarse con su propio correo y poder ser revocada sin afectar a la otra.
- **FR-009**: Cada aporte MUST quedar en Brain en el bloque de la persona que lo envió.
- **FR-010**: El contexto MUST salir de SIPI Brain y entregarse solo a quien tiene acceso vigente al proyecto; quienes tienen acceso al mismo proyecto MUST recibir el mismo contexto para el mismo propósito. Un aporte guardado MUST formar parte de ese contexto desde la siguiente solicitud, sin aprobación previa, y MUST NOT entregarse a quien no tiene acceso a su proyecto.
- **FR-011**: Toda conexión sin credencial válida o sin HTTPS MUST ser rechazada.
- **FR-012**: Las contraseñas, claves y credenciales MUST generarse o pedirse al instalar y MUST NOT quedar dentro de las imágenes ni del repositorio.
- **FR-013**: Los servicios MUST reiniciarse solos tras un fallo o al reiniciar el equipo.
- **FR-014**: Las funciones que envían texto a Anthropic MUST quedar apagadas por defecto y MUST NOT activarse durante la prueba.
- **FR-015**: La prueba MUST usar solo datos sintéticos.
- **FR-016**: MUST existir una guía corta, paso a paso, para que Vanessa instale el certificado, configure el MCP en su Codex y verifique la conexión.
- **FR-017**: MUST existir una guía para instalar, actualizar, respaldar, abrir el puerto en el firewall y dar de alta a cada persona.
- **FR-018**: MUST poder pasarse los datos sintéticos de la instalación local actual.
- **FR-019**: La instalación de desarrollo actual MUST seguir funcionando.

### Key Entities

- **Persona**: quien usa un Codex; tiene un correo asociado por un administrador y un bloque propio en Brain.
- **Agente CLI**: el Codex de una persona registrado en Nexus; tiene una credencial propia y revocable.
- **Autorización**: permiso de lectura o escritura de un agente sobre una empresa, cliente y proyecto, con vencimiento.
- **Aporte**: texto sintético que una persona guarda a través de Nexus en Brain.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: En un equipo con solo Docker, el sistema está disponible en menos de 15 minutos la primera vez y en menos de 1 minuto las siguientes.
- **SC-002**: Vanessa conecta su Codex siguiendo la guía en menos de 10 minutos.
- **SC-003**: De 2 aportes guardados (uno por persona), 2 aparecen en el bloque correcto.
- **SC-004**: En el proyecto compartido ambas personas reciben los mismos fragmentos; de un proyecto sin acceso se entregan 0.
- **SC-005**: El 100 % de los intentos sin credencial válida o sin HTTPS son rechazados.
- **SC-006**: Tras reiniciar Docker no se pierde ningún registro y ambos Codex vuelven a funcionar sin reconfigurarse.
- **SC-007**: Desde otra computadora solo responde Nexus por HTTPS; la pantalla web de Brain no responde.
- **SC-008**: El aporte de cada persona aparece en el contexto que pide la otra menos de 1 minuto después de guardarlo.

## Assumptions

- El servidor es el PC de Kevin; Dokploy queda fuera por ahora.
- SIPI Insight y su canal privado de agentes quedan fuera.
- **Sin comprobar**: que la red o VPN permita que el equipo de Vanessa llegue al PC de Kevin. Es lo primero a verificar.
- La conexión cifrada usa un certificado propio que cada computadora debe instalar, salvo que la empresa entregue uno.
- La pantalla web de Brain exige iniciar sesión, también desde el PC servidor.
- Kevin, como administrador, da de alta a ambas personas, asocia sus correos y registra sus autorizaciones antes de la prueba, y carga en Brain contexto sintético de un proyecto compartido y de otro con acceso para una sola persona.
- El correo es declarado por el CLI; lo que prueba la identidad es la credencial.
- Mientras los datos sean sintéticos, Codex puede conservar en su historial lo que recibe (excepción temporal de la constitución de Nexus).
- El instalador de Windows Server existente (spec 010) no se elimina.
