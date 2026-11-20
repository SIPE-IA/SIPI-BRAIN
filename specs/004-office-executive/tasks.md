---
description: "Tareas de implementación y verificación de la dirección A: Oficina ejecutiva"
---

# Tareas: SIPI-brain — Oficina ejecutiva (004)

**Entradas:** [especificación](spec.md), [plan](plan.md), [investigación](research.md), [modelo y estados](data-model.md), [contrato de interfaz](contracts/ui.md) y [guía de validación](quickstart.md).

**Formato:** `[P]` identifica tareas que pueden ejecutarse en paralelo una vez cumplidos sus prerrequisitos y sin editar los mismos archivos. `[US1]`–`[US3]` corresponden a HU1–HU3. Las rutas en las tareas son relativas a la raíz del repositorio.

**Límites:** UI en inglés. Reutilizar Vue, tipos y cliente existentes; no cambiar contratos, rutas, datos persistentes, permisos ni asignaciones. No contactar SIPI real. Para los cambios de comportamiento, la prueba focalizada falla antes de implementar; las aserciones de regresión deben seguir pasando.

## Fase 1: Preparación

- [X] T001 Registrar la línea base de Vitest y tipos con los scripts de `frontend/package.json`; usar el entorno Node fijado en el manifiesto. Dejar los resultados en `specs/004-office-executive/tasks.md`.
- [X] T002 Preparar SQLite temporal y cuentas sintéticas según `specs/004-office-executive/quickstart.md`. Comprobar primero el inventario vacío y luego preparar exactamente cinco wikis de nombre corto y un agente elegible para T009. Dejar la wiki de nombre largo para después de medir la densidad en T009. No usar datos ni credenciales reales.

## Fase 2: Base visual compartida

- [X] T003 Incorporar los WOFF2 oficiales de IBM Plex Sans, pesos 400/500/600, en `frontend/src/assets/fonts/`, y conservar la licencia en `frontend/src/assets/fonts/OFL.txt` y la procedencia en `specs/004-office-executive/research.md`. Sin CDN ni dependencia npm nueva (SC-001).
- [X] T004 Definir colores, tipografía, números tabulares donde correspondan, espaciado, estados, controles y foco de la dirección A en `frontend/src/styles/office-executive.css`; cargarlo desde `frontend/src/main.ts`. No usar el separador decorativo como única señal necesaria (FR-001, FR-007; SC-001, SC-008).
- [X] T005 Aplicar la base a cabecera, navegación e inicio de sesión en `frontend/src/App.vue` y `frontend/src/views/LoginView.vue`. Hacer visible la selección sin depender del color, jerarquizar vista sobre marca, cuenta y **Sign out**, y conservar autenticación y navegación. **Manage assignments** y **Wiki activity** solo heredan la base (FR-001, FR-002; SC-002, SC-004).

## Fase 3: HU1 — Gestionar el inventario de wikis (P1, MVP)

**Prueba independiente:** abrir **Manage wikis** con cinco wikis cortas a 1440 × 900. Ver tres filas completas en reposo. Al abrir **Create wiki**, la primera fila del inventario permanece completamente visible, sin desplazarse. No guardar ni probar conexiones. Con catálogo cargado sin wikis, ver un vacío informativo, no un error.

- [X] T006 [P] [US1] Ampliar `frontend/src/tests/wiki-admin-create.spec.ts`: distinguir carga, fallo y vacío confirmado; comprobar tres acciones identificables, los formularios **Create wiki** y **Register agent** por su nombre accesible, controles etiquetados y cero guardados con **Save wiki** incompleto (FR-003, FR-004).
- [X] T007 [P] [US1] Asegurar título de tarea y asociación de **Connection agent** en `frontend/src/views/AgentConnectionForm.vue` sin cambiar el flujo de conexión (FR-004).
- [X] T008 [US1] Reorganizar inventario, título y acciones en `frontend/src/views/WikiAdminCreateView.vue`: **Create wiki** primaria, **Register agent** y **Configure connections** secundarias; separar acciones al menos 8 px, distinguir nombre de wiki y agente, mostrar el vacío solo después de cargar, y conservar guardas y etiquetas **Wiki name** y **Agent**. Dar a los formularios **Create wiki** y **Register agent** un encabezado visible distinto y asociarlo como nombre accesible del formulario. Mantener filas cortas de 56–64 px, altura flexible para nombres largos y formularios apilados de hasta 560 px en escritorio (FR-003, FR-004; SC-002, SC-003, SC-005).
- [X] T009 [US1] Ejecutar y registrar la prueba independiente y la regresión focalizada conforme a `specs/004-office-executive/quickstart.md` (SC-002, SC-003, SC-005).

