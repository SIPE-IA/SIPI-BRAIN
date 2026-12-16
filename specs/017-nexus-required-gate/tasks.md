# Tasks: Brain bloqueado hasta conectar Nexus

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Pruebas**: automatizadas para el bloqueo y la validación de URL (seguridad); el resto se valida con [quickstart.md](quickstart.md).

**Nota**: `reqwest` aprobado por el usuario el 2026-12-12.

## Phase 1: Setup

- [ ] T001 Revisar `git status`: hay cambios ajenos sin commit en `.atl/` y `.specify/`. No incluirlos en los commits de esta feature
- [X] T002 Añadir `reqwest` (`default-features = false`, `rustls-tls`) a `backend/Cargo.toml` (aprobado; `cargo check` pasa)

## Phase 2: Foundational

- [X] T003 Crear `backend/migrations/postgres/0013_nexus_connection.sql` (la carpeta `backend/migrations/*.sql` es la antigua) con la tabla `nexus_connection` de [data-model.md](data-model.md): `id` entero con `CHECK(id = 1)`; `url` texto nulo; `status` con `CHECK(status IN ('not_configured','unreachable','connected'))`; `last_checked_at`, `last_connected_at` nulo, `last_error` texto nulo, `updated_by` nulo referenciando `users(id)`, `updated_at`. Insertar la fila inicial `status = 'not_configured'` y la tabla `nexus_connection_events` (FR-011)
- [X] T004 Añadir `ErrorCode::NexusRequired` (HTTP `503`, código `nexus_required`, mensaje «SIPI Nexus must be connected.») en `backend/src/models.rs`
- [X] T005 Crear `backend/src/nexus_connection.rs` y registrarlo en `backend/src/lib.rs`: validación de URL según R4 (`https` cualquier host, `http` solo loopback, sin usuario/contraseña ni fragmento, longitud máxima 512, distinta de `SIPIBRAIN_ORIGIN`), comprobación `GET <url>/health/ready` con timeout 3 s y códigos de fallo cortos (`timeout`, `tls`, `refused`, `http_<n>`), y tipo de estado compartido en memoria (`Arc`) con lectura rápida
- [X] T006 [P] Añadir `nexus_connection` a `verify_runtime_schema` en `backend/src/db.rs`
- [X] T007 Añadir el estado compartido a `AppState` en `backend/src/api.rs` y arrancar el bucle de comprobación (cada 5 s) en `backend/src/main.rs`: pasa a `unreachable` tras 10 s sin éxito y a `connected` con la primera respuesta correcta; persiste cada cambio y lo registra como evento con causa, sin guardar secretos (FR-011)
- [X] T008 Ampliar `backend/tests/common/mod.rs` con `FakeNexus` (servidor de salud en loopback que se puede apagar). Las pruebas existentes no cambian: `application()` y `application_full()` usan `NexusGate::always_connected()`; solo `application_with_nexus_exchange` recibe la compuerta real

## Phase 3: User Story 1 - Brain bloqueado sin Nexus (P1)

**Goal**: sin Nexus conectado, ninguna función de memoria responde.

**Independent Test**: arrancar sin URL, comprobar que `GET /api/wikis` y `/api/agent-memory/v1` responden `503 nexus_required` y que `/api/login` y `/api/session` siguen funcionando (escenarios 1 y 7 de quickstart).

- [X] T009 [P] [US1] Crear `backend/tests/nexus_required_gate.rs` con pruebas para: instalación sin URL bloqueada; URL sin Nexus detrás bloqueada con motivo; llamada directa a una ruta de memoria rechazada; agente en `/agent-memory/v1` y `/nexus-exchange/v1` rechazado sin contenido; `/session`, `/login`, `/logout` y `/nexus-connection` siguen abiertas
- [X] T010 [US1] Añadir en `backend/src/api.rs` un middleware de bloqueo junto a `protect` con la lista explícita de rutas abiertas de [contracts/nexus-connection-api.md](contracts/nexus-connection-api.md); toda otra ruta, incluidos `/agent-memory/v1` y `/nexus-exchange/v1`, responde `ErrorCode::NexusRequired` mientras el estado no sea `connected`
- [X] T011 [US1] Hacer que el canal privado `mTLS → stdio` en `backend/src/local_memory_stdio.rs` consulte el mismo estado y rechace sin contenido cuando no esté `connected`; añadir su prueba en `backend/tests/local_memory_stdio.rs`
- [X] T012 [P] [US1] Añadir el tipo de error `nexus_required` y la consulta `nexusConnection()` en `frontend/src/api.ts` y `frontend/src/types.ts`
- [X] T013 [US1] Mostrar en `frontend/src/App.vue` una pantalla «Se requiere conectar Nexus» con el motivo («No configurado» o «No alcanzable») cuando `blocked` sea verdadero, sin funciones de memoria, y para administradores el acceso a la pestaña de Nexus; tratar un `503 nexus_required` de cualquier llamada como bloqueo

