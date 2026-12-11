# Data Model

No hay tablas ni formatos nuevos. La prueba necesita estos datos, y los identificadores deben coincidir en los dos lados.

| Dato | En Nexus | En Brain |
|---|---|---|
| Persona | correo en `~/.nexus/user.json`; dominio en `NEXUS_ALLOWED_EMAIL_DOMAINS` | usuario + `person_email_assignments` |
| Agente CLI (`cli-kevin`, `cli-vanessa`) | `registry.db` (huella de la credencial) | tabla `agents` |
| Roles, propósitos, empresas y proyectos | `authority.json` | `seed-pilot` |
| Permiso de lectura | lista blanca, `access: read`, `fragment_ids` | `company_permissions`: `receive` del agente CLI y `export` del agente de la wiki origen, mismo propósito |
| Permiso de escritura | lista blanca, `access: write` | `company_permissions`: `write` del usuario; wiki receptora de la empresa |
| Contexto | no se guarda | `company_fragments` con identificadores fijos |

## Datos de prueba

| Proyecto | Kevin | Vanessa |
|---|---|---|
| Alfa (compartido) | lee y escribe | lee y escribe |
| Beta (solo Kevin) | lee | sin acceso |

Reglas: toda autorización tiene vencimiento; revocar el agente de una persona no afecta a la otra. Un aporte nuevo aparece en el bloque de su autor y entra de inmediato en el contexto del proyecto: la lectura de Alfa usa `fragment_ids: ["*"]` en la lista blanca (research.md, R7).

Sin autorización registrada, Nexus responde `pending`, no `denied`: para que el caso Beta de Vanessa sea un rechazo, su lista blanca lleva una entrada `denied`.
