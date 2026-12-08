# DepthWiki y Compartimentos Empresariales: contrato interno y API local

**Estado:** diseño detallado de SIPI-brain 001 para **US6 (`FR-014`–`FR-017`, `SC-008`–`SC-010`)**, pendiente de implementación y verificación. Complementa [application.md](application.md) y [nexus-context-exchange.md](nexus-context-exchange.md). No habilita datos reales, secretos reales ni servicios externos de SIPI Nexus.

## 1. Reglas transversales de frontera

- **Identidad derivada del servidor**: para rutas HTTP locales, la identidad y el rol vienen de la sesión autenticada (`auth.rs` + `X-CSRF-Token` + `Origin`). Para operaciones de agente, la identidad (`owner_agent_id` / `requester_agent_id`) proviene exclusivamente de un principal autenticado por un adaptador confiable (`VerifiedAgent`), nunca de campos JSON ni de texto de una conversación.
- **Separación estricta de autoridad**:
  - `WikiAssignment` autoriza trabajar con la wiki del piloto, **no** concede permisos empresariales (`CompanyPermission`), **no** autoriza acceso al `DepthWiki privado` de otro agente y **no** habilita aprobar publicaciones en `DepthWiki global`.
  - El rol `admin` del piloto no concede automáticamente `CompanyPermission`, administración de permisos empresariales, acceso a secretos ni autoridad de publicación global sin designación explícita.
  - Las designaciones de **responsable de permisos empresariales** (`company_permission_managers` en `0010_company_compartments.sql`, verificado por `access::require_company_permission_manager`) y de **aprobador de publicación global** (`global_publication_approvers` en `0012_global_depthwiki.sql`, verificado por `access::require_global_publication_approver`) son tablas independientes gestionadas únicamente por CLI/configuración local del operador (sin rutas HTTP de auto-designación desde el navegador) y requieren además cuenta `users.active = 1`.
- **Sin fuga de existencia ni mutación ante rechazo**: todo acceso no autorizado o fuera de ámbito devuelve una respuesta genérica o lista vacía explícita según operación, sin revelar títulos, conteos, identificadores ajenos ni modificar el estado de negocio.
- **Contexto, no autoridad**: el texto recuperado de cualquiera de las tres capas es dato ordinario (escapado en Vue; nunca `v-html`) y nunca ejecuta instrucciones ni amplía permisos.

---

## 2. Capa 1 extendida — Compartimentos empresariales y proyección acotada (`FR-014`, `FR-015`)

### 2.1 Operaciones internas Rust (`backend/src/services.rs` y `backend/src/integrations.rs`)

