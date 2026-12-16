# Tasks: SIPI en Docker, probado con dos Codex

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/network.md](./contracts/network.md), [quickstart.md](./quickstart.md)

**Repositorios**

- `BRAIN` = `C:\Users\kfernandez\projects\experimentos\LLMwiki`, rama `015-docker-server`. Las rutas sin prefijo son de aquí.
- `NEXUS` = `C:\Users\kfernandez\projects\sipe-sipi-nexus`. Los commits van solo en una rama `dev/ftr-*`. Hay cambios sin commit en `dev/ftr-access-hardening`: no descartarlos ni mezclarlos.

**Reglas**: solo datos sintéticos; no definir `SIPIBRAIN_SECTOR_MODEL` ni `SIPIBRAIN_RELATION_MODEL`; ningún secreto en git ni en imágenes.

**Pruebas**: solo para los cambios de código en Nexus y en Brain (primero en rojo). El despliegue se valida con `quickstart.md`.

## Phase 1: Setup

- [X] T001 Crear `deploy/docker/` y agregar `deploy/docker/secrets/` y `deploy/docker/.env` a `.gitignore`
- [X] T002 [P] Crear `.gitattributes` con `scripts/semantic-inference/* text eol=lf` (Brain verifica `server.py` por huella, `PINNED_WORKER_DIGEST` en `backend/src/semantic_index.rs`) y comprobar que la huella del archivo del árbol coincide

## Phase 2: Foundational (bloquea todas las historias, salvo T003)

- [ ] T003 Comprobar la red antes de construir nada: pedir a Vanessa `ping <IP del PC>`; abrir el puerto con `New-NetFirewallRule -DisplayName "SIPI Nexus" -Direction Inbound -LocalPort 9443 -Protocol TCP -Action Allow` (administrador), dejar un servidor temporal vacío en 9443 y pedirle `Test-NetConnection <IP> -Port 9443`. Anotar el resultado en `specs/015-docker-server/evidence.md`. Requiere a las dos personas; mientras no se pueda hacer o si falla, la prueba entre equipos queda pendiente y el resto de tareas sigue
- [X] T004 Crear `deploy/docker/brain.Dockerfile` multietapa (contexto: raíz de BRAIN): (1) Node compila `frontend/` con `npm ci && npm run build`; (2) `rust:1.98` compila `backend/` con `cargo build --release --locked`, con el código en `/src/backend` porque `semantic_index.rs` busca el script en `CARGO_MANIFEST_DIR/../scripts/semantic-inference/server.py`; (3) runtime Debian trixie slim con Python 3, `scripts/semantic-inference/requirements.txt` en un venv, el modelo descargado con `download_model.py /opt/model`, el binario `sipibrain`, `frontend/dist` en `/app/dist` y `scripts/semantic-inference/` en `/src/scripts/semantic-inference/`. Variables: `SIPIBRAIN_PYTHON` (python del venv), `SIPIBRAIN_SEMANTIC_MODEL_DIR=/opt/model`. Sin el binario `claude`
- [X] T005 Construir la imagen con `docker build -f deploy/docker/brain.Dockerfile .` y corregir lo que impida compilar o arrancar en Linux (nunca se ha probado; revisar `backend/src/windows_vault.rs` y rutas de Windows). Si hace falta cambiar código, hacerlo mínimo y correr `make check`

**Checkpoint**: la imagen de Brain compila.

## Phase 3: User Story 1 - Levantar todo con un solo comando (P1) 🎯 MVP

**Goal**: `docker compose up` deja las cuatro partes funcionando y los datos persisten.

**Independent Test**: levantar, crear el administrador, entrar en `https://localhost:8443`, reiniciar y volver a entrar.

