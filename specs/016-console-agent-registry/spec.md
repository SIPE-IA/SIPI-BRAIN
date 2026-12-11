# Feature Specification: Alta de agentes desde la consola en la instalación Docker

**Feature Branch**: `016-console-agent-registry`

**Created**: 2026-12-11

**Status**: Draft

**Input**: User description: "En la instalación en Docker, las personas y sus agentes no deben venir escritos en archivos de prueba. Un administrador debe registrar y revocar cada agente desde la consola web de SIPI Nexus (incluida en el docker compose, accesible solo desde el PC servidor) y recibir ahí la credencial una sola vez. La instalación debe arrancar sin ningún usuario ni agente precargado."

Amplía la spec 015 (servidor en Docker) usando la consola de agentes ya especificada en SIPI Nexus (spec 006 de ese repositorio).

## Clarifications

### Session 2026-12-11

- Q: ¿Cómo se identifica la persona que entra a la consola donde se registran los agentes? → A: Con su correo y una contraseña que se eligen al instalar.
- Q: ¿Cómo se da permiso a un agente recién registrado para leer un proyecto? → A: Editando el archivo de permisos en el PC servidor, siguiendo instrucciones paso a paso; sin pantalla en esta feature.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Instalación vacía (Priority: P1)

Quien instala SIPI levanta el servidor y obtiene un sistema sin personas ni agentes de ejemplo. Solo crea la
primera cuenta de administrador, eligiendo su nombre y contraseña.

**Why this priority**: es la corrección pedida; hoy la instalación depende de dos personas concretas escritas en archivos.

**Independent Test**: instalar desde cero, listar usuarios y agentes, y comprobar que solo existe el administrador recién creado.

**Acceptance Scenarios**:

1. **Given** una instalación nueva, **When** termina de arrancar, **Then** no hay ningún usuario ni agente registrado.
2. **Given** una instalación nueva, **When** quien instala crea la primera cuenta de administrador, **Then** esa es la única cuenta.
3. **Given** los archivos de la instalación, **When** se revisan, **Then** ninguno contiene nombres, correos o identificadores de personas o agentes concretos que se carguen al arrancar.

---

### User Story 2 - Registrar un agente desde la consola (Priority: P1)

En el PC servidor, la persona autorizada abre la consola de SIPI Nexus en el navegador, registra el CLI de
una persona y copia la credencial, que se muestra una sola vez.

**Why this priority**: sin ella, una instalación vacía no puede recibir a nadie.

**Independent Test**: registrar un CLI desde la consola y comprobar que, desde otro equipo, Nexus reconoce su credencial sin reiniciar nada.

**Acceptance Scenarios**:

1. **Given** la consola abierta en el PC servidor con la sesión iniciada con correo y contraseña, **When** se registra un CLI, **Then** se muestra la credencial una sola vez junto con los pasos de conexión usando la dirección de red del servidor.
2. **Given** un agente recién registrado, **When** se conecta desde otro equipo, **Then** Nexus lo reconoce en su primera solicitud.
3. **Given** un identificador ya registrado, **When** se intenta registrar de nuevo, **Then** se rechaza sin mostrar credencial.
4. **Given** otro equipo de la red, **When** intenta abrir la consola, **Then** no puede.
5. **Given** un correo o una contraseña incorrectos, **When** se intenta entrar a la consola, **Then** se rechaza sin indicar cuál de los dos falló.

---

### User Story 3 - Revocar un agente desde la consola (Priority: P2)

La persona autorizada ve los agentes registrados y revoca uno; ese agente deja de entrar.

**Why this priority**: es la forma de cortar un acceso cuando alguien deja de necesitarlo o pierde su credencial.

**Independent Test**: revocar un agente en la consola y comprobar que su siguiente solicitud se rechaza.

**Acceptance Scenarios**:

1. **Given** un agente activo, **When** se revoca, **Then** su siguiente solicitud se rechaza.
2. **Given** la lista de agentes, **When** se consulta, **Then** no muestra credenciales.

