# Contrato: despliegue en el servidor

## Red

| Componente | Escucha | Visible en la red |
|---|---|---|
| Caddy | `:443` | Sí |
| SIPI Brain | `127.0.0.1:8080` | No |
| PostgreSQL | `127.0.0.1:5432` | No |
| SIPI Nexus | local, publicado por Caddy | Solo su MCP y A2A |

El proxy responde `404` a `/api/nexus-exchange/*` y `/api/agent-memory/*`.

## Instalador

`deploy/install.ps1`, ejecutado como administrador. Repetible: sirve para instalar y actualizar.

Entrada: nombre DNS, rutas del certificado y la clave. La contraseña de base de datos se pide de forma interactiva. Opcionales, para un servidor sin base de datos: `-PostgresInstaller` (PostgreSQL 18.7, SHA-256 fijado) y `-PgVectorZip` (generado con `deploy/package-pgvector.ps1`).

Pasos: instalar PostgreSQL 18 y `pgvector` 0.8.7 si faltan y se entregaron esos archivos (PostgreSQL queda escuchando solo en `localhost`) → comprobar ambos → crear rol y base si faltan → respaldar si ya hay datos → migrar → copiar binario y web → registrar servicios → verificar salud.

Ante un fallo se detiene sin borrar datos. Los secretos quedan en archivos legibles solo por la cuenta del servicio y administradores.

## Variables

| Variable | Valor |
|---|---|
| `SIPIBRAIN_DATABASE_URL` | secreto |
| `SIPIBRAIN_ORIGIN` | `https://<nombre DNS>` |
| `SIPIBRAIN_NEXUS_EXCHANGE_CONFIG` | ruta local |