- [X] T006 [P] [US1] Crear `deploy/docker/postgres-init.sh`: crea los roles `sipibrain_migrator` y `sipibrain_runtime` (contraseñas por variable de entorno, `NOSUPERUSER NOCREATEDB NOCREATEROLE`) y copia los `CREATE EXTENSION`, `REVOKE`, `GRANT` y `ALTER DEFAULT PRIVILEGES` del paso 3/7 de `deploy/install.ps1`, sobre la base `sipibrain`. Guardar con fin de línea LF
- [X] T007 [P] [US1] Crear `deploy/docker/Caddyfile` según `contracts/network.md`: global `admin off`, `auto_https disable_redirects`, `default_sni {$SIPI_LAN_IP}`. Sitio `https://{$SIPI_LAN_IP}:9443` con `tls internal`: solo `/mcp` y `/mcp/*` hacia `127.0.0.1:41242`, todo lo demás `respond 404`. Sitio `https://localhost:8443` con `tls internal`: `404` a `/api/nexus-exchange*` y `/api/agent-memory*`, resto hacia `127.0.0.1:8080`
- [X] T008 [P] [US1] Crear `deploy/docker/setup.ps1 -LanIp <ip>`: genera en `deploy/docker/.env` las contraseñas de PostgreSQL (superusuario, migrator, runtime, distintas), `SIPI_LAN_IP` y `NEXUS_BRAIN_CONNECTOR_TOKEN`; en `deploy/docker/secrets/` escribe `manifest.key` (32 bytes aleatorios en hex), `recipient.pub` (clave pública Ed25519 en hex, generada con `docker run` sobre la imagen de Nexus, que trae `cryptography`; el script la construye antes con `docker build -t sipi-nexus -f <NEXUS>/apps/agents/sipi-nexus/Dockerfile <NEXUS>`, porque en una instalación limpia aún no existe) y `nexus-exchange.json` con exactamente `issuer`, `audience`, `connector_token` (igual al de `.env`), `manifest_signing_key_file` y `recipient_public_keys` (mapa no vacío), con rutas absolutas del contenedor bajo `/run/sipi/` (formato en `backend/src/nexus_exchange.rs`, `NexusExchangeConfigFile`). No sobrescribe secretos existentes; con otra IP solo actualiza `SIPI_LAN_IP`. Archivos sin BOM
- [X] T009 [US1] Crear `deploy/docker/compose.yaml` con: `postgres` (misma imagen fijada que `scripts/postgres-test.compose.yml`, volumen en `/var/lib/postgresql`, monta `postgres-init.sh` en `/docker-entrypoint-initdb.d/`, healthcheck, **sin `ports`**); `proxy` (imagen `caddy:2`, dueño de la red, `ports: ["9443:9443", "127.0.0.1:8443:8443"]`, volumen `/data`); `brain-init` (imagen de Brain, `sipibrain init-db` con el DSN de migrator, espera a postgres sano); `brain` (`network_mode: "service:proxy"`, `sipibrain serve --bind 127.0.0.1:8080 --static-dir /app/dist`, DSN runtime, `SIPIBRAIN_ORIGIN=https://localhost:8443`, `SIPIBRAIN_NEXUS_EXCHANGE_CONFIG=/run/sipi/nexus-exchange.json`, `secrets/` montado de solo lectura en `/run/sipi`, depende de `brain-init` completado); `nexus` (build con contexto `${SIPI_NEXUS_DIR:-../../../../sipe-sipi-nexus}` y `apps/agents/sipi-nexus/Dockerfile`, `network_mode: "service:proxy"`, volumen `/data` con `DATA_DIR=/data` (sin esto los datos quedan fuera del volumen y se pierden al recrear el contenedor), variables de la tabla de `contracts/network.md` con `NEXUS_AUTHORITY_FILE=/config/authority.json`, `NEXUS_WHITELIST_FILE=/config/whitelist.json` desde `deploy/docker/test-data/`, `NEXUS_PUBLIC_URL=https://${SIPI_LAN_IP}:9443`, `NEXUS_ORIGIN_WIKI_ID=pilot-insight`, `NEXUS_ALLOWED_EMAIL_DOMAINS=example.test`, y **sin** `NEXUS_VAULT_FILE`; depende de `brain` sano, con un healthcheck en `brain` que compruebe que `127.0.0.1:8080` acepta conexiones). Todos los servicios de larga vida con `restart: unless-stopped`
- [ ] T010 [US1] Validar: `setup.ps1`, `docker compose -f deploy/docker/compose.yaml up -d --build`, crear el administrador con `docker compose -f deploy/docker/compose.yaml exec brain sipibrain bootstrap-admin` usando el nombre `admin` (`kevin` y `vanessa` quedan para los usuarios de T018), entrar en `https://localhost:8443`, `docker compose ... restart` y comprobar que el usuario sigue. Anotar tiempos (SC-001: < 15 min la primera, < 1 min las siguientes) en `specs/015-docker-server/evidence.md`

**Checkpoint**: el servidor arranca y persiste.

## Phase 4: User Story 2 - Dos personas usan su Codex (P1)

**Goal**: cada persona conecta su Codex, guarda en su bloque y recibe el contexto del proyecto desde Brain.

