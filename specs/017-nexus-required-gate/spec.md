# Feature Specification: Brain bloqueado hasta conectar Nexus

**Feature Branch**: `017-nexus-required-gate`

**Created**: 2026-12-11

**Status**: Draft

**Input**: User description: "La pestaña de SIPE Nexus (https://localhost:8443/) debe aceptar una URL de Nexus configurable. Mientras Nexus no esté conectado (URL no configurada o no alcanzable), SIPI Brain NO debe funcionar: debe quedar bloqueado y mostrar claramente que se requiere conectar Nexus. Una vez Nexus esté conectado, Brain opera con normalidad."

Amplía la pestaña de detección de Nexus (spec 008) y la instalación Docker (specs 015 y 016).

## Clarifications

### Session 2026-12-11

- Q: Cuando Brain está desbloqueado y Nexus deja de responder, ¿qué debe hacer Brain con las personas que ya están dentro? → A: Bloqueo total de toda función de memoria tras tolerar caídas de hasta 10 s.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Brain bloqueado sin Nexus (Priority: P1)

Cuando Nexus no está conectado, quien abre SIPI Brain ve una pantalla que explica que debe conectar Nexus y no
puede usar memoria, búsquedas ni registros hasta hacerlo.

**Why this priority**: es la regla pedida; sin Nexus no hay control de acceso a la memoria compartida.

**Independent Test**: arrancar Brain sin URL de Nexus, abrir la aplicación y comprobar que solo se ofrece la conexión a Nexus.

**Acceptance Scenarios**:

1. **Given** una instalación sin URL de Nexus, **When** una persona abre Brain, **Then** ve un aviso «Se requiere conectar Nexus» y ninguna función de memoria.
2. **Given** una URL configurada pero Nexus no responde, **When** una persona abre Brain, **Then** ve el mismo bloqueo indicando que Nexus no está alcanzable.
3. **Given** Brain bloqueado, **When** se intenta usar cualquier función de memoria directamente (sin la pantalla), **Then** se rechaza con un motivo claro.
4. **Given** Brain bloqueado, **When** un agente intenta leer o escribir memoria, **Then** se rechaza sin entregar contenido.

---

### User Story 2 - Conectar Nexus con una URL (Priority: P1)

Un administrador abre la pestaña de SIPI Nexus, escribe la URL de Nexus (por ejemplo `https://localhost:8443/`),
la guarda y ve si la conexión funciona.

**Why this priority**: sin poder indicar la URL, el bloqueo no tendría salida.

**Independent Test**: con Brain bloqueado, guardar una URL válida de un Nexus activo y comprobar que Brain se desbloquea sin reiniciar.

**Acceptance Scenarios**:

1. **Given** Brain bloqueado y la sesión de un administrador, **When** guarda una URL de un Nexus activo, **Then** se muestra «Conectado» y Brain se desbloquea.
2. **Given** una URL con formato inválido, **When** se intenta guardar, **Then** se rechaza con un mensaje que explica el formato esperado.
3. **Given** una URL válida pero sin Nexus detrás, **When** se guarda, **Then** se conserva, se muestra «No alcanzable» y Brain sigue bloqueado.
4. **Given** una persona que no es administradora, **When** intenta cambiar la URL, **Then** no puede.
5. **Given** Brain bloqueado, **When** un administrador inicia sesión, **Then** puede llegar a la pestaña de Nexus para conectar.

---

### User Story 3 - Perder la conexión bloquea de nuevo (Priority: P2)

Si Nexus deja de responder mientras Brain está en uso, Brain se bloquea y se desbloquea solo cuando Nexus vuelve.

**Why this priority**: evita que Brain siga sirviendo memoria sin control de acceso tras una caída.

**Independent Test**: detener Nexus con Brain desbloqueado y comprobar el bloqueo; reiniciarlo y comprobar el desbloqueo.

**Acceptance Scenarios**:

1. **Given** Brain en uso, **When** Nexus deja de responder más de 10 segundos, **Then** Brain pasa a bloqueado por completo (sin modo de solo lectura) en menos de 1 minuto.
2. **Given** Brain bloqueado por caída, **When** Nexus vuelve, **Then** Brain se desbloquea sin intervención en menos de 1 minuto.
3. **Given** una caída breve (hasta 10 segundos), **When** Nexus vuelve, **Then** Brain no se bloquea y las personas no notan interrupción.

