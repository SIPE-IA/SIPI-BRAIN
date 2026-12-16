# Tasks: Alta de agentes desde la consola en la instalación Docker

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Repositorios**: NEXUS = `C:\Users\kfernandez\projects\sipe-sipi-nexus` · BRAIN = este repositorio. Las rutas son relativas al repositorio indicado.

**Pruebas**: automatizadas para el inicio de sesión (seguridad); el resto se valida con [quickstart.md](quickstart.md).

## Phase 1: Setup

- [X] T001 En NEXUS revisar `git status`: hay cambios sin commit en `dev/ftr-access-hardening`. No mezclarlos: pedir a la persona usuaria que autorice guardarlos antes de editar, y trabajar en una rama nueva `016-console-agent-registry`
- [X] T002 [P] En BRAIN añadir `/deploy/docker/config/` a `.gitignore` y `deploy/docker/config` a `.dockerignore`

## Phase 2: Foundational

- [ ] T003 En BRAIN ampliar `deploy/docker/setup.ps1` con los parámetros `-AdminEmail` y `-EmailDomains` (lista de dominios de correo permitidos para las personas; por defecto, el del administrador). `-AdminEmail` es obligatorio solo si `config/authority.json` no existe, para que `.\setup.ps1 -LanIp <IP>` siga sirviendo al cambiar la IP. Genera, solo si no existen, `deploy/docker/config/authority.json` a partir de la plantilla nueva y versionada `deploy/docker/authority.template.json` (copia de `test-data/authority.json` con el marcador `{{ADMIN_EMAIL}}` en lugar de los correos de ejemplo, sin nombres de personas), sustituyéndolo en los cuatro roles `agent`, `private`, `global` y `company` de `company-a` y `deploy/docker/config/whitelist.json` con `{"authorizations": []}`. Escribir en UTF-8 sin BOM *(escrito; no se pudo ejecutar PowerShell aquí: falta probarlo en T017)*
- [X] T004 En BRAIN, en `deploy/docker/compose.yaml`, montar `./config:/config:ro` en `nexus` en lugar de `./test-data`, quitar el montaje de `register_agent.py` y poner en `NEXUS_ALLOWED_EMAIL_DOMAINS` los dominios de `-EmailDomains` (variable que `setup.ps1` escribe en `.env`)

## Phase 3: User Story 1 - Instalación vacía (P1)

**Goal**: la instalación arranca sin personas, agentes ni permisos.

**Independent Test**: instalar desde cero y comprobar que solo existe el administrador creado a mano (escenario 1 de quickstart).

- [X] T005 [US1] En BRAIN crear `deploy/docker/examples.sql` a partir de `seed.sql`, conservando solo empresa, compartimento (`receives_contributions = true`), registros, revisiones, fuentes, fragmentos y trabajos de indexado inventados en el wiki `pilot-insight`. Sin usuarios, agentes, correos ni `company_permissions`. Requiere `sipibrain seed-pilot --synthetic` y un administrador cualquiera como autor (`role = 'admin'`, no un nombre fijo). Repetible sin duplicar. Es la única forma de tener una empresa y proyectos en esta versión
- [X] T006 [US1] En BRAIN borrar `deploy/docker/seed.sql`, `deploy/docker/register_agent.py` y `deploy/docker/test-data/`, y comprobar con `git grep -iE "kevin|vanessa" -- deploy/` que no queda ningún nombre fuera de la documentación

## Phase 4: User Story 2 - Registrar un agente desde la consola (P1)

**Goal**: entrar a `https://localhost:8444` con correo y contraseña, registrar un CLI y que pueda leer cuando tenga permiso.

**Independent Test**: escenarios 2 a 6 y 8 de quickstart.

### Inicio de sesión (NEXUS)

