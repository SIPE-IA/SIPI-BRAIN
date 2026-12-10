# Despliegue en un servidor interno

Instala SIPI Brain y un proxy HTTPS como servicios de Windows. Solo el puerto 443 queda visible en la red.

> SIPECOM autorizó el 2026-12-10 usar datos reales de clientes en demostraciones. Nunca se guardan secretos ni credenciales.

## Requisitos

| Requisito | Detalle |
|---|---|
| Windows Server, consola de administrador | |
| [PostgreSQL 18.7](https://get.enterprisedb.com/postgresql/postgresql-18.7-3-windows-x64.exe) | solo si el servidor no lo tiene; SHA-256 `9ee23b8c189ea41d04c7b65d71cdaead1ed09255ebf038cc6b36e0d1d40b5980` |
| Paquete de `pgvector` 0.8.7 | solo si el servidor no lo tiene; se genera como se indica abajo |
| Nombre DNS interno | por ejemplo `brain.empresa.local` |
| Certificado y clave en formato PEM | emitidos para ese nombre por la empresa |
| [Caddy 2.11.9](https://github.com/caddyserver/caddy/releases/download/v2.11.9/caddy_2.11.9_windows_amd64.zip) | SHA-256 `ad93112d335ee687100c4c9f11bced16ca590377976b7fe7883882b9e797e472` |
| [WinSW 2.14.2](https://github.com/winsw/winsw/releases/download/v2.14.2/WinSW-x64.exe) | SHA-256 `77bc980a0ad882ada588d7682ad4281fcdf4a540e6dd599e35d3a28d1f622448` |

El instalador no descarga nada y rechaza archivos que no coincidan con esos hashes.

## Preparar el paquete de pgvector

En un equipo que ya tenga `pgvector` 0.8.7 compilado:

```powershell
.\deploy\package-pgvector.ps1
```

Genera `pgvector-0.8.7-pg18-x64.zip`. Copiarlo al servidor, que así no necesita Visual Studio.

## Instalar o actualizar

```powershell
cargo build --release --locked --manifest-path backend/Cargo.toml
npm --prefix frontend ci
npm --prefix frontend run build

.\deploy\install.ps1 -HostName brain.empresa.local `
  -CertificatePath C:\certs\brain.crt -KeyPath C:\certs\brain.key `
  -CaddyZip C:\downloads\caddy_2.11.9_windows_amd64.zip `
  -WinSWExe C:\downloads\WinSW-x64.exe `
  -PostgresInstaller C:\downloads\postgresql-18.7-3-windows-x64.exe `
  -PgVectorZip C:\downloads\pgvector-0.8.7-pg18-x64.zip
```

Los dos últimos parámetros se pueden omitir si PostgreSQL y `pgvector` ya están instalados. Cuando el instalador pone PostgreSQL, pide elegir la contraseña de `postgres` y lo deja escuchando solo en el propio servidor.

El instalador pide la contraseña de `postgres`, genera contraseñas propias para sus dos roles, respalda la base si ya tiene datos y, si no existe ningún administrador, pide crear el primero. Se puede ejecutar de nuevo para actualizar.

Para conectar SIPI Nexus, añadir `-NexusExchangeConfig <ruta.json>`.

Si el firewall de Windows bloquea el acceso, permitir solo el puerto 443:

```powershell
New-NetFirewallRule -DisplayName 'SIPI Brain HTTPS' -Direction Inbound -Protocol TCP -LocalPort 443 -Action Allow
```

## Clasificación por sector (opcional)

Claude deduce el rubro de cada empresa y todos sus registros quedan en ese sector. **El nombre de la empresa y los títulos y textos de sus registros se envían a Anthropic.**

1. Instalar el CLI de Claude e iniciar sesión con la misma cuenta del sistema que ejecuta SIPI Brain.
2. Definir en el servicio la variable `SIPIBRAIN_SECTOR_MODEL=haiku` y reiniciarlo.

`SIPIBRAIN_CLAUDE_BIN` es opcional: ruta del CLI si no está en el `PATH`. Sin `SIPIBRAIN_SECTOR_MODEL` no se envía nada y los registros quedan pendientes.

Para medir un modelo: `python scripts/evaluate_sectors.py <modelo>`.

## Crear más usuarios

La contraseña se pide de forma interactiva. `SIPIBRAIN_DATABASE_URL` está en `C:\ProgramData\SIPIBrain\app\sipibrain-service.xml`, legible solo por administradores y la cuenta del servicio.

```powershell
$env:SIPIBRAIN_DATABASE_URL = '<valor del archivo>'
& C:\ProgramData\SIPIBrain\app\sipibrain.exe create-user --username <nombre>
Remove-Item Env:SIPIBRAIN_DATABASE_URL
```

## Restaurar un respaldo

Los respaldos quedan en `C:\ProgramData\SIPIBrain\backups`.

```powershell
Stop-Service SIPIBrainProxy, SIPIBrain
& 'C:\Program Files\PostgreSQL\18\bin\pg_restore.exe' -h 127.0.0.1 -U postgres --clean --if-exists -d sipibrain <archivo.dump>
Start-Service SIPIBrain, SIPIBrainProxy
```

## Desinstalar (conserva la base de datos)

```powershell
Stop-Service SIPIBrainProxy, SIPIBrain
& C:\ProgramData\SIPIBrain\proxy\caddy-service.exe uninstall
& C:\ProgramData\SIPIBrain\app\sipibrain-service.exe uninstall
```

## Registros

`C:\ProgramData\SIPIBrain\logs`