### Edge Cases

- Se cierra la pantalla antes de copiar la credencial: se revoca ese agente y se registra otro.
- Un agente registrado que todavía no tiene permisos pide contexto: no recibe nada.
- El servidor se reinicia: los agentes registrados y las revocaciones se conservan.
- Una instalación hecha con la spec 015 ya tiene usuarios y agentes de prueba: actualizarla no los borra.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: La instalación MUST arrancar sin usuarios, agentes ni permisos precargados.
- **FR-002**: La primera cuenta de administrador MUST crearla quien instala, con nombre y contraseña elegidos por esa persona.
- **FR-003**: La instalación MUST incluir la consola de agentes de SIPI Nexus y arrancarla junto con el resto, sin pasos aparte.
- **FR-004**: La consola MUST ser accesible solo desde el PC servidor.
- **FR-005**: Registrar y revocar agentes MUST exigir una sesión iniciada con el correo y la contraseña que quien instala eligió. El acceso de prueba sin contraseña MUST NOT estar disponible en esta instalación.
- **FR-006**: La consola MUST generar la credencial, mostrarla una sola vez y no guardarla en forma legible.
- **FR-007**: Las instrucciones de conexión que muestra la consola MUST usar la dirección con la que se llega al servidor desde la red.
- **FR-008**: Un alta o una revocación MUST tener efecto en la siguiente solicitud, sin reiniciar.
- **FR-009**: Los agentes registrados y las revocaciones MUST conservarse al reiniciar o actualizar el servidor.
- **FR-010**: Registrar un agente MUST NOT concederle acceso a ningún contenido. Quitar un permiso MUST conservar su historial. Los permisos siguen saliendo de la lista que mantiene el responsable de la empresa, un archivo en el PC servidor que arranca vacío. La instalación MUST documentar paso a paso cómo añadir y quitar una entrada, y el cambio MUST aplicarse sin reiniciar.
- **FR-011**: Los datos de ejemplo (empresa y proyectos inventados) MUST ser opcionales: cargarse solo con una orden explícita y MUST NOT nombrar a personas reales.
- **FR-012**: Actualizar una instalación existente MUST NOT borrar sus datos.
- **FR-013**: La contraseña de la consola MUST NOT guardarse en forma legible ni venir escrita en los archivos de la instalación, y los intentos fallidos repetidos MUST limitarse.

### Key Entities

- **Agente registrado**: identificador, nombre, tipo, estado (activo o revocado), quién lo registró y cuándo.
- **Cuenta de administrador**: la persona que entra a SIPI Brain y gestiona usuarios.
- **Acceso a la consola**: correo y contraseña de la persona autorizada a registrar y revocar agentes.
- **Permiso**: qué agente puede leer o aportar en qué proyecto, hasta cuándo y quién lo decidió.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Tras instalar desde cero hay 0 agentes y 0 usuarios aparte del administrador que se acaba de crear.
- **SC-002**: Registrar un agente y tener su credencial toma menos de 2 minutos y no requiere escribir comandos ni editar archivos.
- **SC-003**: Un agente revocado es rechazado en el 100 % de sus solicitudes posteriores.
- **SC-004**: El 100 % de los intentos de abrir la consola desde otro equipo fallan.

## Assumptions

- Dar permisos solo es posible sobre empresas y proyectos que ya existen en SIPI Brain; hoy los crea el contenido de ejemplo, y crear empresas reales queda fuera.
- Una pantalla para gestionar permisos queda fuera de esta feature; la spec 006 de SIPI Nexus además prohíbe hacerlo desde la consola.
- El inicio de sesión con la cuenta corporativa queda fuera; la consola puede conectarse a ella más adelante.
- Las cuentas de usuario de SIPI Brain se siguen creando como hasta ahora; esta feature solo quita las precargadas.
- Se mantiene el alcance de la spec 015: un solo PC, acceso por la red o VPN de la empresa, sin SIPI Insight.
