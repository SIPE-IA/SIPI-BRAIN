# Investigación técnica (Fase 0): Detección de agentes desde SIPI Nexus

**Feature**: `specs/003-nexus-agent-detection/spec.md`  
**Fecha**: 2026-12-08  
**Fuente verificada**: `C:/Users/kfernandez/projects/sipe-sipi-nexus/packages/nexus-registry/src/nexus_registry/__init__.py` y `C:/Users/kfernandez/projects/sipe-sipi-nexus/specs/006-agent-console/`

---

## R-01: Lectura en modo solo lectura del registro local de agentes de SIPI Nexus

- **Decision**: Leer directamente el archivo SQLite `registry.db` de SIPI Nexus usando `sqlx::sqlite::SqliteConnectOptions::new().filename(&registry_path).read_only(true)` (nunca `create_if_missing(true)`), proyectando exclusivamente las cinco columnas no sensibles: `SELECT agent_id, name, connection_type, ready_url, revoked FROM agents ORDER BY agent_id`. Nunca ejecutar `SELECT *`, nunca leer `secret_sha256` y nunca abrir ni parsear `.env` de SIPI Nexus.
- **Rationale**: En `sipe-sipi-nexus/packages/nexus-registry/src/nexus_registry/__init__.py`, la consola guarda los agentes en la tabla `agents (agent_id, name, connection_type, role_id, secret_sha256, ready_url, revoked)`. Abrir `registry.db` en modo solo lectura nativo desde Rust (`sqlx`, ya presente en `backend/Cargo.toml`) funciona sin que SIPI Nexus esté levantado (`FR-002`), no añade ninguna dependencia externa (Principio 1), impide modificar el registro de Nexus y elimina por construcción cualquier exposición de `secret_sha256` o secretos de `.env` (`FR-003`, Principio 6).
- **Alternatives considered**:
  - *Consultar `GET /api/agents` de la consola de Nexus por HTTP*: Rechazado por decisión del usuario (Aclaración 4 = Opción A) porque exige levantar Nexus y gestionar tokens administrativos de red dentro de SIPI-brain.
  - *Parsear `DATA_DIR` desde `<nexus_root_path>/.env`*: Rechazado por riesgo de seguridad (`.env` contiene secretos reales como `TEAMS_HMAC_SECRET` y `ADMIN_TOKEN`, violando el Principio 6).

---

## R-02: Resolución y validación determinista de la ruta local de SIPI Nexus

- **Decision**: El administrador configura `nexus_root_path` (por ejemplo `C:\Users\kfernandez\projects\sipe-sipi-nexus`) y opcionalmente `nexus_data_dir`. Al validar:
  1. Rechazar rutas vacías, con carácter NUL o rutas de red UNC (`\\...`).
  2. Comprobar que `nexus_root_path` existe, es directorio y contiene al menos un marcador estructural de SIPI Nexus (`packages/nexus-registry`, `apps/agents/sipi-nexus` o `apps/monolith`) para evitar apuntar accidentalmente a cualquier carpeta arbitraria.
  3. Resolver `registry.db` en orden determinista:
     - Si `nexus_data_dir` está definido: comprobar `<nexus_data_dir>/registry.db` (o `<nexus_data_dir>` si apunta directamente al archivo `registry.db`).
     - Si no: comprobar `<nexus_root_path>/registry.db` (útil para entornos portables o pruebas).
     - Si no: comprobar el directorio de datos predeterminado de SIPI Nexus `%LOCALAPPDATA%\sipi-nexus\registry.db` (idéntico a `nexus_registry::registry_path()`).
  4. Abrir `registry.db` en modo solo lectura y verificar la consulta de las 5 columnas esperadas antes de persistir la configuración. Si cualquier paso falla, devolver error de diagnóstico claro sin sobrescribir la configuración válida anterior ni alterar datos previos (`FR-002`, `FR-009`, Edge Case 6).
- **Rationale**: Cubre exactamente el comportamiento real de `nexus_registry.data_dir()` en Windows y permite pruebas completamente deterministas en directorios temporales sin tocar `%LOCALAPPDATA%`.
- **Alternatives considered**:
  - *Escanear recursivamente el disco buscando `registry.db`*: Rechazado por inseguro, impredecible y violatorio de límites de acceso mínimo.

---

## R-03: Extracción segura de puerto, tipo de conexión y estado desde `agents` de SIPI Nexus

- **Decision**: Mapear cada fila leída de SIPI Nexus con reglas puras y deterministas:
  - `agent_id`: validado con el mismo patrón que Nexus (`1..=64` ASCII `[A-Za-z0-9._-]`, no solo puntos).
  - `name`: si está vacío o `NULL`, usar `agent_id`.
  - `connection_type`: validar pertenencia a `('a2a', 'cli', 'foundry')`.
  - `port`: solo para `a2a` con `ready_url` válida `http(s)://...`, extraer el puerto explícito con `axum::http::Uri` (`uri.port_u16()`); si no existe puerto explícito o es `cli`/`foundry`, almacenar `NULL` (jamás inventar un puerto — `US2` Escenario 3).
  - `nexus_status`:
    - `revoked != 0` → `'revoked'`
    - `connection_type == 'foundry'` y no revocado → `'unavailable'` (mostrado como «Conexión no disponible»)
    - En otro caso → `'active'`
  - Agentes previamente detectados (`source_origin = 'sipi_nexus'`) que ya no aparecen en el nuevo escaneo pasan a `nexus_status = 'absent'` conservando íntegramente sus wikis, registros, fuentes originales y `private_experiences` (`FR-006`).
