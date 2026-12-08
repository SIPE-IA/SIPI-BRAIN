# Modelo de datos (Fase 1): Detección de agentes desde SIPI Nexus

**Feature**: `specs/003-nexus-agent-detection/spec.md`  
**Migración propuesta**: `backend/migrations/0014_nexus_agent_detection.sql`  
**Base heredada**: `specs/001-sipibrain-collective-memory/data-model.md` y `specs/002-layered-memory-ui/data-model.md` (migraciones `0001`–`0013`)

---

## 1. Extensiones de esquema SQLite (`0014_nexus_agent_detection.sql`)

### 1.1 `agents` (extensión aditiva de metadatos de catálogo Nexus)
Conserva `(id, name, active, port)` y añade los metadatos no sensibles sincronizados desde el registro local de SIPI Nexus (`FR-003`, `FR-004`, `FR-006`):

| Campo | Tipo / Restricción | Regla |
|---|---|---|
| `connection_type` | `TEXT NOT NULL DEFAULT 'a2a' CHECK(connection_type IN ('a2a', 'cli', 'foundry'))` | Tipo de entidad declarado en SIPI Nexus (`a2a` agente local, `cli` CLI de usuario, `foundry` conexión no disponible). |
| `ready_url` | `TEXT NULL CHECK(ready_url IS NULL OR (length(trim(ready_url)) BETWEEN 1 AND 512 AND instr(ready_url, char(0)) = 0))` | Dirección de aviso opcional (solo `a2a` en Nexus). Nunca contiene secretos ni tokens. |
| `nexus_status` | `TEXT NOT NULL DEFAULT 'active' CHECK(nexus_status IN ('active', 'unavailable', 'revoked', 'absent'))` | Estado de vigencia sincronizado desde Nexus (`unavailable` corresponde a `foundry` no revocado; `revoked` y `absent` son solo lectura). |
| `source_origin` | `TEXT NOT NULL DEFAULT 'local_seed' CHECK(source_origin IN ('local_seed', 'sipi_nexus'))` | Distingue agentes detectados desde SIPI Nexus de registros legados del piloto anterior. |
| `last_detected_at` | `TEXT NULL` | Marca temporal RFC 3339 UTC de la última detección en la que figuró este agente. |

- **Índice nuevo**: `agents_nexus_origin_status ON agents(source_origin, nexus_status, id)`.
- **Regla de preservación histórica**: Ninguna fila en `agents`, `wikis`, `records`, `original_sources` o `private_experiences` se borra automáticamente al revocarse o desaparecer un agente en SIPI Nexus (`FR-006`).
- **Garantía de no exposición de secretos**: No existe ni se añade ninguna columna para `secret_sha256`, credenciales ni tokens de SIPI Nexus (`FR-003`).

### 1.2 `nexus_detection_config` (tabla nueva `STRICT`, singleton)
Persiste la configuración administrativa de origen de SIPI Nexus y el resumen de la última ejecución (`FR-002`, `FR-007`, `FR-009`):

| Campo | Tipo / Restricción | Regla |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY CHECK(id = 1)` | Registro único de configuración local. |
| `nexus_root_path` | `TEXT NOT NULL CHECK(length(trim(nexus_root_path)) BETWEEN 1 AND 512 AND instr(nexus_root_path, char(0)) = 0)` | Ruta local validada de la instancia de SIPI Nexus (p. ej. `C:\Users\kfernandez\projects\sipe-sipi-nexus`). Nunca ruta UNC `\\...`. |
| `nexus_data_dir` | `TEXT NULL CHECK(nexus_data_dir IS NULL OR (length(trim(nexus_data_dir)) BETWEEN 1 AND 512 AND instr(nexus_data_dir, char(0)) = 0))` | Directorio de datos explícito opcional de SIPI Nexus; si es `NULL`, resuelve primero `<nexus_root_path>/registry.db` y luego `%LOCALAPPDATA%\sipi-nexus\registry.db`. |
| `resolved_registry_path` | `TEXT NULL` | Última ruta resuelta de `registry.db` verificada en modo solo lectura (solo visible al administrador). |
| `last_detected_at` | `TEXT NULL` | Marca temporal RFC 3339 UTC de la última detección ejecutada. |
| `last_status` | `TEXT NOT NULL CHECK(last_status IN ('unconfigured', 'ok', 'error'))` | Resultado de la última ejecución. |
| `last_error_code` | `TEXT NULL` | Código de diagnóstico seguro (sin secretos ni rutas sensibles para no administradores) cuando `last_status = 'error'`. |
| `last_summary_added` | `INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_added >= 0)` | Agentes nuevos incorporados en la última detección. |
| `last_summary_updated` | `INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_updated >= 0)` | Agentes actualizados en la última detección. |
| `last_summary_revoked` | `INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_revoked >= 0)` | Agentes marcados como `revoked` o `absent` en la última detección. |
| `last_summary_total` | `INTEGER NOT NULL DEFAULT 0 CHECK(last_summary_total >= 0)` | Total de entidades leídas en la última detección válida. |
| `updated_by` | `TEXT NULL REFERENCES users(id)` | Último administrador que guardó o actualizó la configuración. |
| `updated_at` | `TEXT NOT NULL` | Marca temporal RFC 3339 UTC de última modificación. |

---

## 2. Fuente externa de solo lectura: `registry.db` de SIPI Nexus

SIPI-brain abre únicamente `registry.db` en modo solo lectura (`read_only(true)`) y proyecta con `CAST`/`COALESCE` seguro (dado que la tabla `agents` de SIPI Nexus no declara afinidad de tipos) las cinco columnas permitidas:

```sql
SELECT
    CAST(agent_id AS TEXT) AS agent_id,
    CAST(COALESCE(name, '') AS TEXT) AS name,
    CAST(connection_type AS TEXT) AS connection_type,
    CASE WHEN ready_url IS NULL THEN NULL ELSE CAST(ready_url AS TEXT) END AS ready_url,
    CASE WHEN revoked IN (1, '1', 'true', 'TRUE') THEN 1 ELSE 0 END AS revoked_flag
