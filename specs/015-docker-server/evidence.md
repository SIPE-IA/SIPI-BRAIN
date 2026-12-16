# Evidencia: spec 015

Ejecutado el 2026-12-11 en el PC de Kevin (Docker 29.8.0), solo con datos inventados.

## Comprobado

| Tarea | Resultado |
|---|---|
| T002 | La huella de `scripts/semantic-inference/server.py` coincide; fin de línea LF |
| T005 | La imagen de Brain compila en Linux sin cambiar código (unos 7 min) |
| T010 | `up` con imágenes construidas: 23 s; reinicio: 8 s; tras `down` y `up` siguen 4 usuarios y 10 registros |
| T012, T029 | Nexus: 311 pruebas y ruff en verde |
| T018 (parcial) | Por HTTPS: ambos agentes guardan (`accepted`) y reciben los fragmentos de Alfa; cada nota queda a nombre de su autor en la base; índice semántico 9 de 9 |
| T019 (parcial) | Codex 0.177.1 real: acepta el certificado con `CODEX_CA_CERTIFICATE`, `memory_rules` ok, aporte `accepted`, contexto `delivered` |
| T021, T022 (local) | `check-access.ps1`: 11 de 11; `cli-temp` revocado recibe 401 y los otros 200; correo sin persona rechazado; rechazo de Beta registrado |
| T023 | `pg_dump` y `pg_restore` sobre un volumen vacío: mismas cantidades y mismos hashes de contraseña. El origen fue la base del propio compose, no la instalación local |
| T027 | Las pruebas nuevas de `"*"` fallaban antes de implementar |

## Pendiente

- **T028**: `"*"` está implementado en Brain, pero sus pruebas no han terminado de correr: el sistema detuvo la suite por falta de memoria.
- **T031**: exige reconstruir las imágenes con T028 y T029. El servidor que está encendido usa las imágenes anteriores y ya lee la lista blanca con `"*"`.
- **T010**: falta entrar en `https://localhost:8443` con el usuario `admin` desde el navegador.
- **T018**: falta ver las notas en la pantalla. La búsqueda por significado no se activó: el canal privado de agentes no forma parte de este despliegue y no se puede verificar.
- **T019**: no se probaron tal cual `codex mcp add` ni la lectura de `.nexus.json`; en este PC el sandbox de Codex falló al leer archivos y los datos se pasaron en el mensaje.
- **T003, T020, T022 y T026 (equipo de Vanessa)**: sin acceso a ese equipo. No se creó la regla de firewall.
- **T026**: reiniciar el PC.
