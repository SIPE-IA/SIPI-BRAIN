# Tasks: Memoria de CLIs agrupada por persona

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/cli-people.md](contracts/cli-people.md), [quickstart.md](quickstart.md)

Las pruebas van antes que el código y deben fallar primero. `NEXUS:` indica el repositorio `C:\Users\kfernandez\projects\sipe-sipi-nexus`, que tiene cambios sin confirmar que se conservan.

## Phase 1: Foundational

- [X] T001 Crear `backend/migrations/postgres/0011_cli_people.sql` con `person_email_assignments` (`id` secuencial; `email` «en minúsculas, obligatorio»; `user_id` referencia a `users`, «vacío significa que se quitó la asociación»; `assigned_by`; `assigned_at`) y `cli_usages` (`email` en minúsculas; `agent_id`; `last_seen_at`; clave `(email, agent_id)`) (los permisos del usuario de ejecución se heredan por defecto)

**Checkpoint**: la migración se aplica en una base de datos de prueba.

## Phase 2: User Story 1 - Agentes y CLIs separados, un bloque por persona (P1) 🎯 MVP

**Prueba independiente**: con filas sintéticas para dos personas con varias herramientas, el mapa muestra dos zonas y dos bloques de persona.

- [X] T002 [US1] Escribir `backend/tests/cli_people.rs` para `GET /api/cli-people`: sin sesión `401`; una persona con dos herramientas sale una sola vez; vale la fila de asignación más reciente de cada correo; `emails`, `unassigned` y `users` solo para administradores (listas vacías para los demás); cada herramienta trae su estado; una persona desactivada sigue apareciendo
- [X] T003 [US1] Crear `backend/src/cli_people.rs` (declarado en `backend/src/lib.rs`) y la ruta `GET /api/cli-people` en `backend/src/api.rs` con `people` (`user_id`, `username`, `emails`, `tools` con `status`), `unassigned` y `users` según `contracts/cli-people.md`
- [X] T004 [P] [US1] Escribir `frontend/src/tests/cli-people.spec.ts`: zonas «Agentes» y «CLIs de usuarios»; ningún agente de tipo `cli` entre los agentes; un bloque por persona con sus herramientas; búsqueda por nombre; aviso «todavía no hay contexto»; una herramienta revocada o ausente se indica; «Sin persona asignada» solo si la respuesta trae correos
- [X] T005 [US1] Añadir los tipos de la respuesta en `frontend/src/types.ts` y la llamada en `frontend/src/api.ts`
- [X] T006 [US1] Crear `frontend/src/components/CliPeople.vue` (bloques por persona, buscador por nombre, correos sin persona) y en `frontend/src/views/MemoryMapView.vue` separar las dos zonas, quitando los agentes `cli` de la zona de agentes; ajustar `frontend/src/tests/memory_map.spec.ts` si cambia lo que comprueba

**Checkpoint**: escenario 1 del quickstart.

## Phase 3: User Story 2 - Asociar un correo a una persona (P2)

**Prueba independiente**: un aporte con un correo nuevo se rechaza y queda pendiente; tras asociarlo, el mismo aporte se acepta.

- [X] T007 [US2] Ampliar `backend/tests/cli_people.rs` para `PUT /api/cli-emails`: administrador `204`; otro usuario `403`; correo inválido o usuario inexistente `400`; origen no permitido rechazado; `user_id: null` quita la asociación; cada cambio añade una fila con quién y cuándo
- [X] T008 [US2] Implementar la asociación en `backend/src/cli_people.rs` y la ruta en `backend/src/api.rs`
- [X] T009 [US2] Actualizar `backend/tests/nexus_contributions.rs`: el campo es `person_email`; sin distinguir mayúsculas; correo sin asociación o usuario inactivo `403` sin guardar el texto, pero anotado en `cli_usages`; cambiar la asociación no cambia a quién se atribuyen aportes anteriores
- [X] T010 [US2] En `backend/src/models.rs` (`ContributionInput`) y `backend/src/services.rs` (`save_contribution`): sustituir `person` por `person_email`, anotar el uso antes de decidir y resolver la persona por la asignación vigente
- [X] T011 [US2] Ampliar `frontend/src/tests/cli-people.spec.ts` y `frontend/src/components/CliPeople.vue`: el administrador elige la persona de cada correo pendiente y puede quitar una asociación; si falla el guardado se muestra el error sin perder la lista
- [ ] T012 [US2] Actualizar `NEXUS: apps/agents/sipi-nexus/tests/test_contribution.py` y `tests/test_mcp.py`: `submit_contribution` exige `person_email` con dominio permitido (`rejected` si falta); se reenvía como `person_email`; ya no se exige `brain_username`; un `403` de Brain devuelve `denied` con aviso
- [ ] T013 [US2] Implementar T012 en `NEXUS: packages/nexus-mcp/src/nexus_mcp/__init__.py`, `NEXUS: apps/agents/sipi-nexus/src/nexus/application/contribution.py` y `infrastructure/brain.py`, indicando en la descripción de la herramienta que el correo se toma de `~/.nexus/user.json`

**Checkpoint**: escenarios 2, 3, 5 y 7 del quickstart.

## Phase 4: User Story 3 - Empresas y contexto de cada persona (P3)

**Prueba independiente**: con aportes de una persona desde dos herramientas en dos empresas, su bloque muestra ambas, y quien no tiene permiso sobre una no ve nada de ella.

- [X] T014 [US3] Ampliar `backend/tests/cli_people.rs`: `companies` agrupa los aportes (`origin_kind = 'nexus_cli'`) por `contributor_id`, con herramienta y fecha; un compañero con permiso los ve; sin permiso no aparece nombre, registro ni conteo; los retirados no salen
- [X] T015 [US3] Añadir `companies` en `backend/src/cli_people.rs`, filtrando por permiso de lectura vigente como en `overview` de `backend/src/sectors.rs`, en una transacción de solo lectura
- [X] T016 [US3] Ampliar `frontend/src/tests/cli-people.spec.ts` y `frontend/src/components/CliPeople.vue`: al abrir un bloque, ventana flotante con las empresas, sus registros, herramienta y fecha, indicando que la identidad fue declarada por el CLI; abrir un registro muestra su texto

**Checkpoint**: escenarios 4 y 6 del quickstart.

## Phase 5: Polish

- [X] T017 Añadir en `backend/tests/cli_people.rs` la medición con 10 personas y 4 herramientas cada una: 10 bloques (SC-001) en menos de 3 segundos
- [ ] T018 Actualizar `specs/README.md`, `AGENTS.md` y, en `specs/010-company-server-shared-memory/tasks.md`, anotar que la identificación por credencial (FR-008 en su `spec.md` y T034 en sus tareas) queda sustituida por el correo declarado
- [ ] T019 Ejecutar las pruebas de backend, frontend y `NEXUS`, recorrer `quickstart.md` en el entorno local y anotar resultados en `specs/013-cli-user-memory/evidence.md`

## Dependencies

T001 → US1 → US2 → US3 → Polish. US3 necesita los aportes por correo de US2. Dentro de US2, T012–T013 (Nexus) pueden hacerse en paralelo con T007–T008 una vez fijado el contrato.

## Parallel

T004 con T002–T003. T012–T013 con T007–T008.

## Implementation Strategy

MVP: T001–T006, que ya ordena la pantalla. Sin US2 los bloques solo aparecen con datos de prueba.
