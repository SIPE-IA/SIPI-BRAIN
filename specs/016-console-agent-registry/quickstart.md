# Quickstart: validación

Desde `deploy/docker`, sobre una instalación nueva (para no tocar la actual, usar otro nombre de proyecto de Compose
y puertos libres, o apagar la actual antes).

```powershell
.\setup.ps1 -LanIp <IP> -AdminEmail <tu correo>
docker compose up -d --build
docker compose exec brain sipibrain bootstrap-admin
docker compose exec console python -m monolith.infrastructure.password
```

| # | Prueba | Resultado esperado |
|---|---|---|
| 1 | Listar usuarios en Brain y agentes en la consola | Solo tu administrador; 0 agentes |
| 2 | Entrar a `https://localhost:8444` con una contraseña errónea | Rechazado |
| 3 | Entrar con la correcta y registrar un CLI | La credencial aparece una vez, con la IP del servidor, en menos de 2 minutos |
| 4 | Pedir contexto con esa credencial, sin permisos | No recibe nada |
| 5 | Cargar `examples.sql`, añadir la entrada y ejecutar `apply-permissions.ps1` | Recibe contexto |
| 6 | Quitar la entrada y ejecutar el script | Deja de recibirlo; la fila sigue en Brain como revocada |
| 7 | Revocar el agente en la consola | Su siguiente solicitud se rechaza |
| 8 | Abrir `https://<IP>:8444` desde otro equipo | No conecta |
| 9 | `docker compose down` y `up -d` | Agentes y revocaciones se conservan |
| 10 | Con dos agentes y dos personas (usuario de Brain creado y correo asociado a cada una), añadir entradas `write` con `person_emails`, ejecutar el script, guardar una nota con el primero y pedir contexto con el segundo | La nota aparece en el contexto del segundo; con un correo sin usuario asociado el script falla y no cambia nada |
