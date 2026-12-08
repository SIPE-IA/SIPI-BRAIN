# Investigación técnica (Fase 0): Mapa visual por cuadros de capas de memoria y reglas de destino

**Feature**: `specs/002-layered-memory-ui/spec.md`  
**Fecha**: 2026-12-08  
**Objetivo**: Resolver todas las incógnitas técnicas y decisiones de diseño sobre el backend Rust y el frontend Vue 3 + TypeScript existentes antes de congelar el modelo de datos y los contratos.

---

## R-01: Representación de identidad y puerto por agente en el esquema actual

- **Decision**: Añadir una columna opcional `port INTEGER CHECK(port IS NULL OR (port BETWEEN 1 AND 65535))` a la tabla `agents` en la migración `0013_layered_memory_ui.sql` y exponerla en los DTOs del mapa (`GET /api/memory-map`) y de wikis. Cuando `port` es `NULL`, la interfaz muestra explícitamente «Sin puerto configurado» sin inventar ni sondear puertos.
- **Rationale**: En `backend/migrations/0002_wikis.sql`, `agents` solo tiene `(id, name, active)`. `FR-001` exige mostrar «Identidad + puerto» en el cuadro superior de cada agente, mientras la constitución y `001` prohíben inventar direcciones o descubrir puertos automáticamente. Una columna nullable preserva 100 % de compatibilidad con pruebas y datos existentes de `001`.
- **Alternatives considered**:
  - *Derivar puertos desde variables de entorno*: Rechazado porque no escala dinámicamente a N agentes gestionados en SQLite y acopla la UI a configuración estática.
  - *Hacer `port` obligatorio (`NOT NULL`)*: Rechazado porque rompería migraciones y pruebas existentes donde los agentes aún no tienen puerto asignado.

---

## R-02: Vinculación de registros de `LLMWiki` a compartimentos de empresa sin romper `001`

- **Decision**: Añadir una columna opcional `company_id TEXT` a `records` en `0013_layered_memory_ui.sql` con llave foránea compuesta `(wiki_id, company_id) REFERENCES company_compartments(wiki_id, company_id)` e índice `records_by_wiki_company(wiki_id, company_id, id)`. Al listar registros de un compartimento (`GET /api/wikis/{wiki_id}/companies/{company_id}/records`), devolver registros donde `r.company_id = company_id` o exista un `company_fragments` vinculado a `(wiki_id, company_id, record_id)`, exigiendo siempre tanto `wiki_assignment` activa como `company_permissions(subject_kind='user', action='read')` vigente. Al crear un registro con destino `LLMWiki + empresa`, exigir `company_permissions(subject_kind='user', action='write')` vigente. Además, endurecer `GET /api/wikis/{wiki_id}/records` y `GET /api/wikis/{wiki_id}/records/{record_id}` para excluir/denegar registros con `company_id IS NOT NULL` si el usuario no posee `CompanyPermission(read)` vigente.
- **Rationale**: En `001`, `company_fragments` proyecta fragmentos inmutables hacia Nexus, mientras `records` soporta edición colaborativa, revisiones, fuentes originales y conflictos pendientes (`active | conflicted`). Añadir `company_id` directamente en `records` permite que al desplegar una empresa en la UI se vean sus registros reales con autoría, proyectos y estado de conflicto pendiente (`FR-002`, Edge Case 7), sin romper los registros legados sin `company_id` ni el flujo de `company_fragments`. Endurecer las rutas generales de `records` impide sortear la frontera empresarial mediante asignación de wiki (`001 FR-014`, `002 FR-004`).
- **Alternatives considered**:
  - *Mostrar solo `company_fragments` al desplegar una empresa*: Rechazado porque los registros nuevos guardados desde la UI no requieren proyección Nexus inmediata y `company_fragments` no representa el estado de conflicto concurrente ni el detalle completo del registro.
  - *Reutilizar `records.client_id` como sinónimo de `company_id`*: Rechazado porque `clients` no tiene integridad referencial con `company_compartments(wiki_id, company_id)` ni garantiza la separación de permisos empresariales por wiki.

---

## R-03: Exposición HTTP controlada de `DepthWiki privado` para usuarios asignados