## Fase 4: HU2 — Distinguir el estado de una operación (P2)

**Prueba independiente:** con un agente sintético existente, mostrar catálogo vacío y las cuatro respuestas controladas. Probar guardados diferidos, fallidos, confirmados y confirmados con refresco fallido; no requiere completar HU1 como usuario ni contactar destinos reales.

- [X] T010 [P] [US2] Ampliar `frontend/src/tests/wiki-admin-create.spec.ts` y `frontend/src/tests/agent-onboarding-registration.spec.ts`: comprobar espera sin éxito prematuro, ausencia de duplicados, fallo, éxito y fallo posterior de refresco; comprobar que la fila confirmada permanece y que reintentar solo hace una consulta (SC-007).
- [X] T011 [P] [US2] Ampliar `frontend/src/tests/agent-onboarding-connection.spec.ts`: diferenciar consulta exitosa vacía y consulta fallida; validar `verified`, `unreachable`, `identity_unverified` y `not_testable` con los mensajes del contrato, guardado separado de la prueba, ausencia de duplicados y descarte de una respuesta obsoleta (SC-006, SC-007).
- [X] T012 [P] [US2] Mostrar estados de alta junto a cada tarea en `frontend/src/views/WikiAdminCreateView.vue`. Preservar la fila confirmada y el reintento de solo lectura; aplicar literalmente: «No iniciar solicitudes con entradas incompletas ni duplicarlas durante la espera» (FR-006, FR-007; SC-007).
- [X] T013 [P] [US2] Mostrar en `frontend/src/views/AgentConnectionForm.vue` catálogo vacío solo tras consulta exitosa, y separar espera, error, guardado confirmado y prueba de identidad. Conservar «Una prueba no se habilita si la configuración no cumple sus guardas existentes», la revisión vigente, los cuatro resultados y sus mensajes; no sugerir autorización (FR-005, FR-006, FR-007; SC-006, SC-007).
- [X] T014 [US2] Ejecutar las pruebas focalizadas y registrar la evidencia sintética de resultados, solicitudes y reintento según `specs/004-office-executive/quickstart.md` (SC-006, SC-007).

## Fase 5: HU3 — Navegar por las wikis asignadas (P3)

**Prueba independiente:** iniciar sesión con una cuenta no administradora con una wiki de nombre largo asignada y otra sin asignar. Abrir la asignada desde **My wikis** con teclado a 390 × 844 y 320 px de ancho; comprobar foco, legibilidad, ausencia de superposición y ausencia de acciones administrativas.

- [X] T015 [P] [US3] Ampliar `frontend/src/tests/auth.spec.ts` para comprobar que una cuenta no administradora solo ve y abre la wiki asignada desde **My wikis**, sin controles ni destinos administrativos; conservar la regresión de inicio y cierre de sesión (FR-008; SC-009).
- [X] T016 [P] [US3] Ejecutar las regresiones existentes de `backend/tests/authorization_regressions.rs` y `backend/tests/wiki_admin.rs` sobre denegación sin asignación y conservación de asignaciones al crear; no modificar permisos ni estas pruebas para adaptar la UI (SC-009).
- [X] T017 [US3] Aplicar la base visual al listado **My wikis** en `frontend/src/App.vue`: conservar el nombre largo legible, el orden de teclado y la señal de foco; respetar los filtros y guardas vigentes (FR-001, FR-007, FR-008; SC-004, SC-009).
- [X] T018 [US3] Después de medir la densidad en T009, crear y asignar la wiki de nombre largo para las pruebas móviles, dejar otra wiki sin asignar como control y mantener un agente elegible para abrir **Create wiki**. Ejecutar la regresión focalizada y el recorrido independiente del usuario asignado; registrar resultados según `specs/004-office-executive/quickstart.md` (SC-004, SC-009).