- **Rationale**: Alinea 100 % el estado visual de SIPI-brain con `apps/monolith-web/src/app.js` de SIPI Nexus (`agentState`) y preserva la integridad histórica exigida por el Principio 2 de la constitución.
- **Alternatives considered**:
  - *Eliminar filas de `agents`/`wikis` al revocar o desaparecer en Nexus*: Rechazado por violar el Principio 2 (las fuentes originales no se eliminan silenciosamente) y `FR-006`.

---

## R-04: Reemplazo de «Manage assignments» y coexistencia segura con permisos empresariales

- **Decision**:
  - Retirar el botón «Manage assignments» y `AssignmentsView` de la navegación de `frontend/src/App.vue`, reemplazándolo por **«Detectar en SIPI Nexus»** (`NexusDetectionView.vue`).
  - Introducir un helper centralizado de acceso a wiki en `backend/src/access.rs` (`wiki_access_on(conn, user_id, wiki_id, require_write)`):
    - Si el agente tiene `source_origin = 'sipi_nexus'`:
      - Lectura permitida a todo usuario activo autenticado (`FR-005`), incluso si el agente está `'revoked'` o `'absent'` (solo lectura histórica — `FR-006`).
      - Escritura (en `DepthWiki privado` o registros) permitida solo cuando `nexus_status IN ('active', 'unavailable')` — **bloqueada con `403 forbidden`** cuando `nexus_status IN ('revoked', 'absent')` (`FR-006`).
      - Todo compartimento empresarial dentro de `LLMWiki` continúa exigiendo `access::require_company_permission` vigente (`FR-005`, `FR-008`, `001 FR-014`).
    - Si el agente tiene `source_origin = 'local_seed'` (datos sembrados previos sin detección Nexus): mantiene la verificación de `wiki_assignments` para conservar compatibilidad sin regresiones con la suite de pruebas de `001` y `002`.
  - Cuando existe una configuración válida de SIPI Nexus, `GET /api/memory-map?include_inactive=true|false` ejecuta automáticamente una sincronización de solo lectura antes de proyectar el mapa (`FR-007`), devolviendo las columnas de `source_origin = 'sipi_nexus'` filtradas por `include_inactive` y añadiendo un aviso no destructivo si el registro de Nexus no está disponible temporalmente (`FR-009`).
- **Rationale**: Cumple íntegramente el cambio de regla (`FR-001`, `FR-005`, `FR-006`, `FR-007`) sin romper el aislamiento entre empresas ni las pruebas históricas de `001`/`002`.
- **Alternatives considered**:
  - *Desactivar toda comprobación de autorización de wikis globalmente*: Rechazado porque rompería el bloqueo de escritura en agentes revocados y debilitaría las regresiones de `001`.
  - *Auto-crear filas en `wiki_assignments` para cada usuario y cada agente detectado*: Rechazado por frágil al crear nuevos usuarios después de una detección y por mezclar la regla nueva con la tabla retirada.

---

## R-05: Experiencia de interfaz en español profesional («Detectar en SIPI Nexus» + filtro de inactivos)

- **Decision**:
  - Reemplazar en `frontend/src/App.vue` el botón de navegación `Manage assignments` por `Detectar en SIPI Nexus` (visible para usuarios autenticados: editable + botón de detección para `admin`; vista de solo lectura del estado de última detección para `programmer`).
  - Crear `frontend/src/views/NexusDetectionView.vue` en español profesional con:
    - Formulario (solo `admin`) para `Ruta local de SIPI Nexus` (con placeholder `C:\Users\kfernandez\projects\sipe-sipi-nexus`) y `Directorio de datos de SIPI Nexus (opcional)`.
    - Acciones `Guardar y detectar en SIPI Nexus` y `Detectar ahora`.
    - Resumen de última detección (nuevos, actualizados, revocados/ausentes, total detectados, fecha) y tabla de agentes detectados con identidad, nombre, tipo (`Agente local (a2a)`, `CLI de usuario (cli)`, `Foundry (foundry)`), puerto o `Sin puerto configurado` y estado (`Activo`, `Conexión no disponible`, `Revocado — solo lectura`, `Ausente — solo lectura`), sin mostrar jamás credenciales ni huellas.
  - Actualizar `frontend/src/views/MemoryMapView.vue` y `LayerInspectorPanel.vue` para:
    - Mostrar en el cuadro superior de cada agente su tipo de conexión y distintivo de estado (`Conexión no disponible` para `foundry`; `Revocado — solo lectura` / `Ausente — solo lectura` para inactivos).
    - Añadir un control explícito `Mostrar revocados/inactivos` en la barra del mapa (`include_inactive`).
    - Mostrar un aviso de solo lectura y deshabilitar los formularios de escritura cuando el agente seleccionado está `read_only`.
    - Mostrar un aviso no bloqueante si el refresco automático contra SIPI Nexus falló temporalmente.
- **Rationale**: Mantiene 100 % la estética «solo cuadros» de `002`, el idioma español profesional (`FR-010`) y las garantías de renderizado seguro sin `v-html`.
- **Alternatives considered**:
  - *Ocultar la pestaña de detección a los programadores*: Descartado parcialmente — mostrarles el estado de solo lectura (sin formulario de edición ni botón administrativo) da visibilidad clara de qué instancia de Nexus alimenta el mapa, coherente con Aclaración 3.
