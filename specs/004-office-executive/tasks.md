---
description: "Tareas de implementación y verificación de la dirección A: Oficina ejecutiva"
---

# Tareas: SIPI-brain — Oficina ejecutiva (004)

**Entradas:** [especificación](spec.md), [plan](plan.md), [investigación](research.md), [modelo y estados](data-model.md), [contrato de interfaz](contracts/ui.md) y [guía de validación](quickstart.md).

**Formato:** `[P]` identifica tareas que pueden ejecutarse en paralelo una vez cumplidos sus prerrequisitos y sin editar los mismos archivos. `[US1]`–`[US3]` corresponden a HU1–HU3. Las rutas en las tareas son relativas a la raíz del repositorio.

**Límites:** UI en inglés. Reutilizar Vue, tipos y cliente existentes; no cambiar contratos, rutas, datos persistentes, permisos ni asignaciones. No contactar SIPI real. Para los cambios de comportamiento, la prueba focalizada falla antes de implementar; las aserciones de regresión deben seguir pasando.

## Fase 1: Preparación

- [ ] T001 Registrar la línea base de Vitest y tipos con los scripts de `frontend/package.json`; usar el entorno Node fijado en el manifiesto. Dejar los resultados en `specs/004-office-executive/tasks.md`.
- [ ] T002 Preparar SQLite temporal, cuentas sintéticas y escenarios vacío, cinco nombres cortos, agente elegible y wiki de nombre largo con una wiki de control no asignada, según `specs/004-office-executive/quickstart.md`. No usar datos ni credenciales reales.

## Fase 2: Base visual compartida

- [ ] T003 Incorporar los WOFF2 oficiales de IBM Plex Sans, pesos 400/500/600, en `frontend/src/assets/fonts/`, y conservar la licencia en `frontend/src/assets/fonts/OFL.txt` y la procedencia en `specs/004-office-executive/research.md`. Sin CDN ni dependencia npm nueva (SC-001).
- [ ] T004 Definir colores, tipografía, números tabulares donde correspondan, espaciado, estados, controles y foco de la dirección A en `frontend/src/styles/office-executive.css`; cargarlo desde `frontend/src/main.ts`. No usar el separador decorativo como única señal necesaria (FR-001, FR-007; SC-001, SC-008).
- [ ] T005 Aplicar la base a cabecera, navegación e inicio de sesión en `frontend/src/App.vue` y `frontend/src/views/LoginView.vue`. Hacer visible la selección sin depender del color, jerarquizar vista sobre marca, cuenta y **Sign out**, y conservar autenticación y navegación. **Manage assignments** y **Wiki activity** solo heredan la base (FR-001, FR-002; SC-002, SC-004).

## Fase 3: HU1 — Gestionar el inventario de wikis (P1, MVP)

**Prueba independiente:** abrir **Manage wikis** con cinco wikis cortas a 1440 × 900. Ver tres filas completas en reposo y al menos una al abrir **Create wiki**, sin guardar ni probar conexiones. Con catálogo cargado sin wikis, ver un vacío informativo, no un error.

- [ ] T006 [P] [US1] Ampliar `frontend/src/tests/wiki-admin-create.spec.ts`: distinguir carga, fallo y vacío confirmado; comprobar tres acciones identificables, controles etiquetados y cero guardados con **Save wiki** incompleto (FR-003, FR-004).
- [ ] T007 [P] [US1] Asegurar título de tarea y asociación de **Connection agent** en `frontend/src/views/AgentConnectionForm.vue` sin cambiar el flujo de conexión (FR-004).
- [ ] T008 [US1] Reorganizar inventario, título y acciones en `frontend/src/views/WikiAdminCreateView.vue`: **Create wiki** primaria, **Register agent** y **Configure connections** secundarias; separar acciones al menos 8 px, distinguir nombre de wiki y agente, mostrar el vacío solo después de cargar, y conservar guardas y etiquetas **Wiki name** y **Agent**. Mantener filas cortas de 56–64 px, altura flexible para nombres largos y formularios apilados de hasta 560 px en escritorio (FR-003, FR-004; SC-002, SC-003, SC-005).
- [ ] T009 [US1] Ejecutar y registrar la prueba independiente y la regresión focalizada conforme a `specs/004-office-executive/quickstart.md` (SC-002, SC-003, SC-005).

## Fase 4: HU2 — Distinguir el estado de una operación (P2)

**Prueba independiente:** con un agente sintético existente, mostrar catálogo vacío y las cuatro respuestas controladas. Probar guardados diferidos, fallidos, confirmados y confirmados con refresco fallido; no requiere completar HU1 como usuario ni contactar destinos reales.

