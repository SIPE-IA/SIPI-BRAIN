# Data Model

No hay tablas nuevas.

## Acceso a la consola

Archivo `console-password` en el volumen `nexus-data`: sal y hash scrypt. Nunca la contraseña.

- Mínimo 12 caracteres.
- Sin archivo, nadie puede entrar.
- Volver a ejecutar el comando la reemplaza.

## Agente registrado

El registro SQLite existente (spec 006 de Nexus). Estados: activo → revocado (sin vuelta atrás).

## Permiso

Entradas de `config/whitelist.json`; formato en [contracts/permissions-file.md](contracts/permissions-file.md).
En Brain se reflejan como filas de `company_permissions` cuyo `id` empieza por `file-`; el script solo crea,
actualiza o revoca (`revoked_at`) esas, con `expires_at` igual al de la entrada. Nunca borra filas.
