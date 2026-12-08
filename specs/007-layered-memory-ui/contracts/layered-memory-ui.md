# Contratos de interfaz (Fase 1): API HTTP local y contrato visual por cuadros

**Feature**: `specs/002-layered-memory-ui/spec.md`  
**Complementa**: `specs/001-sipibrain-collective-memory/contracts/application.md` y `specs/001-sipibrain-collective-memory/contracts/depthwiki.md`

Todas las rutas HTTP locales operan exclusivamente bajo la frontera de seguridad existente en `backend/src/api.rs`:
- Sesión autenticada (`sipibrain.sid`, `HttpOnly`, `SameSite=Strict`), cabeceras `Cache-Control: no-store` y `X-Content-Type-Options: nosniff`.
- En toda mutación (`POST`), validación obligatoria de cabecera `Origin` exacta de loopback y `X-CSRF-Token` coincidente con la sesión.
- Deserialización estricta con `#[serde(deny_unknown_fields)]`.
- Sin fuga de existencia: cualquier acceso no autorizado a wikis, empresas o candidatos devuelve `404 not_found` o `403 forbidden` genérico sin revelar nombres, conteos ni identificadores ajenos (`FR-004`).

---

## 1. Endpoints HTTP nuevos y endurecidos

### 1.1 `GET /api/memory-map`
Devuelve el snapshot autorizado del mapa visual por cuadros (`FR-001`, `FR-004`, `FR-007`).

- **Autorización**: Usuario autenticado (`auth::require_user`).
- **Respuesta `200 OK`**:
```json
{
  "agents": [
    {
      "wiki_id": "wiki-insight",
      "agent_id": "sipi-insight",
      "agent_name": "SIPI Insight",
      "port": 8101,
      "companies": [
        {
          "company_id": "empresa-a",
          "display_name": "Empresa A",
          "can_write": true
        }
      ]
    }
  ],
  "layer_rules": [
    {
      "layer_key": "llmwiki_company",
      "title": "LLMWiki por empresa",
      "criteria_summary": "Lógica privada, decisiones, RFDs y antecedentes específicos de cada empresa.",
      "examples_text": "Reglas de negocio del cliente, RFDs de proyecto, decisiones de alcance.",
      "updated_by": null,
      "updated_at": "2026-12-08T00:00:00Z"
    }
  ],
  "global_summary": {
    "approved_count": 3,
    "can_review_candidates": false
  },
  "nexus_boundary": {
    "mediation_mode": "manual_pilot_approval",
    "live_integration_enabled": false
  }
}
```
- **Garantías negativas**:
  - `agents` omite cualquier agente sin `wiki_assignment` activa o con `agents.active = 0`.
  - `companies` omite cualquier compartimento sin `company_permissions(subject_kind='user', action='read')` vigente y no revocado.
  - `global_summary` nunca expone conteos ni detalles de candidatos pendientes.
  - Nunca incluye información de `secret_reservations` ni bóveda local.

---

### 1.2 `GET /api/wikis/{wiki_id}/companies/{company_id}/records`
Lista los registros de `LLMWiki` pertenecientes al compartimento de empresa especificado (`FR-002`, `FR-004`).

- **Autorización**: `assignment_on(user, wiki_id)` **y** `require_company_permission(User, user.id, wiki_id, company_id, project_id, Read, None, now)`.
- **Parámetros de consulta opcionales**: `project_id`, `q`, `limit` (máx. 100, defecto 50), `offset` (defecto 0).
- **Respuesta `200 OK`**: `{ "items": RecordSummary[] }` (incluyendo `id`, `wiki_id`, `company_id`, `kind`, `title`, `project_id`, `client_id`, `head_revision_id`, `generation`, `state`, donde `state` preserva `'active' | 'conflicted'`).
- **Errores**: `401 unauthenticated`, `400 invalid_input` (`company_id` inválido), `404 not_found` (wiki no asignada), `403 forbidden` (sin permiso empresarial de lectura; sin revelar si la empresa existe).

### 1.3 `POST /api/wikis/{wiki_id}/companies/{company_id}/records`
Crea un registro de conocimiento en el compartimento empresarial de la `LLMWiki` del agente (`FR-002`, `FR-005`, `FR-006`).

