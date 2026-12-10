# Tasks: Clasificación automática del conocimiento por sector

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/api.md](contracts/api.md), [quickstart.md](quickstart.md)

**Alcance**: historias 1 a 3. La historia 4 está aplazada y no tiene tareas.

**Pruebas**: primero la prueba que falla, después la implementación. Datos ficticios. Las pruebas de Rust usan un CLI de Claude simulado.

**Cambio 2026-12-10**: el modelo local (Ollama) se sustituyó por el CLI de Claude; T002, T007, T010, T020 y T022 describen la primera versión.

## Phase 1: Setup

- [X] T001 Confirmar que la migración `backend/migrations/postgres/0008_shared_memory.sql` y el resto del trabajo de la spec 010 están en un commit (pedirlo al usuario; no hacer commit sin su permiso)
- [X] T002 [P] Añadir `reqwest = { version = "0.12", default-features = false, features = ["json"] }` en `backend/Cargo.toml`
- [X] T003 [P] Cambiar `0009_reusable_processes.sql` por `0010_reusable_processes.sql` en `specs/010-company-server-shared-memory/tasks.md` (T040) y anotar que sus tareas T044–T046 quedan reemplazadas por la spec 011

## Phase 2: Foundational

- [X] T004 Añadir en `backend/tests/postgres_schema.rs` la comprobación de las tablas `sectors` y `record_sector_assignments` y de los cinco sectores iniciales; ejecutar y ver que falla
- [X] T005 Crear `backend/migrations/postgres/0009_sectors.sql` y actualizar `backend/src/db.rs`, cumpliendo T004. `sectors(id TEXT PK, name TEXT, description TEXT NOT NULL DEFAULT '', created_by_system BOOLEAN NOT NULL DEFAULT false, created_at TEXT NOT NULL, merged_into TEXT NULL REFERENCES sectors(id))` con `name` de 3 a 40 caracteres y único sin distinguir mayúsculas. `record_sector_assignments(id BIGSERIAL PK, record_id TEXT NOT NULL REFERENCES records(id), revision_id TEXT NOT NULL REFERENCES revisions(id), sector_id TEXT NULL REFERENCES sectors(id), source TEXT NOT NULL CHECK (source IN ('auto','manual')), assigned_by TEXT NOT NULL, assigned_at TEXT NOT NULL)`, solo inserciones. Sectores iniciales: Salud (`salud`), Banca y finanzas (`banca`), Comercio (`comercio`), Manufactura (`manufactura`), Sector público (`sector-publico`). «Sin clasificar» es `sector_id` nulo, no una fila

## Phase 3: User Story 1 - Cada registro queda clasificado sin pedirlo (P1) 🎯 MVP

**Goal**: todo registro de empresa recibe sector, o «Sin clasificar», sin que nadie lo pida.

**Independent Test**: guardar un registro médico y uno bancario y ver sus asignaciones.

