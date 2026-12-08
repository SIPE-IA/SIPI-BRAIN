# Contratos de interfaz (Fase 1): Detección de agentes de SIPI Nexus y mapa actualizado

**Feature**: `specs/003-nexus-agent-detection/spec.md`  
**Complementa y actualiza**: `specs/002-layered-memory-ui/contracts/layered-memory-ui.md` y `specs/001-sipibrain-collective-memory/contracts/application.md`

Todas las rutas HTTP locales conservan sesión autenticada (`sipibrain.sid`, `HttpOnly`, `SameSite=Strict`), validación de `Origin` y `X-CSRF-Token` en mutaciones `POST`, cabeceras `Cache-Control: no-store` / `X-Content-Type-Options: nosniff` y deserialización estricta `#[serde(deny_unknown_fields)]`.

---

## 1. Nuevos endpoints HTTP de configuración y detección de SIPI Nexus

### 1.1 `GET /api/nexus-detection`
Devuelve el estado actual de detección de SIPI Nexus y los agentes detectados (sin credenciales ni huellas).

- **Autorización**: Usuario autenticado (`auth::require_user`).
- **Reglas de privacidad por rol**:
  - `admin`: recibe `nexus_root_path`, `nexus_data_dir`, resumen de última ejecución y lista `agents` (sin secretos ni huellas).
  - `programmer`: recibe estado, resumen y lista `agents` en solo lectura, con `nexus_root_path: null` y `nexus_data_dir: null` (sin exponer rutas internas del servidor).
- **Respuesta `200 OK`**:
```json
{
  "configured": true,
  "nexus_root_path": "C:\\Users\\kfernandez\\projects\\sipe-sipi-nexus",
  "nexus_data_dir": null,
  "last_detected_at": "2026-12-08T12:40:00Z",
  "last_status": "ok",
  "last_error_message": null,
  "summary": {
    "added": 2,
    "updated": 1,
    "revoked_or_absent": 0,
    "total": 3
  },
  "agents": [
    {
      "agent_id": "cli-demo",
      "wiki_id": "cli-demo",
      "name": "CLI Demo",
      "connection_type": "cli",
      "port": null,
      "nexus_status": "active",
      "read_only": false,
      "last_detected_at": "2026-12-08T12:40:00Z"
    }
  ]
}
```

### 1.2 `POST /api/admin/nexus-detection/config`
Valida la ruta local de SIPI Nexus (y `nexus_data_dir` opcional), verifica la lectura en modo solo lectura de `registry.db`, persiste la configuración y ejecuta la sincronización idempotente de agentes (`FR-002`, `FR-003`, `FR-004`, `FR-007`).

- **Autorización**: Exclusivamente `access::admin_on` (`403 forbidden` para `programmer` sin mutación).
- **Cuerpo de entrada** (`NexusDetectionConfigInput`):
```json
{
  "nexus_root_path": "C:\\Users\\kfernandez\\projects\\sipe-sipi-nexus",
  "nexus_data_dir": null
}
```
- **Respuesta `200 OK`**: `NexusDetectionState` actualizado con el resultado de la detección.
- **Errores (sin sobrescribir configuración válida previa ni borrar memoria)**:
  - `400 invalid_input`: ruta vacía, carácter NUL, ruta UNC (`\\...`), carpeta inexistente o sin estructura válida de SIPI Nexus, o `registry.db` ausente/corrupto/esquema inválido.
  - `403 forbidden`: usuario sin rol de administrador o token CSRF/`Origin` inválido.
  - `401 unauthenticated`: sin sesión.

### 1.3 `POST /api/admin/nexus-detection/detect`
Re-ejecuta la detección contra la configuración guardada de SIPI Nexus (`FR-003`, `FR-004`, `FR-007`).

- **Autorización**: Exclusivamente `access::admin_on` (`403 forbidden` para `programmer`).
- **Cuerpo de entrada**: `{}` (objeto JSON vacío estricto).
- **Respuesta `200 OK`**: `NexusDetectionState` actualizado (idempotente si no hubo cambios en Nexus).
- **Errores**:
  - `400 invalid_input`: aún no existe configuración guardada de SIPI Nexus, o el registro de Nexus ya no es legible (actualiza `last_status = 'error'` sin borrar agentes ni memoria previa).
  - `403 forbidden`: no administrador.