- [ ] T010 [P] [US2] Ampliar `frontend/src/tests/wiki-admin-create.spec.ts` y `frontend/src/tests/agent-onboarding-registration.spec.ts`: comprobar espera sin éxito prematuro, ausencia de duplicados, fallo, éxito y fallo posterior de refresco; comprobar que la fila confirmada permanece y que reintentar solo hace una consulta (SC-007).
- [ ] T011 [P] [US2] Ampliar `frontend/src/tests/agent-onboarding-connection.spec.ts`: diferenciar consulta exitosa vacía y consulta fallida; validar `verified`, `unreachable`, `identity_unverified` y `not_testable` con los mensajes del contrato, guardado separado de la prueba, ausencia de duplicados y descarte de una respuesta obsoleta (SC-006, SC-007).
- [ ] T012 [P] [US2] Mostrar estados de alta junto a cada tarea en `frontend/src/views/WikiAdminCreateView.vue`. Preservar la fila confirmada y el reintento de solo lectura; aplicar literalmente: «No iniciar solicitudes con entradas incompletas ni duplicarlas durante la espera» (FR-006, FR-007; SC-007).
- [ ] T013 [P] [US2] Mostrar en `frontend/src/views/AgentConnectionForm.vue` catálogo vacío solo tras consulta exitosa, y separar espera, error, guardado confirmado y prueba de identidad. Conservar «Una prueba no se habilita si la configuración no cumple sus guardas existentes», la revisión vigente, los cuatro resultados y sus mensajes; no sugerir autorización (FR-005, FR-006, FR-007; SC-006, SC-007).
- [ ] T014 [US2] Ejecutar las pruebas focalizadas y registrar la evidencia sintética de resultados, solicitudes y reintento según `specs/004-office-executive/quickstart.md` (SC-006, SC-007).

## Fase 5: HU3 — Navegar por las wikis asignadas (P3)

**Prueba independiente:** iniciar sesión con una cuenta no administradora con una wiki de nombre largo asignada y otra sin asignar. Abrir la asignada desde **My wikis** con teclado a 390 × 844 y 320 px de ancho; comprobar foco, legibilidad, ausencia de superposición y ausencia de acciones administrativas.

- [ ] T015 [P] [US3] Ampliar `frontend/src/tests/auth.spec.ts` para comprobar que una cuenta no administradora solo ve y abre la wiki asignada desde **My wikis**, sin controles ni destinos administrativos; conservar la regresión de inicio y cierre de sesión (FR-008; SC-009).
- [ ] T016 [P] [US3] Ejecutar las regresiones existentes de `backend/tests/authorization_regressions.rs` y `backend/tests/wiki_admin.rs` sobre denegación sin asignación y conservación de asignaciones al crear; no modificar permisos ni estas pruebas para adaptar la UI (SC-009).
- [ ] T017 [US3] Aplicar la base visual al listado **My wikis** en `frontend/src/App.vue`: conservar el nombre largo legible, el orden de teclado y la señal de foco; respetar los filtros y guardas vigentes (FR-001, FR-007, FR-008; SC-004, SC-009).
- [ ] T018 [US3] Ejecutar la regresión focalizada y el recorrido independiente del usuario asignado; registrar resultados según `specs/004-office-executive/quickstart.md` (SC-004, SC-009).

## Fase 6: Validación transversal y cierre de implementación

- [ ] T019 Ejecutar en Chromium y con lector de pantalla la matriz de `specs/004-office-executive/quickstart.md`: verificar la fuente efectiva, los controles de al menos 44 × 44 px, los pares de contraste, el recorrido de teclado y los avisos sin desplazar el foco. Repetir a 390 × 844 y 320 px en inicio de sesión, **Manage wikis** con cada formulario abierto por separado y **My wikis**; comprobar también que **Manage assignments** y **Wiki activity** no cambian de composición ni comportamiento (SC-001, SC-004, SC-008).
- [ ] T020 Ejecutar Vitest, tipos y build desde `frontend/package.json`, y la suite Rust según `backend/Cargo.toml` y `specs/004-office-executive/quickstart.md`. Comprobar que registrar, crear o verificar no cambia asignaciones ni concede acceso (SC-009).
- [ ] T021 Obtener las capturas sintéticas del inventario y de un estado de tarea según `specs/004-office-executive/quickstart.md`. Pedir a una persona ajena al desarrollo que identifique sin ayuda vista, acción principal e indicador de operación terminada o bloqueada. Registrar sus tres respuestas sin datos personales; sin revisión humana, dejar SC-010 pendiente.
- [ ] T022 Registrar candidato, entorno y evidencia de los diez criterios en `specs/004-office-executive/tasks.md`; separar resultados pendientes de persistencia, recuperación, separación, trazabilidad e intercambio si no hay evidencia aplicable. No dar por resueltos SC-004 ni T025 de la 003 ni sustituir intercambio real por pruebas simuladas.
- [ ] T023 Actualizar `AGENTS.md` como último paso de implementación: anotar solo decisiones o convenciones transversales nuevas, una línea por decisión con referencia a la 004.

## Dependencias y orden de ejecución

- Preparación (T001–T002) → base (T003 → T004 → T005) → historias. Orden de entrega: HU1 → HU2 → HU3. HU2 reutiliza la vista de HU1 y se prueba con datos controlados; HU3 no depende de que un administrador ejecute los flujos de HU1/HU2.
- **HU1:** tras T005, T006 ∥ T007; T008 después de T006; T009 después de T007 y T008.
- **HU2:** tras T009, T010 ∥ T011; después de ambas pruebas, T012 ∥ T013; T014 después de ambas implementaciones.
- **HU3:** tras T005, T015 ∥ T016, incluso mientras se trabaja en las otras historias; T017 después de T015; T018 después de T016 y T017. Evitar solapar cambios en `App.vue` con T005.
- Cierre: T019 → T020 → T021 → T022 → T023, después de comprobar las tres historias. Una prueba pendiente se declara como tal: no se marca aprobada ni se da por completada la tarea que exige esa evidencia.

## Estrategia de implementación

Entregar primero la base y HU1 validada como MVP: inventario, acciones y formularios identificables, con cobertura del vacío y de la densidad de escritorio. Incorporar después los estados operativos de HU2 y el recorrido asignado de HU3. El MVP de HU1 no equivale a la aceptación completa de la 004.
