# SIPI en Docker

Proxy HTTPS, SIPI Nexus, SIPI Brain y PostgreSQL en un solo PC. **Solo datos inventados.**

| Entrada | Quién | Qué sirve |
|---|---|---|
| `https://<IP>:9443/mcp` | los CLIs, desde la red o VPN | Nexus |
| `https://localhost:8443` | solo este PC | pantalla de SIPI Brain |
| `https://localhost:8444` | solo este PC | consola donde se registran y revocan los agentes |

Nada más queda publicado. Nada se envía a Anthropic: no se definen `SIPIBRAIN_SECTOR_MODEL` ni `SIPIBRAIN_RELATION_MODEL`.

## Requisitos

- Docker Desktop, con la opción de iniciar al encender el PC.
- Los repositorios `LLMwiki` y `sipe-sipi-nexus`. Si Nexus no está junto a `projects/`, pasa `-NexusDir` a `setup.ps1`.

## Instalar

Comandos en PowerShell desde `deploy/docker`. La primera construcción tarda varios minutos y descarga el modelo de búsqueda. La instalación nace **vacía**: sin personas, agentes ni permisos.

```powershell
.\setup.ps1 -LanIp <IP de este PC> -AdminEmail <tu correo> -EmailDomains <dominio[,dominio]>
docker compose up -d --build
docker compose exec brain sipibrain bootstrap-admin                   # administrador de SIPI Brain
docker compose exec console python -m monolith.infrastructure.password # contraseña de la consola (mínimo 12 caracteres)
```

`-EmailDomains` son los dominios de correo de las personas que aportarán (por defecto, el tuyo). `-AdminEmail` solo se pide la primera vez.

Abre el firewall, en una consola de **administrador**:

```powershell
New-NetFirewallRule -DisplayName "SIPI Nexus" -Direction Inbound -LocalPort 9443 -Protocol TCP -Action Allow
```

## Registrar a una persona

1. **Agente.** Entra en `https://localhost:8444` con tu correo (`-AdminEmail`) y la contraseña de la consola. Registra un agente de tipo *CLI de usuario* y copia la credencial: se muestra **una sola vez**. Para quitar el acceso, pulsa *Revocar* en la misma lista.
2. **Certificado.** El proxy usa un certificado propio. Expórtalo y entrégalo a la persona:
   ```powershell
   docker compose cp proxy:/data/caddy/pki/authorities/local/root.crt secrets\sipi-ca.crt
   ```
3. **Entrega**, por un canal privado: la IP, `sipi-ca.crt`, la credencial y la [guía](../../specs/015-docker-server/guia-vanessa.md).

Registrar un agente **no le da acceso a nada**. Los permisos se dan en el paso siguiente.

## Dar y quitar permisos

Los permisos viven en `config\whitelist.json`, que empieza vacío. Solo se pueden dar sobre empresas y proyectos que ya existen en SIPI Brain; hoy, los del contenido de ejemplo:

```powershell
docker compose exec brain sipibrain seed-pilot --synthetic
docker compose cp examples.sql postgres:/tmp/examples.sql
docker compose exec postgres psql -q -U postgres -d sipibrain -f /tmp/examples.sql
```

Cada persona que aporte necesita además un usuario en SIPI Brain (`docker compose exec brain sipibrain create-user --username <nombre>`) con su correo asociado en la pantalla de SIPI Brain. Después añade una entrada por agente y acceso a `config\whitelist.json`. Ejemplo (`read` para leer, y otra con `"access": "write"` y `"person_emails"` para aportar); `decided_by` es el correo de `-AdminEmail` y `expires_at` es obligatorio en la práctica: elige una fecha:

```json
{
  "authorizations": [
    {"authorization_id": "uno-lee-alfa", "role_id": "role-a", "agent_id": "<id del agente>",
     "company_id": "company-a", "client_id": "pilot-client-alfa", "project_id": "pilot-project-alfa",
     "purpose": "estimate", "fragment_ids": ["*"], "access": "read", "decision": "approved",
     "expires_at": "2027-06-30T00:00:00+00:00", "revoked": false, "decided_by": "<tu correo>"},
    {"authorization_id": "uno-escribe-alfa", "role_id": "role-a", "agent_id": "<id del agente>",
     "company_id": "company-a", "client_id": "pilot-client-alfa", "project_id": "pilot-project-alfa",
     "purpose": "estimate", "fragment_ids": [], "access": "write", "decision": "approved",
     "expires_at": "2027-06-30T00:00:00+00:00", "revoked": false, "decided_by": "<tu correo>",
     "person_emails": ["<correo de la persona>"]}
  ]
}
```

Guarda y ejecuta, **cada vez que cambies el archivo**:

```powershell
.\apply-permissions.ps1
```

Nexus lee el archivo en la siguiente solicitud; el script pone también al día SIPI Brain. Quitar una entrada revoca el acceso y conserva el historial. Si algo no cuadra (empresa o proyecto inexistente, correo sin usuario), el script lo dice y no cambia nada.

## Comprobar

```powershell
.\check-access.ps1 -Ip <IP> -Ca secrets\sipi-ca.crt -Token <una credencial>
```

## Uso diario

| Tarea | Comando |
|---|---|
| Estado | `docker compose ps` |
| Registros | `docker compose logs -f nexus brain` |
| Apagar (conserva los datos) | `docker compose down` |
| Encender | `docker compose up -d` |
| Actualizar | actualizar ambos repositorios y `docker compose up -d --build` |
| Cambió la IP del PC | `.\setup.ps1 -LanIp <nueva>` y `docker compose up -d --force-recreate` |

`docker compose down -v` **borra todos los datos**.

Si al encender aparece `port is already allocated`, otro programa usa el 9443 o el 8443: `Get-NetTCPConnection -LocalPort 9443,8443` muestra cuál.

## Respaldar

```powershell
docker compose exec postgres pg_dump -U postgres -Fc -f /tmp/sipibrain.dump sipibrain
docker compose cp postgres:/tmp/sipibrain.dump .\respaldo\sipibrain.dump
docker compose cp nexus:/data .\respaldo\nexus
```

Guarda también `.env` y `secrets/`. Esa carpeta de respaldo tiene claves: no la subas a git.

## Traer los datos de otra instalación

Solo datos inventados. Se restaura sobre una base **vacía**: si este Docker ya tiene datos que quieras conservar, respáldalos antes, porque el primer comando los borra.

```powershell
docker compose down -v
docker compose up -d --wait postgres
docker compose cp C:\ruta\origen.dump postgres:/tmp/origen.dump      # creado con pg_dump -Fc
docker compose exec postgres pg_restore -U postgres --no-owner --no-comments --role=sipibrain_migrator -d sipibrain /tmp/origen.dump
docker compose up -d
```

Las personas entran con las mismas contraseñas. `down -v` también borra los agentes de Nexus y el certificado: hay que volver a registrar los agentes y entregar el certificado nuevo.

## Actualizar una instalación de la spec 015

Los usuarios, agentes y datos se conservan. `config\whitelist.json` nace vacío: vuelve a añadir los permisos. Ejecuta `.\setup.ps1 -LanIp <IP> -AdminEmail <tu correo> -EmailDomains <dominios>`, `docker compose up -d --build` y crea la contraseña de la consola.

## Límites

- Si el PC se apaga o se suspende, el servicio no está disponible.
- La búsqueda por significado indexa, pero **no está activada**: activarla exige verificar también el canal privado de agentes, que no forma parte de este despliegue.
- El certificado es propio; cada equipo debe recibir `sipi-ca.crt`.
