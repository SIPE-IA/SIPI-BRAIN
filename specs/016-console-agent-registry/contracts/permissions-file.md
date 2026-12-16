# Contrato: archivo de permisos

`deploy/docker/config/whitelist.json`. Arranca como `{"authorizations": []}`.

Cada entrada conserva el formato actual de la lista blanca de Nexus: `authorization_id`, `role_id`,
`agent_id`, `company_id`, `client_id`, `project_id`, `purpose`, `fragment_ids`, `access` (`read` o `write`),
`decision`, `expires_at`, `revoked`, `decided_by`.

Una entrada `write` lleva además `person_emails`: las personas que pueden aportar con ese agente. Cada correo
debe estar asociado antes a un usuario en SIPI Brain.

Después de editar:

```powershell
.\apply-permissions.ps1
```

- Nexus lee el archivo en la siguiente solicitud.
- El script deja en Brain exactamente lo que dice el archivo; quitar una entrada revoca el acceso y conserva el historial.
- La empresa y el proyecto de cada entrada deben existir ya en Brain (hoy, los de `examples.sql`); si no, el script falla nombrándolos.
- Si el archivo no es válido, el script falla sin cambiar nada.