**Independent Test**: dos agentes con credenciales distintas guardan una nota cada uno, reciben los mismos fragmentos de Alfa y cada uno recibe la nota del otro.

- [X] T011 [US2] En NEXUS, escribir pruebas que fallen en `apps/agents/sipi-nexus/tests/test_brain_vault.py` (nuevo o el existente): (a) con `BrainVaultSource` sin archivo de respaldo, `request_context` **sin** `enterprise_only` llama a la proyección de Brain; (b) lo mismo en `collect_context`; (c) con archivo de respaldo, el comportamiento actual no cambia; (d) por el camino de Brain no se llama a la proyección ni se entrega nada si la empresa es incorrecta, la autorización está vencida o revocada, o la credencial es inválida; (e) `own_experience` no devuelve experiencia de otro agente
- [X] T012 [US2] En NEXUS, implementar: en `apps/agents/sipi-nexus/src/nexus/infrastructure/sources.py`, atributo `always_project = self._fallback is None` en `BrainVaultSource`; en `apps/agents/sipi-nexus/src/nexus/application/context.py`, en `_decide` y `_collect_ready`, usar la proyección cuando `enterprise_only or getattr(self.vault, "always_project", False)` (sin patrones globales en ese camino). Correr `make check` y `make test`
- [X] T013 [P] [US2] En NEXUS, en `apps/agents/sipi-nexus/src/nexus/infrastructure/server.py` (`main`), cambiar `host = "127.0.0.1"` por `os.getenv("NEXUS_HOST", "127.0.0.1")`, con una prueba en `apps/agents/sipi-nexus/tests/` de que sin la variable sigue en `127.0.0.1` (FR-005). El compose no la define
- [X] T014 [P] [US2] Crear `deploy/docker/test-data/authority.json` con el formato de `NEXUS/samples/authority.json`: roles `agent`, `private`, `global` y `company` (`company-a`, `role-a`, `role-a@example.test`), `purposes: ["estimate"]`, `patterns: []`, y `company-a` con clientes `pilot-client-alfa` (`pilot-project-alfa`) y `pilot-client-beta` (`pilot-project-beta`). Sin listas `agents` ni `authorizations`
- [X] T015 [P] [US2] Crear `deploy/docker/test-data/whitelist.json` con el formato de `NEXUS/samples/brain-whitelist.json`, `role_id: role-a`, `decided_by: role-a@example.test`, propósito `estimate`, vencimiento a 30 días de la fecha de implementación: cada entrada lleva un `authorization_id` único y el campo `fragment_ids` (obligatorio: sin él Nexus rechaza todo el archivo); para `cli-kevin` y `cli-vanessa`, `read` en Alfa con `fragment_ids: ["frag-alfa-1", "frag-alfa-2"]` y `write` en Alfa con `fragment_ids: []`; para `cli-kevin`, `read` en Beta (`frag-beta-1`); para `cli-vanessa`, `read` en Beta con `decision: "denied"` y `fragment_ids: []`
- [X] T016 [US2] Crear `deploy/docker/seed.sql` (transacción, re-ejecutable con `ON CONFLICT DO NOTHING`, usuarios buscados por nombre: `kevin` y `vanessa`, y `admin` para `granted_by` y `assigned_by`; esquema en `backend/migrations/postgres/`): agentes `cli-kevin` y `cli-vanessa` en `agents`; `company_compartments` (`pilot-insight`, `company-a`) con `receives_contributions=true`; `wiki_assignments` de ambos usuarios a `pilot-insight`; `person_email_assignments` `kevin@example.test` y `vanessa@example.test`; en `company_permissions`, con propósito `estimate` y vencimiento: `export` del agente dueño de la wiki (`SELECT agent_id FROM wikis WHERE id='pilot-insight'`), `receive` de `cli-kevin` en Alfa y Beta y de `cli-vanessa` en Alfa, y `write` (subject `user`) de ambos usuarios en Alfa; tres fragmentos inventados `frag-alfa-1`, `frag-alfa-2`, `frag-beta-1`, cada uno con su fuente, registro, revisión y fila en `company_fragments`, copiando las columnas que inserta `save_contribution` en `backend/src/services.rs` (y `add_revision`), con `projection_hash = encode(sha256(convert_to(projected_text,'UTF8')),'hex')` y `classification='enterprise_llmwiki'`; para cada registro insertar además el trabajo de indexación que crea `enqueue_revision_jobs_on` (`backend/src/semantic_index.rs`), o la búsqueda por significado no se podrá activar
- [X] T017 [P] [US2] Crear `deploy/docker/register_agent.py <agent_id>`, que corre dentro del contenedor `nexus`: genera la credencial con `secrets.token_urlsafe(32)`, llama a `nexus_registry.Registry().add_agent({"agent_id": id, "name": id, "connection_type": "cli", "role_id": "role-agent", "secret_sha256": sha256 hex})` y la imprime una sola vez. Montarlo de solo lectura en `compose.yaml`
- [X] T027 [US2] En BRAIN, escribir pruebas que fallen en `backend/tests/nexus_wildcard_projection.rs` para `prepare_nexus_projection` con `allowed_fragment_ids: ["*"]` (research.md R7): devuelve todos los fragmentos vigentes de esa wiki, empresa y proyecto, incluido un aporte recién guardado con `save_contribution`; no devuelve los de otro proyecto, de un registro no activo ni de una revisión anterior; `["*", "otro"]` y `"*"` sin `project_id` se rechazan; sin permiso `receive` se rechaza; una lista explícita se comporta como antes
- [ ] T028 [US2] En BRAIN, implementar en `backend/src/integrations.rs` (`prepare_nexus_projection`): después de comprobar `export` y `receive`, si la lista es exactamente `["*"]` y hay `project_id`, expandirla a los `company_fragments` con `classification='enterprise_llmwiki'`, `r.head_revision_id = f.revision_id` y `r.state = 'active'`, `ORDER BY f.created_at DESC, f.id LIMIT 100`; usar la lista expandida en el manifiesto y en la fila de entrega que hoy guarda `allowed_fragment_ids`. Correr `cargo test --locked --manifest-path backend/Cargo.toml --features spec001-exchange-contract`
- [X] T029 [US2] En NEXUS, después de T012, prueba en rojo e implementación en `apps/agents/sipi-nexus/src/nexus/infrastructure/sources.py` (`prepare_enterprise_projection`): si lo enviado es `{"*"}`, aceptar todos los fragmentos que devuelva Brain, con su identificador real; con lista explícita, filtrar como hoy. Correr `make check` y `make test`
- [X] T030 [US2] En `deploy/docker/test-data/whitelist.json`, cambiar a `"fragment_ids": ["*"]` las entradas `read` de Alfa de `cli-kevin` y `cli-vanessa` (reemplaza los ids de T015; Beta no cambia), y comprobar que `deploy/docker/compose.yaml` define `NEXUS_ORIGIN_WIKI_ID=pilot-insight`
- [ ] T018 [US2] Cargar y probar en el PC: `sipibrain seed-pilot --synthetic`, `create-user --username kevin` y `vanessa`, `seed.sql` con `psql` en el contenedor `postgres` como `sipibrain_migrator`, y `register_agent.py` para los dos. Con un cliente MCP contra `https://<IP>:9443/mcp`: guardar una nota por persona y pedir contexto de Alfa con cada credencial. Esperado: `accepted`; mismos fragmentos `delivered`; cada nota en el bloque de su autor en la pantalla. Después activar la búsqueda por significado (FR-001): `sipibrain semantic-index status --wiki-id pilot-insight --profile-id e5-small-onnx-v1 --operator admin` hasta que no queden registros sin indexar, comprobar que una búsqueda por significado encuentra un fragmento inventado por la pantalla y por el canal de agentes (revisar `set_activation_state` en `backend/src/semantic_ops.rs`), y solo entonces `sipibrain semantic-index activate --operator admin --web-verified --agent-verified`. No pasar un indicador de algo que no se comprobó: si un canal no se puede probar, anotarlo y avisar. Anotar en `evidence.md`
- [ ] T031 [US2] En el PC, con las dos credenciales: guardar una nota inventada con la de Vanessa y pedir contexto de Alfa con la de Kevin, y al revés (escenario 4b de `quickstart.md`). Esperado: la nota llega en menos de 1 minuto sin aprobar nada (FR-010, SC-008) y no aparece en Beta. Anotar en `specs/015-docker-server/evidence.md`
- [ ] T019 [US2] Verificar con un Codex real en el PC los pasos de `specs/015-docker-server/guia-vanessa.md`, exportando antes el certificado con `docker compose ... cp proxy:/data/caddy/pki/authorities/local/root.crt deploy/docker/secrets/sipi-ca.crt`. Confirmar que Codex acepta el certificado en la conexión MCP (`CODEX_CA_CERTIFICATE`) y que no se niega a guardar por el `requires_rfd` de `memory_rules`. Corregir la guía con lo observado, agregar cómo distinguir un bloqueo del firewall (la prueba del puerto funciona desde el propio PC pero no desde otro) de uno de red o VPN, y qué hacer si cambia la IP (`setup.ps1 -LanIp <nueva>`, reiniciar el compose y actualizar la URL en Codex); quitar la marca "Borrador"
- [ ] T020 [US2] Prueba entre dos equipos: Vanessa sigue la guía (medir: < 10 min, SC-002) y se ejecutan los escenarios 2 a 5 de `quickstart.md`. Requiere T003 en verde y a Vanessa presente. Anotar en `evidence.md`