## Phase 4: User Story 2 - Conectar Nexus con una URL (P1)

**Goal**: un administrador guarda la URL y Brain se desbloquea sin reiniciar.

**Independent Test**: con Brain bloqueado, guardar la URL de un Nexus activo y ver «Conectado» (escenarios 2 a 5 de quickstart).

- [ ] T014 [P] [US2] Añadir a `backend/tests/nexus_required_gate.rs` pruebas para: URL inválida rechazada con `400 invalid_input`; `http` fuera de loopback rechazado; URL con credenciales rechazada; la propia URL de Brain rechazada; URL válida sin Nexus conservada con estado `unreachable`; no administrador recibe `403`; URL válida con Nexus activo desbloquea Brain sin reiniciar; la URL se conserva al reiniciar
- [ ] T015 [US2] Añadir en `backend/src/api.rs` las rutas `GET /nexus-connection` (la URL solo se devuelve a administradores) y `PUT /admin/nexus-connection` (`{ "url": "…" }` o `{ "url": null }`, comprobación inmediata al guardar, solo administradores) con los tipos de [contracts/nexus-connection-api.md](contracts/nexus-connection-api.md); la lógica en `backend/src/nexus_connection.rs`
- [ ] T016 [US2] Añadir en `frontend/src/views/NexusDetectionView.vue` el campo de URL con valor sugerido `https://localhost:8443/` (sin precargarlo), botón de guardar, estado («No configurado», «No alcanzable», «Conectado»), hora de la última comprobación y mensaje del formato esperado; visible solo para administradores y accesible con Brain bloqueado
- [ ] T017 [US2] Quitar de `deploy/docker/compose.yaml` y de `deploy/docker/setup.ps1` cualquier URL de Nexus precargada para Brain, para que una instalación nueva arranque `not_configured` (FR-010); documentarlo en `deploy/docker/README.md`

## Phase 5: User Story 3 - Perder la conexión bloquea de nuevo (P2)

**Goal**: caída de Nexus → bloqueo total tras 10 s; recuperación → desbloqueo sin intervención.

**Independent Test**: detener y reiniciar el Nexus de prueba y medir los cambios de estado (escenario 6 de quickstart).

- [ ] T018 [P] [US3] Añadir a `backend/tests/nexus_required_gate.rs` pruebas con tiempo simulado para: pausa de hasta 10 s sin bloqueo; caída mayor de 10 s con bloqueo total (sin solo lectura); recuperación con desbloqueo en menos de 1 minuto; cambio de URL a otro Nexus bloquea hasta que responda
- [ ] T019 [US3] Ajustar el bucle de `backend/src/nexus_connection.rs` para que la tolerancia de 10 s y la recuperación cumplan T018, y que el frontend en `frontend/src/App.vue` vuelva a consultar el estado cada 15 s para quitar o poner la pantalla de bloqueo sin recargar (el sondeo de 15 s ya está hecho en T013; falta la prueba de T018)

## Phase 6: Polish

- [ ] T020 Ejecutar `cargo test` completo y `npm run build` en `frontend/`; declarar cualquier prueba que no se pudo ejecutar
- [ ] T021 Recorrer [quickstart.md](quickstart.md) en la instalación Docker y anotar el resultado real de cada escenario en este archivo
- [ ] T022 Actualizar `AGENTS.md` con la regla `[017]` (Brain bloqueado sin Nexus conectado) y `specs/README.md` con el estado de la feature
- [ ] T023 Ejecutar `graphify update .` si existe `graphify-out/`

## Dependencies

- T001 → todo. T002 → T005 → T007 → T010, T015, T019.
- T003 → T005, T006. T004 → T010. T008 → T009, T014, T018 y las pruebas existentes.
- US1 (T009–T013) y US2 (T014–T017) comparten T010/T015 pero son verificables por separado; US3 (T018–T019) depende de T007.

## Parallel Examples

- Tras Phase 2: T009, T012 en paralelo con T010.
- T014 en paralelo con T016 (archivos distintos).
- T006 en paralelo con T005.

## Implementation Strategy

- **MVP**: Phase 1–2 + US1 + US2 (T001–T017): Brain bloqueado y desbloqueable con una URL. Es el comportamiento pedido.
- Luego US3 (T018–T019) para la recuperación automática, y Polish.
- No marcar ninguna tarea como hecha sin haber ejecutado su prueba o escenario.
