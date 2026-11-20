# Quickstart: validación de Oficina ejecutiva

**Estado:** guía para el candidato implementado; no se ejecutó durante la planificación. No utilizar cuentas, wikis, identidades, credenciales ni destinos reales. Las pruebas de esta feature no aprueban SC-004 ni T025 de la 003.

## Preparar el entorno local

Usar Node según `frontend/package.json`, Rust fijado en `backend/rust-toolchain.toml`, Chromium de escritorio y un lector de pantalla disponible. En PowerShell, desde la raíz, con los puertos locales libres:

```powershell
$env:SIPIBRAIN_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ("sipibrain-004-" + [guid]::NewGuid())
if (Test-Path Env:SIPIBRAIN_LOCAL_FIXTURE_CATALOG) { throw 'Use a terminal without a fixture catalog for the default run.' }
npm --prefix frontend ci
npm --prefix frontend run build
cargo run --manifest-path backend/Cargo.toml --locked -- init-db
cargo run --manifest-path backend/Cargo.toml --locked -- bootstrap-admin
cargo run --manifest-path backend/Cargo.toml --locked -- create-user --username dev-office
cargo run --manifest-path backend/Cargo.toml --locked -- serve --bind 127.0.0.1:8080 --static-dir frontend/dist
```

1. Abrir `http://127.0.0.1:8080` e iniciar sesión como administrador de prueba. Antes de crear wikis, comprobar el inventario vacío.
2. Desde **Register agent** y **Create wiki**, preparar exactamente cinco wikis de nombre corto, cada una con su propio agente sintético. Registrar un agente extra sin wiki para poder abrir **Create wiki** al medir la densidad de SC-003.
3. Solo después de medir la densidad de SC-003, usar ese agente para crear una wiki con un nombre sintético largo y registrar otro agente elegible para poder abrir **Create wiki** en móvil. Asignar la wiki larga al usuario sintético mediante **Manage assignments**; dejar otra wiki sin asignar como control negativo. Usar una sesión privada separada para **My wikis**.
4. Detener el servidor con Ctrl+C al terminar. Conservar solo evidencia sintética; no registrar contraseñas, tokens ni datos reales.

## Comprobaciones automatizadas

```powershell
npm --prefix frontend run test -- --run
npm --prefix frontend run typecheck
cargo test --manifest-path backend/Cargo.toml --locked
```

Ampliar las pruebas Vitest de alta, conexión y autenticación con respuestas controladas: catálogo vacío exitoso frente a consulta fallida; los cuatro resultados del [contrato visual](contracts/ui.md); guardado pendiente, fallido, confirmado y confirmado con fallo de refresco. Contar solicitudes: una mutación como máximo durante la espera y ningún nuevo guardado al reintentar la lectura. Comprobar que las respuestas obsoletas siguen descartándose y que la regresión Rust conserva el rechazo de acceso sin asignación. Para repetir casos de conexión en navegador, usar únicamente el [doble optativo en loopback de la 003](../003-admin-agent-onboarding/quickstart.md#doble-local-optativo-para-el-panel); no reemplaza la aserción de Vitest para una respuesta `not_testable`.

## Matriz de aceptación

| SC de la 004 | Acción y evidencia esperada |
| --- | --- |
| SC-001 / SC-002 | Inspeccionar colores, pesos reales de la fuente cargada y cifras tabulares donde existan. Confirmar señal no cromática de vista activa, título dominante, separación de 8 px y acción primaria distinguible. |
| SC-003 | A 1440 × 900 y con cinco nombres cortos, medir filas de 56–64 px y comprobar tres filas enteras en reposo. Con **Create wiki** abierto, la primera fila del inventario permanece completamente visible, sin desplazarse. Confirmar jerarquía wiki/agente. |
| SC-004 | A 390 × 844 y 320 px de ancho, recorrer inicio de sesión, **Manage wikis** con cada uno de sus tres flujos abiertos por separado y **My wikis**. Comprobar ancho de página sin desbordamiento, ausencia de superposición, nombre largo legible donde aparezca y acciones alcanzables. |
| SC-005 | Identificar título y etiquetas de cada formulario. Medir ancho máximo de 560 px en los apilados de escritorio. Comprobar que **Save wiki** incompleto es reconocible como deshabilitado y no envía una mutación. |
| SC-006 / SC-007 | Usar catálogo vacío y dobles. Contrastar ausencia de destinos, error de consulta, resultados de identidad y estados de guardado. Tras el fallo de refresco, el guardado sigue confirmado y el reintento no duplica la mutación. |
| SC-008 | Medir los pares de contraste sobre el fondo real y los objetivos ≥44 × 44 px. Recorrer cada control habilitado con Tab/Mayús+Tab y activarlo con teclado según su control. Con lector de pantalla, comprobar que se anuncian cambios relevantes sin mover el foco al aviso. |
| SC-009 | Como usuario sin rol administrador, abrir la wiki asignada y verificar que no aparece la otra ni se ofrecen controles administrativos. Comparar asignaciones antes y después de las operaciones administrativas y revisar la regresión de denegación de acceso. |
| SC-010 | Mostrar las capturas sintéticas del inventario y de un estado de tarea a una persona ajena al desarrollo. Sin darle pistas, pedirle que identifique la vista, su acción primaria y si la operación terminó o está bloqueada. Registrar las tres respuestas sin datos personales. |

Registrar por criterio el candidato, el entorno, el resultado observado y la referencia de evidencia, aunque SC-010 siga pendiente. Sin las tres respuestas correctas y sin ayuda de una persona ajena al desarrollo, no marcar SC-010 como aprobado.

**Bloqueo de entrega:** si falta evidencia aplicable al candidato de persistencia, recuperación, separación, trazabilidad o intercambios permitidos y denegados, registrar qué falta y no aprobar la entrega, aunque la validación visual haya concluido. Justificar la aplicabilidad de cualquier evidencia reutilizada. Ni una captura ni un doble acreditan intercambio real.
