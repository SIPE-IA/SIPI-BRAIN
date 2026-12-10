# Investigación: 010 memoria compartida de la empresa

## Hechos comprobados en el código

| Hecho | Evidencia |
|---|---|
| El servidor solo escucha en loopback y rechaza orígenes no locales | `backend/src/config.rs:30-55` |
| La cookie ya es `Secure` cuando el origen es `https`; hay CSRF y comprobación de origen | `backend/src/api.rs:141-146, 256-280` |
| No se encontró límite de intentos de inicio de sesión | búsqueda en `api.rs`, `auth.rs` |
| Nexus envía aportes a `/api/agent/contributions`; **Brain no implementa esa ruta** | `sipe-sipi-nexus/.../infrastructure/brain.py:52-61`; búsqueda en `backend/src` |
| Nexus autentica ese envío con cookie, no con token de conector | `brain.py:33-40` |
| Existe un canal con token de conector bajo `/api/nexus-exchange/v1` | `backend/src/nexus_exchange.rs:235-277` |
| Resolver conflictos exige administrador | `backend/src/services.rs:1328` |
| El rol de aprobación por empresa puede apoyarse en `company_permission_managers` | migración `postgres/0004` |
| Si la detección de Nexus está configurada, las wikis manuales quedan en solo lectura | `backend/src/access.rs:88-96` |
| El MCP de Nexus es remoto (HTTP): no puede leer archivos del equipo del programador | `sipe-sipi-nexus/specs/003-nexus-mcp-memory/contracts/mcp-tools.md` |

## Decisiones

### R1. HTTPS mediante proxy inverso; Brain sigue en loopback
- **Decisión**: Caddy en el mismo servidor termina TLS con el certificado de la empresa y reenvía a `127.0.0.1:8080`. El único cambio en Brain es aceptar un `SIPIBRAIN_ORIGIN` `https` no local.
- **Motivo**: no se toca el requisito de escucha local ni el de Nexus; un binario sin dependencias.
- **Alternativas**: TLS dentro de Brain (más código y dependencias); IIS con ARR (más piezas que configurar).

### R2. Servicios de Windows con WinSW
- **Decisión**: WinSW (versión y SHA-256 fijados) registra Brain; Caddy usa el mismo mecanismo.
- **Motivo**: sin cambios en el binario, con reinicio automático y registros.
- **Alternativas**: crate `windows-service` (código y dependencia nuevos); tarea programada (supervisión pobre).

### R3. Aportes por el canal del conector
- **Decisión**: nueva ruta `POST /api/nexus-exchange/v1/contributions` con el token de conector. Nexus apunta `BRAIN_CONTRIBUTIONS_PATH` a ella y envía `Authorization: Bearer`.
- **Motivo**: reutiliza una autenticación existente, limitada a loopback y bloqueada en el proxy.
- **Alternativas**: sesión de usuario con cookie (caduca y mezcla identidades).

### R4. «Sin revisar» es un estado derivado
- **Decisión**: una revisión sin fila `verified` en `knowledge_reviews` se muestra como «sin revisar». No hay columna nueva.

### R5. La empresa se obtiene del RFD con campos explícitos
- **Decisión**: la CLI lee `docs/RFD*.md` y envía su texto a Nexus, que extrae `company_id`, `client_id` y `project_id` de líneas explícitas. Sin ellos no se guarda nada.
- **Motivo**: determinista; no adivina. El MCP remoto no puede leer el disco.
- **Alternativas**: deducción con un modelo (riesgo de empresa equivocada).

### R6. La captura «automática» la dispara la CLI
- **Decisión**: Nexus publica instrucciones MCP para que el agente envíe resúmenes con `submit_contribution` al cerrar un hito; en CLIs con hooks, un hook de fin de sesión lo refuerza.
- **Límite**: un servidor MCP no observa la sesión. No se puede garantizar el 100 % de captura.

### R7. Doble filtro de secretos
- **Decisión**: Nexus rechaza antes de encolar; Brain vuelve a comprobar y rechaza (`422`). Patrones: claves privadas, tokens `Bearer`, `password=`, cadenas de conexión con credenciales.
- **Límite**: el filtro por patrones no detecta todo; por eso el programador puede retirar lo capturado.

### R8. Cola de reintentos en Nexus
- **Decisión**: Nexus guarda el aporte pendiente en su almacén local, máximo 24 h, y revalida el permiso antes de entregar. Requiere cambiar su contrato actual («no reintenta ni guarda el cuerpo»).

### R9. Agrupación calculada bajo demanda (P3)
- **Decisión**: k-means en Rust sobre los embeddings que el usuario puede leer; sin tabla nueva. Depende de activar la búsqueda semántica.
- **Límite**: adecuado hasta unos miles de registros; después, precalcular.

## Pendiente de terceros
- Certificado y nombre DNS interno (infraestructura).
- Política de conservación de datos (SIPECOM). Hasta entonces, datos sintéticos.
