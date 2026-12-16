# Implementation Plan: Alta de agentes desde la consola en la instalación Docker

**Branch**: `016-console-agent-registry` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)

## Summary

Añadir la consola de SIPI Nexus como quinto contenedor, detrás del proxy y publicada solo en
`https://localhost:8444`. La consola gana un inicio de sesión con correo y contraseña. La instalación deja
de traer personas y agentes: `setup.ps1` genera la configuración de roles con el correo de quien instala y
un archivo de permisos vacío. Un script aplica ese archivo también en SIPI Brain.

## Technical Context

**Language/Version**: Python 3.13 (consola y Nexus), PowerShell y SQL (instalación). SIPI Brain (Rust) no cambia.

**Primary Dependencies**: las ya instaladas (FastAPI, PyJWT, Caddy 2). La contraseña usa `hashlib.scrypt` de la biblioteca estándar.

**Storage**: registro de agentes SQLite en el volumen `nexus-data` (compartido por Nexus y la consola); hash de la contraseña en el mismo volumen; permisos en `deploy/docker/config/whitelist.json` y en PostgreSQL.

**Testing**: pytest (`apps/monolith/tests/`); guion manual de [quickstart.md](quickstart.md).

**Target Platform**: Docker Desktop en Windows 11.

**Constraints**: consola solo desde el PC servidor; ningún secreto en archivos versionados; no relajar la escucha en loopback.

**Scale/Scope**: una persona administradora, decenas de agentes.

## Constitution Check

| Principio | Cumple | Cómo |
|---|---|---|
| Simplicidad y alcance aprobado | Sí | Reutiliza la consola de la spec 006; no hay pantalla de permisos. |
| Aislamiento e intercambio mediado | Sí | Registrar no concede acceso; los permisos siguen siendo por empresa, proyecto y propósito. |
| Trazabilidad verificable | Sí | Altas y revocaciones ya quedan auditadas con el correo. |
| Contexto, no autoridad | Sí | Sin cambios. |
| Datos mínimos y secretos protegidos | Sí | Contraseña solo como hash scrypt; credencial mostrada una vez. |

Revisado después del diseño: sin violaciones.

## Project Structure

```text
# Repositorio sipe-sipi-nexus
apps/monolith/Dockerfile                          # hoy es un esqueleto: instalar y arrancar la consola
apps/monolith/src/monolith/infrastructure/
├── auth.py                                       # sesión por contraseña
├── password.py                                   # nuevo: fijar y verificar la contraseña
└── server.py                                     # POST /api/login
apps/monolith-web/src/{index.html,app.js}         # formulario correo + contraseña
apps/monolith/tests/test_console.py

# Repositorio SIPI Brain
deploy/docker/
├── compose.yaml          # servicio console; montar ./config
├── Caddyfile             # https://localhost:8444
├── authority.template.json # nuevo: roles con marcador {{ADMIN_EMAIL}}
├── setup.ps1             # -AdminEmail; genera config/authority.json y config/whitelist.json vacío
├── apply-permissions.ps1 # nuevo: lleva el archivo de permisos a Brain
├── apply-permissions.sql # nuevo (revoca, no borra)
├── examples.sql          # reemplaza seed.sql: empresa y proyectos inventados, sin personas ni agentes
├── check-access.ps1      # sin cambios
└── README.md
# Se eliminan: register_agent.py, seed.sql, test-data/
.gitignore                # /deploy/docker/config/
```

## Orden

1. Consola: inicio de sesión con contraseña, con pruebas.
2. Consola en Docker (imagen, compose, proxy).
3. Instalación vacía: `setup.ps1`, configuración generada, retirar datos precargados.
4. Permisos: `apply-permissions` y datos de ejemplo.
5. Guías y verificación de punta a punta.

## Riesgos

- SIPI Brain no tiene pantalla ni orden para conceder permisos a agentes: por eso hace falta el script.
- Sin pantalla para crear empresas, los permisos solo cubren las de `examples.sql`.
- El repositorio de Nexus tiene cambios sin commit; conviene guardarlos antes de implementar.