- **Decision**: Retirar los modelos centrales de `PrivateExperience` y su parser de fila (`parse_private_experience`) del feature flag `spec001-exchange-contract` en `backend/src/models.rs` y `backend/src/services.rs` (manteniendo detrás de ese flag únicamente los adaptadores sintéticos de intercambio/Nexus). Añadir dos rutas HTTP protegidas por sesión + CSRF/Origin:
  - `GET /api/wikis/{wiki_id}/private-experiences`: verifica `assignment_on(user, wiki_id)` y devuelve solo entradas `state = 'active'` de `owner_agent_id = wiki.agent_id` donde `company_id IS NULL` (lógica operativa del agente) o el usuario posee `CompanyPermission(User, read)` vigente para `(wiki_id, company_id)`.
  - `POST /api/wikis/{wiki_id}/private-experiences`: verifica `assignment_on(user, wiki_id)` y registra una nueva entrada operativa propia del agente (`owner_agent_id = wiki.agent_id`, `company_id = NULL`, `author_id = user.id`, `origin_kind = 'ui_contribution'`, `state = 'active'`, `review_status = 'unreviewed'`).
- **Rationale**: En `002` (`FR-003`, `FR-004`, `FR-005`), `DepthWiki privado` almacena la lógica operativa y forma de trabajar propia de cada agente (sin exigir empresa en UI) y permite lectura/escritura a los usuarios asignados a ese agente, filtrando cualquier entrada heredada con `company_id` según permisos empresariales y sin permitir jamás que otro agente consulte esas entradas (`001 FR-016`).
- **Alternatives considered**:
  - *Mantener `PrivateExperience` bajo `spec001-exchange-contract` y habilitar el flag por defecto*: Rechazado porque mezclaría arneses sintéticos de pruebas de Nexus con el binario HTTP normal de producción local.
  - *Crear una tabla nueva paralela a `private_experiences`*: Rechazado por violar el principio constitucional de simplicidad y fragmentar la memoria privada del agente.

---

## R-04: Almacenamiento y gobierno de «Reglas de destino por capa»

- **Decision**: Crear la tabla `layer_governance_rules` en `0013_layered_memory_ui.sql` con exactamente tres filas canónicas (`layer_key IN ('llmwiki_company', 'depthwiki_private', 'depthwiki_global')`), sembradas en la propia migración con criterios iniciales en español profesional alineados con `FR-005`. Exponer `GET /api/layer-rules` (lectura para cualquier usuario autenticado, también embebido en `GET /api/memory-map`) y `POST /api/admin/layer-rules/{layer_key}` (escritura exclusiva mediante `access::admin_on`, con CSRF/Origin y `#[serde(deny_unknown_fields)]`). Las validaciones estructurales críticas permanecen codificadas de forma inmutable en Rust y en restricciones SQL `CHECK`/`FOREIGN KEY`.
- **Rationale**: Satisface `FR-006` (criterios descriptivos y ejemplos editables solo por el administrador, visibles en cada cuadro y junto al selector de destino) sin introducir motores dinámicos de reglas ni debilitar las garantías constitucionales de aislamiento y aprobación global.
- **Alternatives considered**:
  - *Reutilizar `wiki_maintenance.rules` por cada wiki*: Rechazado porque las reglas de destino definen el contrato global entre las tres capas del sistema, no el mantenimiento individual de una sola wiki.
  - *Guardar las reglas en un archivo JSON local*: Rechazado porque perdería transacciones atómicas ACID, trazabilidad de autoría (`updated_by` referenciando `users.id`) y consistencia ante concurrencia que ya brinda SQLite.

---

## R-05: Snapshot único autorizado para el mapa visual y prevención de fuga de metadatos

- **Decision**: Exponer `GET /api/memory-map` como fuente de verdad del mapa superior de cuadros. En una sola transacción de lectura, el backend consulta únicamente:
  1. Las wikis/agentes con `wiki_assignments` activa para el usuario (`u.active = 1 AND g.active = 1`), junto con el `port` del agente.
  2. Para cada wiki autorizada, únicamente los `company_compartments` donde el usuario posee al menos un `company_permissions(subject_kind='user', action='read')` activo, no revocado y no expirado (calculando además el indicador booleano `can_write` desde `action='write'`).
  3. Las tres filas de `layer_governance_rules`.
  4. Resumen de `DepthWiki global`: conteo de patrones con `status = 'approved'` y el indicador `can_review_candidates` derivado de `global_publication_approvers` (sin exponer conteo ni existencia de candidatos pendientes a usuarios no aprobadores).
  5. Metadato estático de frontera de mediación (`nexus_boundary`) para la leyenda del diagrama.