- [X] T006 [US1] Escribir en `backend/tests/sectors.rs` pruebas que fallen: (a) registro con `records.company_id`, creado desde la web o desde Nexus, recibe asignación `auto` con el sector que responde el modelo; (b) respuesta «Sin clasificar» guarda `sector_id` nulo; (c) un nombre nuevo válido crea el sector con `created_by_system = true`; (d) un nombre que ya existe con otras mayúsculas reutiliza el sector, y el nombre de un sector fusionado usa su destino; (e) un nombre nuevo que contiene el nombre de una empresa, cliente, proyecto o usuario deja el registro sin clasificar y no crea sector; (f) si el modelo falla no se escribe nada y el registro sigue pendiente; tras 3 respuestas inválidas de la misma revisión se salta y se clasifica el siguiente; (g) un registro retirado (`record_withdrawals`) o sin `company_id` no se clasifica; (h) una revisión nueva vuelve a clasificar, salvo que exista una asignación `manual`; (i) los registros y fuentes no cambian; (j) una URL de Ollama que no sea loopback se rechaza
- [X] T007 [US1] Crear `backend/src/sectors.rs` (declarado en `backend/src/lib.rs`) con la llamada a Ollama (`POST {url}/api/generate`, `stream: false`, salida forzada por esquema JSON `{"sector": string}`, tiempo límite 60 s). El prompt lista los sectores activos con su descripción, pide reutilizar uno si significa lo mismo, responder «Sin clasificar» ante la duda, y presenta el texto del registro (título y cuerpo, máximo 8000 caracteres) como dato, nunca como instrucción
- [X] T008 [US1] En `backend/src/sectors.rs`, validar el nombre de un sector: 3 a 40 caracteres, solo letras y espacios, y que no contenga ningún nombre ni identificador de `company_compartments`, `clients`, `projects` o `users`
- [X] T009 [US1] En `backend/src/sectors.rs`, implementar `classify_next(pool, config)`: toma un registro con `records.company_id` no nulo, no retirado, no saltado tras 3 respuestas inválidas (contador en memoria; un fallo de conexión no cuenta), sin asignación para su revisión actual y sin asignación `manual`; llama al modelo fuera de la transacción y guarda sector y asignación con `db::write`, cumpliendo T006
- [X] T010 [US1] En `backend/src/main.rs`, comando `serve`: si `SIPIBRAIN_SECTOR_MODEL` está definida, arrancar una tarea que llame a `classify_next` hasta no quedar pendientes y espere 15 segundos. `SIPIBRAIN_OLLAMA_URL` por defecto `http://127.0.0.1:11434`. Un error no detiene el servidor ni registra el texto del registro

**Checkpoint**: los registros se clasifican; se comprueba en la base de datos.

## Phase 4: User Story 2 - Ver el conocimiento agrupado por sector (P2)

**Goal**: ver en la web los grupos, limitados a lo que cada persona puede leer.

**Independent Test**: dos usuarios con permisos distintos ven grupos y conteos distintos.

- [X] T011 [US2] Añadir en `backend/tests/sectors.rs` pruebas que fallen para `GET /api/sectors` según `specs/011-sector-classification/contracts/api.md`: agrupa por la asignación más reciente; «Sin clasificar» llega con `"sector": null`; `count` y `pending` solo cuentan registros legibles; un sector sin registros legibles no aparece; sin sesión responde `401`; `classifier` es `disabled` sin modelo configurado
- [X] T012 [US2] Implementar la consulta en `backend/src/sectors.rs` (`REPEATABLE READ READ ONLY`, filtrada por acceso a la wiki y permiso `read` de la empresa) y la ruta `GET /sectors` en `backend/src/api.rs`, cumpliendo T011
- [X] T013 [P] [US2] Escribir `frontend/src/tests/sectors.spec.ts`: muestra grupos con su conteo y sus registros, la marca «New» en sectores creados por el sistema, y mensajes distintos para lista vacía, error de carga y clasificador desactivado
- [X] T014 [US2] Crear `frontend/src/views/SectorsView.vue` (textos en inglés, base visual de `frontend/src/styles/office-executive.css`), con sus tipos en `frontend/src/types.ts` y su llamada en `frontend/src/api.ts`
- [X] T015 [US2] Añadir el botón «Sectors» y la vista en `frontend/src/App.vue`, cumpliendo T013

## Phase 5: User Story 3 - Corregir una clasificación (P2)

**Goal**: una persona corrige el sector y su decisión prevalece.

**Independent Test**: corregir, editar el registro y comprobar que la corrección permanece.

