# Evidencia: spec 016

Fecha: 2026-12-11. Solo datos sintéticos.

## Comprobado

| Qué | Cómo | Resultado |
|---|---|---|
| Inicio de sesión de la consola (T007-T010, T018) | 7 pruebas nuevas en `apps/monolith/tests/test_console.py` en el repositorio de Nexus; fallaban antes del código (error de importación) | Pasan |
| Nexus completo | `uv run pytest -q` en `sipe-sipi-nexus` | 319 pasan, 0 fallan |
| Entrada de lista blanca con `person_emails` (T014) | prueba nueva en `test_whitelist.py` | Se acepta; ya ocurría, no hubo cambio de código |
| Imagen de la consola (T011) | `docker build` y arranque de la consola con la plantilla de roles | Encuentra su pantalla; login 200, contraseña errónea y correo sin rol 401 idéntico, sin contraseña guardada 401, `/dev/*` 404, alta 201 con la dirección de red, baja 200, nombre de host ajeno 400 |
| Ejemplos sin personas (T005) | `examples.sql` dos veces sobre una base aparte con `seed-pilot` | 3 fragmentos (no se duplican), sin usuarios ni agentes nuevos |
| Permisos (T015) | `apply-permissions.sql` sobre esa base | Un correo sin usuario aborta sin cambios; con el usuario crea 5 filas (receive, export, write, read, lectura del administrador); repetir no cambia nada; un archivo vacío revoca las 5 y las conserva |
| Compose (T004) | `docker compose config -q` | Válido |
| Nombres de personas (T006) | `git grep kevin\|vanessa -- deploy` | 0 coincidencias (queda el nombre del archivo `guia-vanessa.md` en un enlace) |

## No comprobado

- `setup.ps1` y `apply-permissions.ps1`: el entorno no permitió ejecutar PowerShell. Solo se probó el SQL.
- La pantalla de inicio de sesión en un navegador (solo `node --check`).
- El servicio `console` con el proxy (`https://localhost:8444`), la inaccesibilidad desde otro equipo (SC-004) y el reinicio (T017, T019): requieren reconstruir la instalación en marcha y se esperan a la autorización de la persona usuaria.
- La prueba de dos personas con aportes (escenario 10) y el tiempo de 2 minutos (SC-002).
- `make test` de SIPI Brain (T022): esta feature no cambia Rust ni el frontend.