- **Rationale**: Un endpoint agregado calculado en servidor garantiza la invisibilidad total de agentes, compartimentos y candidatos no autorizados (`FR-004`, `SC-002`, `SC-003`), evita cascadas de peticiones N+1 desde Vue y garantiza que ningún valor de `secret_reservations` o bóveda de Windows cruce jamás hacia la capa de memoria (`FR-008`).
- **Alternatives considered**:
  - *Armar el mapa en el frontend llamando múltiples endpoints existentes*: Rechazado porque hoy no existen endpoints HTTP para compartimentos por empresa ni para `port` ni para `layer_governance_rules`, y dispersaría comprobaciones de autorización en el cliente.

---

## R-06: Arquitectura de interfaz Vue 3 («solo cuadros», mapa fijo + inspector único, español profesional)

- **Decision**: Reorganizar la vista principal autenticada en `frontend/src/App.vue` para abrir directamente en el componente `MemoryMapView.vue` (preservando la navegación superior para búsqueda manual, gestión de asignaciones, creación de secretos locales y vista clásica de wiki si se requiere para conflictos/revisiones/mantenimiento sin regresiones — `FR-009`). Estructurar el mapa en componentes modulares limpios:
  - `MemoryMapView.vue`: Grid horizontal adaptable para N columnas de agentes (`Agente` con identidad y puerto → cuadro `LLMWiki` → cuadro `DepthWiki privado`) y base transversal de ancho completo (`DepthWiki global`), más conectores visuales claros y nota de frontera SIPI Nexus (`FR-001`, `FR-007`). Estética estricta basada solo en cuadros delimitados (sin gráficos decorativos ni tarjetas ornamentales).
  - `LayerInspectorPanel.vue`: Único cuadro desplegable fijo debajo del mapa que se actualiza al seleccionar cualquier cuadro (`activeSelection: { kind: 'llmwiki', wikiId, companyId? } | { kind: 'private', wikiId } | { kind: 'global' } | null`), reemplazando el contexto anterior de forma atómica (`FR-002`, `FR-003`) y mostrando:
    - En `LLMWiki`: fila de cuadros de empresas autorizadas; al tocar una empresa, lista de registros (con proyectos, autoría y estado de conflicto pendiente) + acceso a detalle (`RecordView`) + acción para aportar conocimiento en ese destino.
    - En `DepthWiki privado`: lista de entradas operativas del agente + formulario para registrar nueva lógica operativa del agente.
    - En `DepthWiki global`: búsqueda y lista de patrones aprobados + envío de propuestas + (solo si `can_review_candidates === true`) revisión y decisión de propuestas pendientes reutilizando los endpoints existentes de `001`.
  - `LayerGovernancePanel.vue` y `LayerContributeForm.vue`: Opción dedicada para consultar/editar las reglas de destino por capa (edición exclusiva de `admin`) y selector unificado de capa destino al aportar nuevo conocimiento (mostrando la regla guía vigente junto a cada opción y validando empresa obligatoria en `LLMWiki` o confirmación de ausencia de datos privados en `DepthWiki global` — `FR-006`).
  - Todas las etiquetas visibles de estas vistas se redactan en español profesional coherente con el diagrama (`FR-011`), manteniendo código e identificadores internos en inglés (`AGENTS.md`) y renderizando texto de memoria exclusivamente como texto plano/escapado (nunca `v-html`).
- **Rationale**: Reutiliza Vue 3 `<script setup>` + TypeScript sin añadir dependencias externas (cero librerías de UI o diagramas pesadas), garantiza accesibilidad por teclado (`button`, `aria-expanded`, `aria-pressed`, `role="status"`), facilita pruebas deterministas con Vitest + `@vue/test-utils` y evita cualquier fuga entre contextos al tener una única unión discriminada `activeSelection`.
- **Alternatives considered**:
  - *Librería externa de grafos/nodos (p. ej. Vue Flow o D3)*: Rechazado por contradecir «solo debe ser cuadros», complicar accesibilidad y pruebas en `jsdom`, y añadir peso innecesario contra el principio constitucional 1 (simplicidad).
  - *Acordeones en línea dentro de cada columna*: Descartado explícitamente por el usuario en la aclaración 4 (eligió Opción A: mapa superior fijo + único cuadro desplegable debajo).