- **Autorización**: `assignment_on(user, wiki_id)` **y** `require_company_permission(User, user.id, wiki_id, company_id, project_id, Write, None, now)`.
- **Cuerpo de entrada**: Mismo contrato idempotente de `RecordInput` (`submission_id`, `kind`, `title`, `body_markdown`, `project_id?`, `client_id?`, `epistemic_kind`, `source_ids`), asociando `company_id` desde la ruta verificada (nunca se acepta `company_id` arbitrario sin validar pertenencia en `company_compartments`).
- **Respuesta `201 Created`**: `RecordDetail` (con `company_id` establecido).
- **Errores**: `400 invalid_input`, `403 forbidden` (sin permiso `write` en esa empresa), `404 not_found`, `409 idempotency_conflict`.

### 1.4 Endurecimiento de rutas existentes de `records`
- `GET /api/wikis/{wiki_id}/records`: excluye cualquier registro con `company_id IS NOT NULL` para el que el usuario no posea `CompanyPermission(User, read)` vigente.
- `GET /api/wikis/{wiki_id}/records/{record_id}`: si el registro tiene `company_id IS NOT NULL`, exige `CompanyPermission(User, read)` vigente; en caso contrario devuelve `403 forbidden` sin exponer contenido ni metadatos.

---

### 1.5 `GET /api/wikis/{wiki_id}/private-experiences`
Lista las entradas activas de `DepthWiki privado` del agente propietario de `wiki_id` (`FR-003`, `FR-004`, `FR-005`).

- **Autorización**: `assignment_on(user, wiki_id)`.
- **Parámetros de consulta opcionales**: `q`.
- **Regla de filtrado**: Devuelve filas de `private_experiences` con `owner_agent_id = wiki.agent_id` y `state = 'active'` donde `company_id IS NULL` **o** el usuario posee `CompanyPermission(User, read)` vigente para `(wiki_id, company_id)`.
- **Respuesta `200 OK`**:
```json
{
  "items": [
    {
      "id": "pe-001",
      "owner_agent_id": "sipi-insight",
      "company_id": null,
      "project_id": null,
      "title": "Flujo estándar de levantamiento de RFDs",
      "body_markdown": "Validar actores, restricciones y criterios verificables antes de cerrar.",
      "epistemic_kind": "decision",
      "origin_kind": "ui_contribution",
      "origin_ref": "ui:memory-map",
      "author_id": "usr-01",
      "created_at": "2026-12-08T00:00:00Z",
      "state": "active",
      "review_status": "unreviewed"
    }
  ]
}
```

### 1.6 `POST /api/wikis/{wiki_id}/private-experiences`
Registra una nueva entrada de lógica operativa propia del agente en su `DepthWiki privado` (`FR-005`, `FR-006`).

- **Autorización**: `assignment_on(user, wiki_id)`.
- **Cuerpo de entrada** (`PrivateExperienceInput`):
```json
{
  "title": "Cómo estructurar estimaciones iterativas",
  "body_markdown": "Descomponer primero por historias independientes y luego validar supuestos.",
  "epistemic_kind": "decision",
  "origin_ref": "guia-equipo-local"
}
```
- **Reglas**:
  - `owner_agent_id` se deriva siempre de `wiki.agent_id` en el servidor.
  - `company_id` se persiste como `NULL` desde la UI (lógica operativa propia del agente, no lógica empresarial).
  - `author_id` se deriva de la sesión autenticada; `origin_kind = "ui_contribution"`, `state = "active"`, `review_status = "unreviewed"`.
- **Respuesta `201 Created`**: `PrivateExperience`.
- **Errores**: `400 invalid_input`, `404 not_found` (wiki no asignada).

---

### 1.7 `GET /api/layer-rules` y `POST /api/admin/layer-rules/{layer_key}`
Gestionan las reglas descriptivas guía de qué corresponde a cada capa (`FR-006`).

- **`GET /api/layer-rules`**:
  - **Autorización**: Usuario autenticado.
  - **Respuesta `200 OK`**: `{ "items": LayerGovernanceRule[] }` (3 filas en orden fijo).