**Checkpoint**: la prueba principal funciona.

## Phase 5: User Story 3 - Lo no permitido se rechaza (P1)

**Goal**: sin credencial, sin HTTPS o hacia otra cosa que Nexus, no se obtiene nada.

**Independent Test**: escenarios 6 y 7 de `quickstart.md`.

- [X] T021 [US3] Crear `deploy/docker/check-access.ps1 -Ip <ip> -Ca <ruta> -Token <credencial>` que falle si algo no se cumple: `POST https://<ip>:9443/mcp` sin credencial y con una errónea → 401; `http://<ip>:9443/mcp` enviando una credencial válida (parámetro `-Token`) → falla; `https://<ip>:9443/` y `/api/nexus-exchange/v1/memory-rules` → 404; puertos 8443, 8080, 5432 y 41242 de `<ip>` cerrados
- [ ] T022 [US3] Ejecutar `check-access.ps1` desde el PC y, cuando esté disponible, desde el equipo de Vanessa; comprobar además que: un tercer agente `cli-temp`, registrado con T017 y luego revocado (`Registry().revoke_agent`), recibe 401 sin afectar a los otros dos; un aporte con `nadie@example.test` (correo no asociado a nadie) es rechazado; y el rechazo de Beta quedó registrado. Anotar en `evidence.md`