---

## 2. Actualizaciones a endpoints existentes

### 2.1 `GET /api/memory-map?include_inactive=false|true`
- **Sincronización automática (`FR-007`)**: Si existe una configuración guardada de SIPI Nexus, ejecuta antes de leer el mapa una sincronización en modo solo lectura contra `registry.db`. Si `registry.db` falla temporalmente, conserva los agentes y registros previos e informa `nexus_sync_warning` en español profesional (`FR-009`).
- **Regla de visibilidad (`FR-005`, `FR-006`)**:
  - Cuando existen agentes sincronizados de SIPI Nexus (`source_origin = 'sipi_nexus'`), todo usuario autenticado recibe automáticamente las columnas con `nexus_status IN ('active', 'unavailable')`.
  - Si `include_inactive=true`, incluye además columnas con `nexus_status IN ('revoked', 'absent')` marcadas con `read_only: true`.
  - Dentro de `LLMWiki`, `companies` sigue filtrándose estrictamente por `company_permissions(subject_kind='user', action='read')` vigente (`FR-005`, `FR-008`).
  - Cuando aún no se ha configurado SIPI Nexus, mantiene el comportamiento compatible para agentes legados asignados (`source_origin = 'local_seed'`).

### 2.2 Reglas de lectura y escritura en agentes detectados (`FR-005`, `FR-006`)
- Para agentes con `source_origin = 'sipi_nexus'`:
  - **Lectura** (`GET /api/wikis/{id}/private-experiences`, `GET /api/wikis/{id}/records`, `GET /api/wikis/{id}/companies/{company_id}/records`): permitida a todo usuario activo autenticado (manteniendo `CompanyPermission(read)` obligatorio para empresas), incluso si el agente está `revoked` o `absent` (consulta histórica en solo lectura).
  - **Escritura** (`POST /api/wikis/{id}/private-experiences`, `POST /api/wikis/{id}/companies/{company_id}/records`, `POST /api/wikis/{id}/records`, `POST /api/wikis/{id}/sources`, `POST .../proposals`): bloqueada con `403 forbidden` si `nexus_status IN ('revoked', 'absent')`. Si está vigente (`active`/`unavailable`), permitida a usuarios autenticados (siempre exigiendo `CompanyPermission(write)` en compartimentos de empresa).

---

## 3. Contrato de interfaz y reemplazo de «Manage assignments» (`FR-001`, `FR-006`, `FR-010`)

1. **Navegación principal (`frontend/src/App.vue`)**:
   - Se elimina por completo el botón `Manage assignments` y la vista `AssignmentsView.vue` de la navegación.
   - Se incorpora el botón **`Detectar en SIPI Nexus`** en español profesional (accesible para usuarios autenticados; controles de edición y detección habilitados únicamente para `admin`).
2. **Vista `NexusDetectionView.vue`**:
   - Etiquetas, botones y mensajes 100 % en español profesional.
   - Muestra estado actual, formulario de ruta local de SIPI Nexus y directorio de datos opcional (solo `admin`), botones `Guardar y detectar en SIPI Nexus` y `Detectar ahora`, resumen de conteos y tabla de agentes detectados (identidad, nombre, tipo `Agente local (a2a)` / `CLI de usuario (cli)` / `Foundry (foundry)`, puerto o `Sin puerto configurado`, estado `Activo` / `Conexión no disponible` / `Revocado — solo lectura` / `Ausente — solo lectura`).
   - Jamás muestra credenciales, tokens ni huellas criptográficas.
3. **Mapa por cuadros (`MemoryMapView.vue`) e inspector (`LayerInspectorPanel.vue`)**:
   - Cada columna muestra tipo de conexión + estado (`Conexión no disponible` en `foundry`, `Revocado — solo lectura` o `Ausente — solo lectura` cuando está inactivo).
   - Incluye casilla/botón `Mostrar revocados/inactivos` en la barra del mapa.
   - En agentes `read_only === true`, el inspector muestra aviso explícito de solo lectura y deshabilita los formularios de alta.
   - Cero usos de `v-html`.
