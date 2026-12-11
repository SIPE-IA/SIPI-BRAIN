# Contrato: consola

`https://localhost:8444`, solo desde el PC servidor.

## POST /api/login

Cuerpo: `{"email": "...", "password": "..."}`

| Caso | Respuesta |
|---|---|
| Correcto y el correo tiene un rol | `200 {"token": "..."}` |
| Correo o contraseña incorrectos | `401 {"detail": "invalid email or password"}` |
| Cinco fallos seguidos, durante un minuto | `429` |

En esta instalación `/dev/users` y `/dev/login` responden `404`. El resto de la API no cambia.