**Checkpoint**: se puede dejar encendido en la red.

## Phase 6: User Story 4 - Traer los datos actuales (P3)

**Goal**: pasar los datos sintéticos de la instalación local.

**Independent Test**: mismas cantidades de usuarios, wikis y registros, y las mismas contraseñas.

- [X] T023 [US4] Documentar en `deploy/docker/README.md` y probar sobre un volumen vacío: `pg_dump -Fc` de la base local, `pg_restore --no-owner --role=sipibrain_migrator` en el contenedor, `init-db`, y comparar `count(*)` de `users`, `wikis` y `records`. Anotar en `evidence.md`

## Phase 7: Polish

- [X] T024 [P] Completar `deploy/docker/README.md` (FR-017): requisitos (Docker Desktop con inicio automático), instalar, dar de alta personas (comandos de T018), regla de firewall, actualizar, respaldar (`pg_dump` y volumen de Nexus), cambiar de IP, apagar y qué hacer si el puerto está ocupado
- [X] T025 [P] En NEXUS, mencionar `NEXUS_HOST` y el despliegue en Docker en `README.md`
- [ ] T026 Reiniciar el PC y ejecutar los escenarios 8 y 9 de `quickstart.md`; comprobar que `make test` pasa en los dos repositorios (FR-019). Anotar en `evidence.md`

## Dependencies & Execution Order

- Setup → Foundational (salvo T003) → US1 → US2 → US3. US4 solo necesita US1.
- T004 → T005 → T009. T006, T007, T008 antes de T009.
- T011 → T012 → T029. T027 → T028. T015 → T030. T009, T012, T014–T017, T028–T030 → T018 → T031 → T019 → T020.
- Aún no hay acceso al equipo de Vanessa. Quedan pendientes, para una misma sesión: T003, T020, la parte de T022 desde su equipo y la comprobación de T026 de que su Codex funciona tras reiniciar. Todo lo demás se hace y se prueba desde el PC de Kevin.

## Parallel Opportunities

- US1: T006, T007, T008.
- US2: T013, T014, T015, T017 mientras se hace T011/T012; T027/T028 (Brain) en paralelo con Nexus.
- Polish: T024, T025.

## Implementation Strategy

1. **MVP**: Setup, Foundational y US1: servidor en Docker que persiste.
2. US2: la prueba con dos Codex, primero ambos desde el PC y luego con Vanessa.
3. US3 antes de dejarlo encendido sin supervisión.
4. US4 y Polish.