- [X] T007 [US2] En NEXUS escribir en `apps/monolith/tests/test_console.py` pruebas que fallen para `POST /api/login` según `contracts/console.md`: correcto devuelve `200` y un token que `/api/me` acepta; contraseña o correo erróneos devuelven `401` con `invalid email or password`; sin archivo de contraseña nadie entra; tras cinco fallos seguidos devuelve `429` durante un minuto; sin `NEXUS_ENV=local`, `/dev/users` y `/dev/login` devuelven `404`; un correo sin rol con la contraseña correcta devuelve `401`
- [X] T008 [US2] En NEXUS crear `apps/monolith/src/monolith/infrastructure/password.py`: `set_password(path, password)` exige mínimo 12 caracteres y guarda sal aleatoria y hash `hashlib.scrypt`, nunca la contraseña; `verify_password(path, password)` compara con `hmac.compare_digest` y devuelve falso si el archivo falta o está dañado. `python -m monolith.infrastructure.password` la pide dos veces con `getpass` y escribe `console-password` en `DATA_DIR`
- [X] T009 [US2] En NEXUS, en `apps/monolith/src/monolith/infrastructure/auth.py` y `server.py`: sin `NEXUS_OIDC_ISSUER` y sin `NEXUS_ENV=local`, firmar sesiones con el emisor en memoria existente solo después de verificar la contraseña en `POST /api/login`, y bloquear un minuto tras cinco fallos seguidos. Solo entran correos que tengan un rol en `authority.json`, y la contraseña es la misma para todos ellos; un correo sin rol recibe el mismo `401` que una contraseña errónea. No registrar la contraseña en ningún log. Las pruebas de T007 y las existentes deben pasar
- [ ] T010 [US2] En NEXUS, en `apps/monolith-web/src/index.html` y `app.js`, mostrar campos «Correo» y «Contraseña» (`type="password"`) cuando no hay acceso de prueba, con etiquetas asociadas; enviar a `/api/login`, vaciar la contraseña tras enviarla y mostrar el error. El acceso de prueba y el token corporativo siguen funcionando *(sintaxis comprobada; falta verlo en el navegador en T017)*

### Consola en Docker

- [X] T011 [US2] En NEXUS reemplazar `apps/monolith/Dockerfile` (hoy un esqueleto): base `python:3.13-slim`, contexto la raíz del repositorio; instalar `packages/nexus-registry`, `packages/nexus-mcp` y `apps/agents/sipi-nexus`; copiar `apps/monolith` y `apps/monolith-web` a `/app/apps/` e instalar la consola con `pip install -e` (la pantalla se busca en `../monolith-web/src` relativo al código); `CMD ["python", "-m", "monolith.infrastructure.server"]`
- [ ] T012 [US2] En BRAIN añadir a `deploy/docker/compose.yaml` el servicio `console` (`build.context: ${SIPI_NEXUS_DIR}`, `dockerfile: apps/monolith/Dockerfile`, `network_mode: "service:proxy"`, `restart: unless-stopped`, volúmenes `nexus-data:/data` y `./config:/config:ro`, `DATA_DIR=/data`, `NEXUS_AUTHORITY_FILE=/config/authority.json`, `NEXUS_PUBLIC_URL=https://${SIPI_LAN_IP}:9443`) y publicar en `proxy` el puerto `127.0.0.1:8444:8444` *(configuración válida; falta levantarlo con el proxy en T017)*
- [ ] T013 [P] [US2] En BRAIN añadir a `deploy/docker/Caddyfile` el sitio `https://localhost:8444` con `tls internal` y `reverse_proxy 127.0.0.1:8200`; no exponerlo en la dirección de red *(falta probarlo en T017)*

### Permisos

