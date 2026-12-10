# Modelo de datos

Se reutiliza el esquema de `backend/migrations/postgres/`. Los cambios van en una migración nueva `0008_shared_memory.sql`, solo aditiva.

## Reutilizado sin cambios

| Concepto de la spec | Tablas |
|---|---|
| Persona | `users` |
| Rol de aprobación (LLMwiki), global | `company_permission_managers` |
| Contexto que ven los agentes | `company_fragments` (un fragmento por versión vigente) |
| Acceso aprobado a empresa | `company_permissions` (`read`, `write`) |
| Conocimiento y versiones | `records`, `revisions`, `original_sources`, `source_references` |
| Estado «sin revisar» | ausencia de `verified` en `knowledge_reviews` |
| Conflictos | `edit_proposals`, `edit_conflicts`, `conflict_candidates`, `conflict_resolutions` (`administrator_id` pasa a significar «quien resolvió») |
| Envío repetido | `record_submissions` (`submission_id` = `idempotency_key`) |
| DepthWiki privada y global | `private_experiences`, `global_patterns` |

## Cambios para P1

### `company_compartments`
- Columna `receives_contributions BOOLEAN NOT NULL DEFAULT false`.
- Índice único parcial sobre `company_id` cuando es `true`: cada empresa tiene un solo destino.

### Retirada de un aporte capturado (FR-026)
Tabla `record_withdrawals`: `record_id` (PK), `withdrawn_by`, `withdrawn_at`. Un registro retirado no aparece en lecturas, búsquedas ni contexto de agentes; el historial se conserva.

## Cambios para P2

### `reusable_processes`
`id`, `title`, `body_markdown`, `origin_agent_id`, `target_wiki_id`, `target_company_id`, `proposed_by`, `proposed_at`, `status`, `decided_by`, `decided_at`, `result_record_id`.

Estados: `proposed` → `approved` | `rejected`; `approved` → `revoked`.

Reglas: decide solo un usuario activo en `company_permission_managers` (rol global); al aprobar se crea un registro en el destino; la empresa de origen no se expone en lecturas del destino; al revocar se retira ese registro.

## P3
Los grupos de contexto se calculan al consultarlos y no se persisten.

## Datos en Nexus (otro repositorio)
Credencial de agente CLI: campo nuevo `brain_username`, asignado por un administrador.

Cola de aportes pendientes: `idempotency_key`, cuerpo, `queued_at`, `expires_at` (≤ 24 h), `attempts`.