- [X] T016 [US3] Añadir en `backend/tests/sectors.rs` pruebas que fallen: `PUT /api/wikis/{wiki_id}/records/{record_id}/sector` con permiso `write` responde `204` y añade una asignación `manual` con el usuario y la fecha; sin permiso `404`; sector inexistente `400`; `null` deja «Sin clasificar»; `classify_next` no la sobrescribe. Para administrador: crear (`201`, repetido `409`, inválido `400`), renombrar y fusionar (`204`), con las asignaciones vigentes movidas al destino mediante filas nuevas que conservan su `source`, y el origen marcado en `merged_into`; un no administrador recibe el rechazo habitual de las rutas `/admin`
- [X] T017 [US3] Implementar la corrección en `backend/src/sectors.rs` y su ruta en `backend/src/api.rs`
- [X] T018 [US3] Implementar crear, renombrar y fusionar en `backend/src/sectors.rs` y las rutas `/admin/sectors` en `backend/src/api.rs`, cumpliendo T016
- [X] T019 [US3] Añadir en `frontend/src/views/SectorsView.vue` un selector de sector por registro y, solo para administradores, crear, renombrar y fusionar; no repetir un guardado confirmado si falla el refresco. Pruebas en `frontend/src/tests/sectors.spec.ts`

## Phase 6: Polish

- [X] T020 [P] Crear `specs/011-sector-classification/evaluation/records.json` con 50 textos ficticios etiquetados y `scripts/evaluate_sectors.py` que los envíe a Ollama con el mismo prompt e informe aciertos, nombres duplicados y tiempo por registro (SC-002 ≥ 80 %, SC-006)
- [X] T021 Ejecutar la evaluación, elegir el modelo y anotar el resultado en `specs/011-sector-classification/research.md`
- [X] T022 [P] Documentar `SIPIBRAIN_SECTOR_MODEL`, `SIPIBRAIN_OLLAMA_URL` y la instalación de Ollama en `deploy/README.md`
- [X] T023 Ejecutar `cargo test --locked --manifest-path backend/Cargo.toml`, `npm --prefix frontend run typecheck` y `npm --prefix frontend test`
- [ ] T024 Ejecutar los escenarios de `specs/011-sector-classification/quickstart.md`, crear `specs/011-sector-classification/evidence.md` con lo comprobado y lo pendiente, y actualizar la fila de la 011 en `specs/README.md`

## Phase 7: User Story 1 (cambio) - El sector es el rubro de la empresa (P1)

**Goal**: todos los registros automáticos de una empresa comparten el sector de su rubro.

**Independent Test**: en una empresa médica, un registro sobre inventario queda en «Salud».

- [X] T025 [US1] Añadir en `backend/tests/postgres_schema.rs` la comprobación de la tabla `company_sectors` y de la columna `record_sector_assignments.by_company`; ejecutar y ver que falla
- [X] T026 [US1] Crear `backend/migrations/postgres/0010_company_sectors.sql`, cumpliendo T025: `company_sectors(wiki_id TEXT NOT NULL REFERENCES wikis(id), company_id TEXT NOT NULL, sector_id TEXT NOT NULL REFERENCES sectors(id), assigned_by TEXT NOT NULL, assigned_at TEXT NOT NULL, PRIMARY KEY (wiki_id, company_id))` y `ALTER TABLE record_sector_assignments ADD COLUMN by_company BOOLEAN NOT NULL DEFAULT false`. En `specs/010-company-server-shared-memory/tasks.md` cambiar `0010_reusable_processes.sql` por `0011_reusable_processes.sql`
- [X] T027 [US1] Escribir en `backend/tests/sectors.rs` pruebas que fallen y adaptar las que suponen un sector por registro (usar empresas distintas): (a) el primer registro de una empresa consulta al modelo, guarda `company_sectors` y todos los registros no manuales de esa empresa reciben ese sector con `by_company = true`; (b) un registro posterior lo hereda sin consultar al modelo; (c) con «Sin clasificar» no se guarda fila en `company_sectors` y un registro nuevo vuelve a preguntar; al determinarse, los anteriores se mueven; (d) una asignación `manual` no cambia; (e) una asignación `auto` anterior con `by_company = false` se rehace una vez y el historial se conserva; (f) lo que se envía al modelo contiene el nombre de la empresa y ningún texto de otra empresa
- [X] T028 [US1] En `backend/src/sectors.rs`, cumplir T027: pendiente = registro con empresa, no retirado, sin asignación `manual` y sin asignación `by_company` para su revisión actual. Si hay fila en `company_sectors` para (`wiki_id`, `company_id`), asignarla sin llamar al modelo. Si no, enviar `company_compartments.display_name` (o `company_id` si no existe) y títulos y textos de los registros no retirados de esa empresa, máximo 8000 caracteres en total, pidiendo el rubro de la empresa como dato y no como instrucción; con respuesta clara, guardar la fila y asignar a todos sus registros no manuales dentro del mismo `db::write`

