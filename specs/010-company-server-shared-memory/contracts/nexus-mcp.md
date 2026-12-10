# Contrato: cambios en el MCP de Nexus

Se implementan en `sipe-sipi-nexus`. Las herramientas actuales se mantienen.

| Herramienta | Entrada | Salida |
|---|---|---|
| `memory_rules` (nueva) | ninguna | las reglas que entrega SIPI Brain (ver `contributions.md`), o `unavailable` si Brain no responde |
| `resolve_project` (nueva) | `rfd_text` | `{status, company_id, client_id, project_id}` con `status` = `resolved`, `missing_fields` o `conflicting` |
| `submit_contribution` (ampliada) | lo actual más `kind`, `title` y, al editar, `record_id`, `base_revision_id` | agrega los estados `queued` y `conflict` |
| `my_contributions` (nueva) | `project_id` | aportes propios con su estado |
| `withdraw_contribution` (nueva) | `record_id` | `{status}` |

## Persona responsable

Sale del campo `brain_username` de la credencial, nunca de la entrada. Sin él: `denied`.

## RFD

La CLI lee `docs/RFD*.md` y pasa el texto. Nexus exige líneas explícitas:

```text
company_id: <id>
client_id: <id>
project_id: <id>
```

No guarda el texto del RFD. Resolver no concede permisos.

## Cola

Si Brain no responde: `queued`, reintento automático hasta 24 h, permiso revalidado antes de cada entrega, borrado al entregar o vencer.