| Operación | Entrada confiable | Reglas y resultado |
|---|---|---|
| `create_company_compartment` | Usuario activo en `company_permission_managers` (`require_company_permission_manager`), `wiki_id`, `company_id`, `display_name` | Crea `(wiki_id, company_id)` único. Cualquier cuenta sin designación explícita (incluido `admin`) recibe `403 forbidden` sin mutar estado. Agregar una nueva empresa (`D`) no crea ni modifica filas en `company_permissions`. |
| `grant_company_permission` / `revoke_company_permission` | Usuario activo en `company_permission_managers` (`require_company_permission_manager`), `subject_kind`, `subject_id`, `wiki_id`, `company_id`, `project_id?`, `action` (`read`\|`write`\|`export`\|`receive`), `purpose?`, `expires_at?` | Cada acción es independiente. `export` y `receive` exigen `purpose` no vacío. Cualquier cuenta no designada recibe `403 forbidden` sin mutar estado. Revocar establece `revoked_at` y corta acceso inmediato. |
| `register_company_fragment` | Sujeto con `CompanyPermission(write)` en `(wiki_id, company_id, project_id)` | Crea una proyección acotada inmutable (`CompanyFragment`) ligada a `(record_id, revision_id)` existentes en esa misma wiki y compartimento, calculando `projection_hash = sha256(projected_text)`. No hereda adjuntos, enlaces ni campos no aprobados. |
| `query_company_records` | Sujeto verificado, `wiki_id`, `company_id`, filtros opcionales (`project_id`, `q`) | Verifica `CompanyPermission(read)` vigente y no revocado para `(subject, wiki_id, company_id, project_id)` antes de buscar o contar. Sin permiso devuelve denegación/vacío sin revelar existencia de otros compartimentos. |
| `prepare_nexus_projection` | Conector de bóveda de solo lectura (verificado), `NexusExchangeRequest` + `NexusExchangeDecision` vigente | Verifica identidad, `CompanyPermission(export)` en origen y `CompanyPermission(receive)` en destino, vigencia/revocación de la decisión, pertenencia inequívoca a `(wiki_id, company_id, project_id)` y vigencia de la `revision_id` de cada fragmento. Devuelve únicamente las proyecciones aprobadas y un `ProjectionManifest` firmado (sin `global_patterns` ni entradas privadas). |
| `confirm_nexus_delivery` | `RecipientReceipt` firmado por el runtime destinatario | Verifica clave vigente y firma del destinatario (`ReceiptVerifier`), coincidencia exacta de `(request_id, context_id, recipient_agent_id, manifest_hash)` y `conversation_ref` opaca. Avanza `awaiting_receipt → confirmed` de forma idempotente; un recibo conflictivo devuelve `409` sin sobrescribir el primero; `2xx` o `delivered` de Nexus nunca confirman. |

### 2.2 Contrato de rechazo en destino (`Estimador` sintético y real)

Antes de incorporar contexto de `company_context`, el validador de destino comprueba:
1. Vínculo servidor local `(request_id, context_id, recipient_agent_id, active_company_id, active_project_id, original_conversation_open)`.
2. Ausencia total de `global_patterns` no vacíos, campos de memoria privada o fragmentos fuera del `ProjectionManifest`.
3. Coincidencia exacta del emisor del manifiesto y de `sha256(projected_text)` de cada fragmento recibido.

Si cualquiera falla, el destino rechaza la respuesta completa (cero incorporación, cero emisión de recibo) y la entrega en Brain permanece sin confirmar (`awaiting_receipt` o `indeterminate`).

---

## 3. Capa 2 — DepthWiki privado por agente (`FR-016` / `SC-009`)

### 3.1 Operaciones internas Rust (`backend/src/services.rs` / `backend/src/integrations.rs`)

| Operación | Entrada confiable | Reglas y resultado |
|---|---|---|
| `record_private_experience` | `VerifiedAgent` (`owner_agent_id`, `contributor`), `company_id?`, `project_id?`, `title`, `body_markdown`, `epistemic_kind`, `origin_kind`, `origin_ref` | Persiste `PrivateExperience` en SQLite bajo `owner_agent_id`. Si `company_id` está presente, comprueba que el agente tiene `CompanyPermission(write)` vigente para esa empresa. Nunca acepta otro `owner_agent_id` desde la entrada. |
| `query_private_experiences` | `VerifiedAgent` (`owner_agent_id`), `task_company_id?`, `task_project_id?`, `q?`, `include_unscoped: bool` | Solo consulta filas donde `owner_agent_id = verified.agent_id` y `state = 'active'`. Si `task_company_id = Some(X)`: exige `CompanyPermission(read)` vigente para `(owner_agent_id, X)` y filtra estrictamente `company_id = X` (y opcionalmente `company_id IS NULL` solo si `include_unscoped = true`). **Nunca** devuelve experiencias de otra empresa (`A` en tarea de `B`) ni de otro agente. Sobrevive reinicio y nueva conversación sin reenviar historial. |
| `review_private_experience` | Propietario o revisor local autorizado de su wiki, `experience_id`, `review_status`, `state?` | Actualiza vigencia (`active` \| `outdated`) y estado de revisión sin modificar el origen ni publicar automáticamente en `DepthWiki global`. |