### Edge Cases

- ¿Qué pasa si el certificado de Nexus no es de confianza? Se muestra «No alcanzable» con el motivo; no se acepta en silencio.
- ¿Qué pasa si se cambia la URL por otra de un Nexus distinto? Brain se vuelve a comprobar contra la nueva y se bloquea hasta que responda.
- ¿Qué pasa con una instalación existente que ya tiene la detección de Nexus configurada por ruta de carpeta? La conexión por URL se exige igualmente; la ruta de carpeta no basta para desbloquear.
- ¿Qué pasa si la URL guardada apunta a Brain mismo? Se rechaza.
- ¿Qué pasa con las pruebas automatizadas? Deben poder ejecutarse sin un Nexus real mediante un Nexus de prueba declarado.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: La pestaña de SIPI Nexus MUST permitir a un administrador escribir, guardar y modificar una URL de Nexus.
- **FR-002**: El sistema MUST validar el formato de la URL (esquema `https`, o `http` solo en loopback) antes de guardarla.
- **FR-003**: El sistema MUST mostrar el estado de la conexión: «No configurado», «No alcanzable» o «Conectado», con la hora de la última comprobación.
- **FR-004**: Mientras el estado no sea «Conectado», Brain MUST bloquear toda función de memoria (lectura, escritura, búsqueda, registros) para personas y agentes.
- **FR-005**: Brain bloqueado MUST mostrar un aviso claro de que se requiere conectar Nexus y, para administradores, el acceso a la pestaña de Nexus.
- **FR-006**: El bloqueo MUST aplicarse también a quien llame directamente a las funciones de Brain, no solo a la pantalla.
- **FR-007**: Las personas no administradoras MUST NOT poder cambiar la URL.
- **FR-008**: El sistema MUST volver a comprobar la conexión periódicamente y al guardar la URL, y bloquear o desbloquear Brain según el resultado sin reiniciar.
- **FR-009**: La URL guardada MUST conservarse al reiniciar Brain.
- **FR-010**: Una instalación nueva en Docker MUST arrancar en estado «No configurado» (bloqueada), coherente con la spec 016.
- **FR-011**: El sistema MUST registrar cada cambio de URL y cada cambio de estado (conectado/bloqueado) con fecha y persona o causa, sin guardar secretos.
- **FR-012**: El bloqueo MUST NOT impedir iniciar sesión, ver el estado de Nexus ni configurar la URL.
- **FR-013**: Brain MUST tolerar caídas de Nexus de hasta 10 segundos sin bloquearse; pasado ese tiempo, el bloqueo MUST ser total, sin modo de solo lectura ni período de gracia.

### Key Entities

- **Conexión a Nexus**: URL configurada, estado (no configurado, no alcanzable, conectado), hora de la última comprobación, motivo del último fallo, persona que la configuró.
- **Estado de bloqueo de Brain**: derivado de la conexión; decide si las funciones de memoria están disponibles.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Con Nexus no conectado, el 100 % de los intentos de usar funciones de memoria (pantalla y llamadas directas) se rechazan con un motivo claro.
- **SC-002**: Un administrador conecta Nexus y desbloquea Brain en menos de 1 minuto desde que abre la pestaña.
- **SC-003**: Tras una caída o recuperación de Nexus, Brain cambia de estado en menos de 1 minuto sin intervención.
- **SC-004**: Una persona nueva entiende qué hacer en la pantalla bloqueada: el 90 % localiza la pestaña de Nexus al primer intento.
- **SC-005**: Una instalación nueva en Docker siempre arranca bloqueada hasta configurar la URL.

## Assumptions

- «Conectado» significa que Nexus responde una comprobación de salud en la URL configurada; no implica comprobar permisos de cada persona.
- Solo existe una URL de Nexus por instalación de Brain.
- La URL de ejemplo `https://localhost:8443/` es la consola de SIPI Nexus del docker compose y sirve como valor sugerido, no como valor precargado.
- Los administradores existentes pueden iniciar sesión estando Brain bloqueado; las demás personas ven solo el aviso.
- Fuera de alcance: autenticar a Brain frente a Nexus con credenciales nuevas y migrar la detección por carpeta de la spec 008.
- Dependencia: Nexus expone una comprobación de salud accesible desde Brain.