- **`POST /api/admin/layer-rules/{layer_key}`**:
  - **Autorización**: Exclusivamente `access::admin_on` (`403 forbidden` para `programmer` sin alterar estado).
  - **Parámetro de ruta**: `layer_key` en `{'llmwiki_company', 'depthwiki_private', 'depthwiki_global'}` (`400 invalid_input` para cualquier otro valor).
  - **Cuerpo de entrada** (`LayerRuleInput`):
    ```json
    {
      "criteria_summary": "Lógica privada de cada empresa, RFDs y decisiones por cliente.",
      "examples_text": "Reglas de facturación de Empresa A, requerimientos funcionales de Proyecto Alfa."
    }
    ```
  - **Respuesta `200 OK`**: `LayerGovernanceRule` actualizado.
  - **Errores**: `400 invalid_input`, `403 forbidden`, `401 unauthenticated`.

---

## 2. Endpoints reutilizados sin cambios de contrato

- **`DepthWiki global`** (desplegado dentro del cuadro inferior):
  - `GET /api/global-patterns?q=...` (consulta de patrones aprobados por cualquier usuario autenticado).
  - `POST /api/global-patterns/candidates` (envío de propuestas desde el selector de destino o desde el cuadro global; siempre `pending_approval`).
  - `GET /api/global-patterns/candidates` y `POST /api/global-patterns/candidates/{candidate_id}/decision` (visibles y ejecutables exclusivamente cuando `global_summary.can_review_candidates === true`, validado en servidor por `require_global_publication_approver`).
- **Capacidades vigentes del piloto (`FR-009`)**:
  - `/api/admin/assignments`, `/api/secrets`, `/api/wikis/{wiki_id}/records/{record_id}`, `/api/wikis/{wiki_id}/conflicts`, `/api/wikis/{wiki_id}/conflicts/{conflict_id}/resolve`, `/api/wikis/{wiki_id}/sources`, `/api/wikis/{wiki_id}/events`, `/api/wikis/{wiki_id}/maintenance`.

---

## 3. Contrato de interfaz y experiencia visual (`FR-001`–`FR-011`)

1. **Estética «solo cuadros»**:
   - Cada columna de agente contiene exactamente tres cuadros apilados con conectores verticales claros:
     1. Cuadro superior: nombre/identidad del agente + `Identidad + puerto` (muestra `Puerto: <N>` o `Sin puerto configurado`).
     2. Cuadro intermedio (`LLMWiki`): título `LLMWiki`, resumen de compartimentos autorizados y acceso al despliegue de empresas.
     3. Cuadro inferior de columna (`DepthWiki privado`): título `DepthWiki privado` y subtítulo `Experiencias locales`.
   - Debajo de todas las columnas se ubica un único cuadro transversal de ancho completo: `DepthWiki global` (`Patrones aprobados y generalizados; sin datos privados`), acompañado de la leyenda de frontera: `SIPI Nexus controla el registro y la aprobación; las flechas discontinuas representan transferencia autorizada.`
2. **Interacción única y determinista**:
   - Todos los cuadros desplegables son controles `<button>` accesibles con `aria-pressed` / `aria-expanded`.
   - El mapa superior permanece fijo; debajo se renderiza un único cuadro de inspección contextual (`LayerInspectorPanel`) que reemplaza por completo cualquier selección anterior.
   - Al tocar un cuadro `LLMWiki`, el panel inferior muestra primero los cuadros de cada empresa autorizada; al tocar una empresa, muestra sus registros (incluyendo estado `Conflicto pendiente` cuando `state === 'conflicted'`), enlace al detalle completo y acción para aportar a esa empresa.
   - Estados vacíos explícitos en cada nivel (`No hay empresas autorizadas`, `No hay registros en esta empresa`, `No hay experiencias privadas registradas`, `No hay patrones globales aprobados`).
3. **Idioma y seguridad de renderizado**:
   - Etiquetas, botones, estados y mensajes del mapa visual, inspector y gobierno por capa en **español profesional** (`FR-011`).
   - Todo contenido recuperado de memoria se renderiza como texto escapado en Vue (nunca `v-html`).