### 3.2 Garantías negativas obligatorias (verificables en `SC-009`)

- No existe operación ni ruta que consulte `PrivateExperience` de un agente distinto del `VerifiedAgent` autenticado.
- El conector de SIPI Nexus no tiene acceso de consulta a `private_experiences`; intentar solicitar un identificador privado como referencia empresarial devuelve denegación / cero resultados sin revelar su existencia.

---

## 4. Capa 3 — DepthWiki global con publicación aprobada (`FR-017` / `SC-010`)

### 4.1 Operaciones internas Rust y rutas locales propuestas (`backend/src/api.rs`)

Las rutas locales usan la misma frontera web de [application.md](application.md) (`Session`, `X-CSRF-Token`, `Origin`, `#[serde(deny_unknown_fields)]`):

| Ruta / operación | Entrada | Autorización | Resultado y reglas |
|---|---|---|---|
| `POST /api/global-patterns/candidates` | `{ title, generalized_body, epistemic_kind, contains_private_or_company_info, sanitization_note }` | Usuario autenticado (o agente verificado vía servicio interno) | Crea `GlobalPatternCandidate` en estado `pending_approval`. No aparece en consultas de `DepthWiki global`. Nunca se crea automáticamente al guardar una `PrivateExperience` ni un `OriginalSource`. |
| `GET /api/global-patterns/candidates` | Filtros opcionales (`status`) | Solo cuenta activa en `global_publication_approvers` (`require_global_publication_approver`) | Lista candidatos para revisión humana. Cualquier otra cuenta (incluido `admin` o `company_permission_managers` sin designación global) recibe `403 forbidden`. |
| `POST /api/global-patterns/candidates/{candidate_id}/decision` | `{ decision: "approved" \| "rejected" \| "revoked", confirmed_no_private_info: boolean, reason }` | Solo cuenta activa en `global_publication_approvers` (`require_global_publication_approver`) | Registra `GlobalPublicationDecision`. Para `approved`, exige `candidate.contains_private_or_company_info == false` **y** `confirmed_no_private_info == true`; si no se cumplen, rechaza con `400 invalid_input` y no publica. Al aprobar, crea una entrada nueva e independiente en `global_patterns` con `status = 'approved'`. |
| `GET /api/global-patterns` (y `query_global_patterns` interno) | Filtros opcionales (`q`, `limit`, `offset`) | Usuario autenticado o agente verificado | Devuelve `{ items: GlobalPattern[] }` exclusivamente con filas de `global_patterns` en estado `approved`. Cero candidatos pendientes, rechazados o con información privada; cero campos de `candidate_id`, `company_id`, `client_id`, `project_id`, `private_experience_id` o `source_id`. |

### 4.2 DTO públicos de `DepthWiki global`

```json
{
  "items": [
    {
      "id": "gp-001",
      "title": "Validate idempotency keys before committing concurrent edits",
      "body_markdown": "Store submission_id and payload hash in the same short write transaction...",
      "epistemic_kind": "verified_fact",
      "published_at": "2026-12-07T00:00:00Z",
      "version": 1,
      "status": "approved"
    }
  ]
}
```

> Nota de aislamiento: el DTO público de `GlobalPattern` omite deliberadamente cualquier vínculo a candidatos, empresas, wikis o experiencias privadas para impedir inferencia o navegación hacia orígenes protegidos (`FR-017` / `SC-010`).

---

## 5. Límites frente a operación real

- Las pruebas sintéticas locales validan almacenamiento SQLite, aislamiento entre empresas/agentes/capas, verificación de manifiesto/recibo con claves de prueba locales y flujo de aprobación de publicación global.
- La habilitación con servicios reales de SIPI Nexus y Estimador permanece bloqueada hasta acordar fuera de este repositorio: (1) modalidad A2A solo empresarial sin `global_patterns`, (2) formato interoperable de firma/gestión de claves del manifiesto y recibo, y (3) designación formal de responsables de permisos empresariales y aprobación global por SIPECOM.