## Fase 6: Validación transversal y cierre de implementación

- [ ] T019 Ejecutar en Chromium y con lector de pantalla la matriz de `specs/004-office-executive/quickstart.md`: verificar la fuente efectiva, los controles de al menos 44 × 44 px, los pares de contraste, el recorrido de teclado y los avisos sin desplazar el foco. Repetir a 390 × 844 y 320 px en inicio de sesión, **Manage wikis** con cada formulario abierto por separado y **My wikis**; comprobar también que **Manage assignments** y **Wiki activity** no cambian de composición ni comportamiento (SC-001, SC-004, SC-008).
- [X] T020 Ejecutar Vitest, tipos y build desde `frontend/package.json`, y la suite Rust según `backend/Cargo.toml` y `specs/004-office-executive/quickstart.md`. Comprobar que registrar, crear o verificar no cambia asignaciones ni concede acceso (SC-009).
- [ ] T021 Obtener las capturas sintéticas del inventario y de un estado de tarea según `specs/004-office-executive/quickstart.md`. Pedir a una persona ajena al desarrollo que identifique sin ayuda vista, acción principal e indicador de operación terminada o bloqueada. Registrar sus tres respuestas sin datos personales; sin revisión humana, dejar SC-010 pendiente.
- [X] T022 Registrar candidato, entorno, resultados y evidencia disponible de los diez criterios en `specs/004-office-executive/tasks.md`. La entrega queda bloqueada si falta evidencia aplicable de persistencia, recuperación, separación, trazabilidad o intercambios permitidos y denegados, aunque concluya la validación visual. Registrar qué falta y justificar la aplicabilidad de cualquier evidencia reutilizada. No sustituir intercambio real por simulaciones ni dar por resueltos SC-004 o T025 de la 003.
- [X] T023 Actualizar `AGENTS.md` como último paso de implementación: anotar solo decisiones o convenciones transversales nuevas, una línea por decisión con referencia a la 004.

## Dependencias y orden de ejecución

- Preparación (T001–T002) → base (T003 → T004 → T005) → historias. Orden de entrega: HU1 → HU2 → HU3. HU2 reutiliza la vista de HU1 y se prueba con datos controlados; HU3 no depende de que un administrador ejecute los flujos de HU1/HU2.
- **HU1:** tras T005, T006 ∥ T007; T008 después de T006; T009 después de T007 y T008.
- **HU2:** tras T009, T010 ∥ T011; después de ambas pruebas, T012 ∥ T013; T014 después de ambas implementaciones.
- **HU3:** tras T005, T015 ∥ T016, incluso mientras se trabaja en las otras historias; T017 después de T015. T018 requiere T016, T017 y la medición de densidad de T009 antes de preparar el escenario móvil. Evitar solapar cambios en `App.vue` con T005.
- Cierre: después de comprobar las tres historias, ejecutar T019 y T020. T022 puede registrar la evidencia disponible aunque T021 siga pendiente. Sin las tres respuestas correctas y sin ayuda de una persona ajena al desarrollo, SC-010 no se aprueba y T021 permanece abierto. T023 sigue al registro de T022 como último paso de mantenimiento; no equivale a aprobar la entrega.

## Estrategia de implementación

Entregar primero la base y HU1 validada como MVP: inventario, acciones y formularios identificables, con cobertura del vacío y de la densidad de escritorio. Incorporar después los estados operativos de HU2 y el recorrido asignado de HU3. El MVP de HU1 no equivale a la aceptación completa de la 004.

## Evidencia de ejecución local