- [X] T014 [US2] En NEXUS añadir una prueba en `apps/agents/sipi-nexus/tests/` que fije que una entrada de la lista blanca con el campo extra `person_emails` se acepta (hoy `_authorization` en `src/nexus/infrastructure/sources.py` ya ignora campos desconocidos; no se cambia código)
- [X] T015 [US2] En BRAIN crear `deploy/docker/apply-permissions.sql`: recibe el archivo completo como variable de `psql` (`:'doc'::jsonb`, sin concatenar texto) y en una sola transacción marca como revocadas (`revoked_at`, nunca `DELETE`, igual que hace Brain en `services.rs`) las filas vigentes de `company_permissions` cuyo `id` empieza por `file-` y que ya no están en el archivo, y crea o actualiza las de las entradas con `decision = 'approved'`, sin revocar y sin vencer: por cada `read`, el agente en `agents` y permiso `receive` (proyecto y propósito) más `export` para el agente del wiki `pilot-insight`; por cada `write`, para cada correo de `person_emails`, `wiki_assignments` y permiso `write` y `read` del usuario asociado en `person_email_assignments`. `expires_at` de cada fila sale del vencimiento de la entrada del archivo (en segundos Unix). Si una entrada nombra una empresa o un proyecto que no existe en Brain, o un correo sin usuario asociado, aborta todo con un mensaje que lo nombre. El administrador recibe `read`. Columnas y valores como en el `seed.sql` anterior (`git show cdfed55:deploy/docker/seed.sql`)
- [ ] T016 [US2] En BRAIN crear `deploy/docker/apply-permissions.ps1`: valida que `config/whitelist.json` sea JSON, lo pasa a `apply-permissions.sql` dentro del contenedor `postgres`, y sale con error sin cambiar nada si algo falla *(escrito; PowerShell no se pudo ejecutar aquí; el SQL sí se probó)*
- [ ] T017 [US2] Validar en el PC los escenarios 1 a 6, 8 y 10 de `quickstart.md`, y cronometrar el escenario 3 (SC-002: menos de 2 minutos). Antes de apagar o reemplazar la instalación `sipi` que esté corriendo, pedir autorización; nunca usar `down -v`. Las contraseñas las teclea la persona usuaria

## Phase 5: User Story 3 - Revocar un agente (P2)

**Goal**: revocar desde la consola corta el acceso.

**Independent Test**: escenario 7 de quickstart. La función ya existe (spec 006); solo se verifica en esta instalación.

- [X] T018 [US3] En NEXUS añadir en `apps/monolith/tests/test_console.py` una prueba: con sesión iniciada por contraseña, registrar, revocar y comprobar que la lista lo muestra revocado y no devuelve credenciales
- [ ] T019 [US3] Validar en Docker los escenarios 7 y 9 de `quickstart.md`: la siguiente solicitud del agente revocado se rechaza, y agentes y revocaciones sobreviven a `docker compose down` y `up -d`

## Phase 6: Polish

- [X] T020 [P] En BRAIN reescribir `deploy/docker/README.md`: instalar con `-AdminEmail`, crear administrador y contraseña de la consola, registrar y revocar desde `https://localhost:8444`, añadir y quitar permisos con un ejemplo completo de entrada (según `contracts/permissions-file.md`) y `apply-permissions.ps1`, cargar `examples.sql`, cómo exportar el certificado del proxy y entregarlo a cada persona (sin él su CLI no conecta), que los permisos solo se pueden dar sobre las empresas de `examples.sql`, y qué hacer al actualizar una instalación de la spec 015 (volver a añadir los permisos)
- [X] T021 [P] En BRAIN actualizar `specs/015-docker-server/guia-vanessa.md` para que la credencial venga de la consola, sin nombres de personas, y añadir la fila 016 en `specs/README.md`
- [ ] T022 Ejecutar `make test` en BRAIN y las pruebas de NEXUS, y anotar resultados y lo no comprobado en `specs/016-console-agent-registry/evidence.md`

## Dependencies

```text
T001, T002 → T003 → T004 → US1 (T005 → T006)
T001 → T007 → T008 → T009 → T010 → T011 → T012 (+ T013)
T014 → T015 → T016
US1 + todo lo anterior → T017 → US3 (T018, T019) → Polish
```

## Parallel

- T002 con T001.
- T013 con T012.
- T020 con T021.

## Implementation Strategy

MVP: US1 y US2 juntas; una instalación vacía sin consola no sirve. US3 solo añade verificación.
