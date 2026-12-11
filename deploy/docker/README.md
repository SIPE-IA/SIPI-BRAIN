# SIPI en Docker

Proxy HTTPS, SIPI Nexus, SIPI Brain y PostgreSQL en un solo PC. **Solo datos inventados.**

| Entrada | Quién | Qué sirve |
|---|---|---|
| `https://<IP>:9443/mcp` | los CLIs, desde la red o VPN | Nexus |
| `https://localhost:8443` | solo este PC | pantalla de SIPI Brain |

Nada más queda publicado. Nada se envía a Anthropic: no se definen `SIPIBRAIN_SECTOR_MODEL` ni `SIPIBRAIN_RELATION_MODEL`.

## Requisitos

- Docker Desktop, con la opción de iniciar al encender el PC.
- Los repositorios `LLMwiki` y `sipe-sipi-nexus`. Si Nexus no está junto a `projects/`, pasa `-NexusDir` a `setup.ps1`.

## Instalar

Comandos en PowerShell desde `deploy/docker`. La primera construcción tarda varios minutos y descarga el modelo de búsqueda.

```powershell
.\setup.ps1 -LanIp <IP de este PC>
docker compose up -d --build
docker compose exec brain sipibrain bootstrap-admin      # usuario: admin
```

Abre el firewall, en una consola de **administrador**:

```powershell
New-NetFirewallRule -DisplayName "SIPI Nexus" -Direction Inbound -LocalPort 9443 -Protocol TCP -Action Allow
```

## Dar de alta a las dos personas de la prueba

```powershell
docker compose exec brain sipibrain seed-pilot --synthetic
docker compose exec brain sipibrain create-user --username kevin
docker compose exec brain sipibrain create-user --username vanessa
docker compose cp seed.sql postgres:/tmp/seed.sql
docker compose exec postgres psql -q -U postgres -d sipibrain -f /tmp/seed.sql
docker compose exec nexus python /tools/register_agent.py cli-kevin      # imprime la credencial una sola vez
docker compose exec nexus python /tools/register_agent.py cli-vanessa
docker compose cp proxy:/data/caddy/pki/authorities/local/root.crt secrets/sipi-ca.crt
```

Entrega a cada persona, por un canal privado, la IP, `sipi-ca.crt`, su credencial y la [guía](../../specs/015-docker-server/guia-vanessa.md).

Para quitar el acceso a una: `docker compose exec nexus python /tools/register_agent.py cli-vanessa --revoke`.

Los permisos están en `test-data/whitelist.json` (Nexus) y `seed.sql` (Brain) y **vencen**: en Nexus el 2027-01-10, en Brain 30 días después de cargar `seed.sql`.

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

## Límites

- Si el PC se apaga o se suspende, el servicio no está disponible.
- La búsqueda por significado indexa, pero **no está activada**: activarla exige verificar también el canal privado de agentes, que no forma parte de este despliegue.
- El certificado es propio; cada equipo debe recibir `sipi-ca.crt`.