FROM agents
ORDER BY agent_id
```

| Columna origen (Nexus) | Validación en SIPI-brain | Mapeo en SIPI-brain |
|---|---|---|
| `agent_id` | `1..=64` caracteres `[A-Za-z0-9._-]`, no solo puntos | `agents.id` y `wikis.id` (creando `wikis` si no existe, idempotente) |
| `name` | Opcional; si está vacío usa `agent_id` | `agents.name` y `wikis.name` |
| `connection_type` | Debe ser `'a2a'`, `'cli'` o `'foundry'` | `agents.connection_type` |
| `ready_url` | Solo `http://` o `https://` en `a2a`; puerto opcional extraído con `Uri::port_u16()` | `agents.ready_url` y `agents.port` (`NULL` si no hay puerto explícito) |
| `revoked` | Booleano / entero `0` o `1` | `1` → `nexus_status = 'revoked'`, `agents.active = 0`; `0` + `foundry` → `'unavailable'`, `active = 1`; `0` + `a2a`/`cli` → `'active'`, `active = 1` |

- **Columnas prohibidas (jamás seleccionadas)**: `secret_sha256`, cualquier credencial o archivo `.env`.

---

## 3. Proyecciones y transiciones de estado

### 3.1 Extensión de `AgentMapColumn` y `MemoryMapSnapshot`
- `AgentMapColumn` incorpora:
  - `connection_type: 'a2a' | 'cli' | 'foundry'`
  - `nexus_status: 'active' | 'unavailable' | 'revoked' | 'absent'`
  - `read_only: boolean` (`true` cuando `nexus_status` es `'revoked'` o `'absent'`)
- `MemoryMapSnapshot` incorpora:
  - `nexus_sync_warning: string | null` (aviso no destructivo cuando existe configuración Nexus pero el refresco automático falló temporalmente; el último catálogo válido se conserva).
  - `has_inactive_agents: boolean` (permite mostrar u ofrecer el filtro `Mostrar revocados/inactivos`).

### 3.2 `NexusDetectionState` y `NexusDetectionReport`
- `NexusDetectionState` (`GET /api/nexus-detection`):
  - `configured: boolean`
  - `nexus_root_path: string | null` (visible para `admin`; omitido o `null` para `programmer` para no exponer rutas internas del servidor)
  - `nexus_data_dir: string | null` (solo `admin`)
  - `last_detected_at: string | null`
  - `last_status: 'unconfigured' | 'ok' | 'error'`
  - `last_error_message: string | null`
  - `summary: { added, updated, revoked_or_absent, total }`
  - `agents: DetectedNexusAgent[]` (`agent_id`, `wiki_id`, `name`, `connection_type`, `port`, `nexus_status`, `read_only`, `last_detected_at`)
- `NexusDetectionReport` (`POST /api/admin/nexus-detection/config` y `/detect`): devuelve `NexusDetectionState` actualizado tras completar la transacción atómica de sincronización.

### 3.3 Transiciones de estado de un agente detectado
1. **No existe en SIPI-brain → Nuevo en Nexus**:
   - Activo (`a2a`/`cli`) → inserta `agents(source_origin='sipi_nexus', nexus_status='active', active=1)` + `wikis(id=agent_id, agent_id=agent_id)`. Cero filas creadas en `company_permissions` (`FR-008`).
   - Foundry no revocado → `nexus_status='unavailable', active=1`.
   - Ya revocado en Nexus → `nexus_status='revoked', active=0` (solo lectura).
2. **Existe en SIPI-brain (`sipi_nexus`) → Presente en Nexus**:
   - Actualiza `name`, `connection_type`, `ready_url`, `port`, `nexus_status`, `active`, `last_detected_at` conservando íntegros `records`, `original_sources`, `private_experiences` y `company_permissions`.
3. **Existe en SIPI-brain (`sipi_nexus`) → Ausente en nuevo escaneo de Nexus**:
   - Cambia a `nexus_status='absent', active=0` (solo lectura), conservando íntegra toda su memoria histórica (`FR-006`).
4. **Configuración nueva inválida o `registry.db` ilegible**:
   - Transacción abortada antes de persistir: la configuración anterior válida y todos los registros de memoria permanecen sin cambios (`FR-009`, Edge Case 6).