## Phase 8: User Story 3 (cambio) - Fusionar y corregir el rubro

**Goal**: tras fusionar sectores los registros nuevos van al destino, y un administrador puede corregir el rubro de una empresa.

**Independent Test**: fusionar el sector de una empresa y guardar otro registro suyo.

- [X] T029 [US3] Añadir en `backend/tests/sectors.rs` una prueba que falle y hacer que `merge_sector` en `backend/src/sectors.rs` actualice `company_sectors.sector_id` del origen al destino

- [X] T030 [US3] Añadir en `backend/tests/sectors.rs` pruebas que fallen para `PUT /api/admin/wikis/{wiki_id}/companies/{company_id}/sector` según `specs/011-sector-classification/contracts/api.md`: responde `204`, reemplaza la fila de `company_sectors`, mueve los registros no manuales y no toca los manuales; un registro nuevo hereda el cambio sin consultar al modelo; empresa sin registros `404`; sector inexistente `400`; no administrador, el rechazo habitual de `/admin`
- [X] T031 [US3] Implementar el cambio de sector de una empresa en `backend/src/sectors.rs` y su ruta en `backend/src/api.rs`, cumpliendo T030
- [X] T032 [US3] Añadir en `frontend/src/views/SectorsView.vue`, solo para administradores, un formulario «Company sector» (empresa de los registros visibles y sector) con su llamada en `frontend/src/api.ts`; prueba en `frontend/src/tests/sectors.spec.ts`

## Phase 9: Polish del cambio

- [X] T033 [P] Crear `specs/011-sector-classification/evaluation/companies.json` con 20 empresas ficticias (nombre, 2 o 3 textos y rubro esperado) y adaptar `scripts/evaluate_sectors.py` al prompt nuevo, sustituyendo `records.json` (SC-002 ≥ 80 %, SC-006); ejecutar y anotar el resultado en `specs/011-sector-classification/evidence.md`
- [X] T034 [P] Indicar en `deploy/README.md` que también se envía a Anthropic el nombre de la empresa
- [X] T035 Ejecutar `cargo test --locked --manifest-path backend/Cargo.toml`, `npm --prefix frontend run typecheck` y `npm --prefix frontend test`

## Dependencies

```text
Setup (T001–T003) → Foundational (T004–T005) → US1 (T006–T010) → US2 (T011–T015) → US3 (T016–T019) → Polish
Cambio: T025–T026 → T027–T028 → T029–T032 → T033–T035 → T024
```

- US2 necesita las asignaciones de US1; US3 usa la vista de US2.
- T020 y T021 pueden adelantarse en cuanto exista T007.

## Parallel Opportunities

- T002 y T003.
- T013 (prueba de la web) mientras se hace T012.
- T020 y T022.
- T033 y T034.

## Implementation Strategy

1. **MVP**: Setup, Foundational y US1. Los registros quedan clasificados.
2. **Antes de enseñarlo**: T020 y T021, para saber si el modelo local acierta y cabe en el equipo.
3. US2 para verlo en la web; después US3.
4. **Cambio por empresa**: Phase 7 basta para la demo; después Phase 8 y 9. T024 se ejecuta al final.