- T001: línea base Node 24.22.1; Vitest 20/20, tipos y build correctos.
- T002: Chromium y SQLite temporal en loopback; inventario inicialmente vacío, luego exactamente cinco wikis de nombre corto y un agente elegible. Solo datos sintéticos.
- T003–T005: tres WOFF2 y licencia verificados; build empaquetó los recursos locales. Estilos de cabecera y selección comprobados en Chromium.
- T006–T009: RED por ausencia del aviso de inventario vacío; GREEN con 6 pruebas focalizadas. Chromium a 1440 × 900: 5 filas, primeras 3 completas, primera completa al abrir el formulario, altura de fila de 60 px, formulario de 485 px y guardado incompleto deshabilitado.
- T010–T014: cuatro fallos RED por ausencia de avisos de espera y confusión entre fallo de consulta y catálogo vacío. Las 7 pruebas focalizadas pasaron tras el cambio; se conservaron las cuatro respuestas, el descarte de resultados obsoletos y el reintento de solo lectura.
- T015–T018: la prueba de **My wikis** preserva la consulta con la paginación existente. Chromium 390 × 844 y 320 × 844: inicio de sesión, inventario, cada formulario de administración y **My wikis** sin desbordamiento ni superposición de controles. Tab mostró foco visible y Enter abrió la wiki asignada; el servidor denegó la consulta a la wiki no asignada. Las 7 regresiones Rust focalizadas pasaron.
- T020: Vitest 23/23, comprobación de tipos y build correctos; suite Rust offline 35/35. La comprobación de loopback con SQLite temporal conservó las asignaciones durante el alta y la creación. El catálogo predeterminado no admite configuraciones no aprobadas; no se contactó ningún SIPI real.

### Aceptación del candidato local (sin commit)

| Criterio | Evidencia |
| --- | --- |
| SC-001 | Chromium confirmó IBM Plex Sans local efectivo en títulos, datos y botones, los colores base y las cifras tabulares de actividad; cero peticiones externas. |
| SC-002 | Vista activa subrayada además del color; título de 28 px por encima de la marca, con acción primaria rellena y 8 px de separación. |
| SC-003 | Cinco filas cortas de 60 px; tres completas en reposo y primera completa con el formulario abierto, a 1440 × 900. |
| SC-004 | Comprobaciones de ancho, superposición y nombre largo a 390 y 320 px en las superficies y formularios previstos. |
| SC-005 | Los formularios tienen nombre accesible; formulario de creación de 485 px en escritorio; guardado incompleto deshabilitado y sin mutación. |
| SC-006 | Catálogo vacío real en loopback; consulta fallida y cuatro respuestas de prueba distinguidas por texto en Vitest. |
| SC-007 | Vitest comprobó guardados demorados, fallidos, confirmados y confirmados con fallo de refresco; sin duplicación y sin repetir la escritura al refrescar. |
| SC-008 | Parcial: comprobados los pares de contraste seleccionados, dimensiones mínimas de controles visibles y recorridos de teclado muestreados. Falta el recorrido exhaustivo y comprobar anuncios con un lector de pantalla. T019 queda abierta. |
| SC-009 | Usuario no administrador sin destinos administrativos; acceso solo a wiki asignada, denegación real de la no asignada y regresiones Rust correctas. |
| SC-010 | Pendiente: se capturaron inventario y conexión bloqueada en una sesión sintética. Faltan las tres respuestas correctas sin ayuda de una persona ajena al desarrollo; T021 queda abierta. |

**Estado de entrega:** bloqueada. La separación se observó en loopback y los datos sintéticos se recuperaron tras reiniciar el servidor; falta consolidar evidencia constitucional aplicable al candidato, en particular trazabilidad e intercambios permitidos y denegados. Ninguna prueba simulada acredita un intercambio real. SC-004 y T025 de la 003 siguen pendientes.

- T023: documentadas en AGENTS.md la fuente local, la ubicación de la base visual y la distinción de estados de lectura/guardado. No equivale a aprobar la entrega.
