# Quickstart: piloto Rust + Vue 3 + TypeScript

**Estado actual**: el piloto local y el núcleo sintético de US6 suman **79 de 85 tareas verificadas** con datos ficticios, según la evidencia en [tasks.md](tasks.md). El flujo real de `SC-002` (`T036`–`T038`, `T052`) y los acuerdos/aceptación real con SIPI Nexus (`T084`–`T085`) siguen bloqueados; no se habilitan datos ni servicios reales.

Fuentes de alcance: [AGENTS.md](../../AGENTS.md), [spec.md](spec.md). Diseño: [plan.md](plan.md), [data-model.md](data-model.md), contratos de [aplicación](contracts/application.md), [intercambio](contracts/agent-exchange.md), [capas DepthWiki](contracts/depthwiki.md) y [SIPI Nexus](contracts/nexus-context-exchange.md).

## 1. Prerrequisitos locales

- Windows; Rust/Cargo 1.98.0 fijado en backend/rust-toolchain.toml y Node 24.22.1/npm 11.19.1 comprobados con builds reales. Es una versión probada, no una afirmación del mínimo compatible de toda la aplicación.
- Manifiestos y lockfiles entregados: backend/Cargo.toml + Cargo.lock; frontend/package.json + package-lock.json. Versiones compatibles de SQLx, sesiones y almacén según [research.md](research.md).
- Cuenta Windows de confianza; datos de prueba únicamente. Las cuentas de aplicación no aíslan frente a procesos con acceso equivalente a la base o bóveda del sistema.
- Directorio de datos privado por defecto `%LOCALAPPDATA%\SIPECOM\SIPI-brain\pilot`, seleccionable con SIPIBRAIN_DATA_DIR. No carpeta de red ni sincronizada. No publicar backend/UI en LAN.
- La creación de secretos ficticios está desactivada por defecto. En Windows, iniciar el piloto con `SIPIBRAIN_ENABLE_WINDOWS_VAULT=1` para usar **Create local secret** con una cuenta de programador. No existe alternativa de almacenamiento, lectura ni borrado en la aplicación. El valor no vuelve a aparecer después del envío.
- Para aceptación real SC-002: contratos/direcciones/puertos/identidades y sesión de prueba autorizada de Insight y Estimador, más mediador disponible y verificable. No escanear para obtenerlos.

## 2. Compilación y preparación

Desde la raíz del proyecto, PowerShell:

```powershell
npm --prefix frontend ci
npm --prefix frontend run typecheck
npm --prefix frontend run build
cargo build --manifest-path backend/Cargo.toml --locked
cargo run --manifest-path backend/Cargo.toml -- init-db
cargo run --manifest-path backend/Cargo.toml -- bootstrap-admin
cargo run --manifest-path backend/Cargo.toml -- create-user --username dev-one
cargo run --manifest-path backend/Cargo.toml -- create-user --username dev-two
cargo run --manifest-path backend/Cargo.toml -- seed-pilot --synthetic
cargo run --manifest-path backend/Cargo.toml -- serve --bind 127.0.0.1:8080 --static-dir frontend/dist
```

Todos los subcomandos anteriores están implementados. seed-pilot exige `--synthetic`, no crea contraseñas conocidas, no asigna automáticamente acceso a usuarios y no sobrescribe aportaciones editadas. El proceso resuelve static-dir desde el directorio de trabajo de la invocación, no desde una carpeta supuesta. Contraseñas interactivas, sin valores predeterminados ni argumentos sensibles.

La siembra informa identificadores estables: wikis `pilot-insight` / `pilot-estimador`, proyectos `pilot-project-alfa` / `pilot-project-beta`, clientes `pilot-client-alfa` / `pilot-client-beta`. Usarlos en los campos de asociación y búsqueda; no se deducen por nombre. En el índice de conocimiento, combinar texto e identificadores de agente, cliente o proyecto y pulsar **Search**. **Clear filters** vuelve al índice sin filtros de la misma wiki. Una búsqueda sin coincidencias muestra una lista vacía.

8080 es el puerto local predeterminado de SIPI-brain, no el puerto de los otros agentes. La aplicación sirve Vue y `/api` en el mismo origen. El administrador asigna wikis a los programadores y su propio acceso a las que deba revisar; el backend valida esas asignaciones. El piloto HTTP admite solo datos sintéticos; no publicar en LAN ni introducir información real sensible.

### Desarrollo desacoplado, sin CORS general

En una terminal, backend con el bind anterior. En otra:

```powershell
npm --prefix frontend run dev -- --host 127.0.0.1
```

Vite tiene proxy `/api` a 127.0.0.1:8080. Para admitir las mutaciones desde Vite, iniciar el backend con `SIPIBRAIN_DEV_ORIGIN=http://127.0.0.1:5173` (o `http://localhost:5173`, exactamente). `SIPIBRAIN_ORIGIN` permite fijar el origen principal local exacto sin barra final; por defecto deriva del listener. No CORS general. La excepción HTTP/cookie sin Secure es exclusivamente sintética; no extrapolar a datos reales o producción.

## 3. Datos y escenarios

Crear dos wikis, Insight y Estimador. Proyecto Alfa/Cliente Alfa: RFD-001, RFD-002 y RFD-003 en Insight, tres requerimientos funcionales independientes; nota de estimación en Estimador. Proyecto Beta/Cliente Beta: RFD-004 distinto. Añadir clientes homónimos con IDs diferentes. No son formatos obligatorios ni datos reales.

| Caso | Acción | Resultado obligatorio |
|---|---|---|
| SC-001 | Guardar fuente y conocimiento, reiniciar backend y frontend | Mismo contenido y asociaciones; original inmutable |
| Asignación/SC-006 | Programador solo con Estimador intenta buscar/leer/escribir Insight manipulando API, no solo UI | Denegación sin filtración ni cambios; permitido sobre su wiki |
| Sesión/CSRF | Login/logout y mutación sin token u Origin válido | Rotación/invalidez de sesión; mutación rechazada sin cambios |
| Colaboración | Dos programadores asignados aportan prompts distintos | Ambos registros y autorías, sin mezclar wikis |
| SC-003/004 | Buscar RFD por cliente, agente y frase; luego inexistente | Mismo RFD con procedencia; ausencia explícita sin inventar |
| LLMwiki | Crear conocimiento con fuentes/referencias y revisión humana | Original intacto, índice y eventos; contenido no concede permisos |
| SC-007 | Dos ediciones desde la misma base; guardar y reiniciar | Ambas propuestas conservadas y pendientes, sin ganador automático |
| Administrador | Resolver manualmente; repetir con generación obsoleta y con usuario no administrador | Resolución trazable; rechazos sin perder candidatas ni alterar permisos |
| Idempotencia | Repetir mismo submission_id/autor/cuerpo | No se crea una tercera propuesta |
| SC-005 | Crear valor ficticio único y reabrir, probar duplicado/fallo/interrupción | Persistencia solo en bóveda local; sin eco en JSON/UI/log/SQLite/contexto; indeterminate si no se conoce el resultado |
| Frontera Vue | Mostrar texto con HTML/script como dato y provocar error de creación de secreto | Nada se ejecuta; el valor no queda en consola, estado persistente o respuesta |
| Mediación denegada | Puerto accesible con mediador ausente/denegado | Cero contenido ajeno; conexión no equivale a intercambio |
| SC-008 (US6 — sintético verificado; real bloqueado) | Compartimentos A, B, C y D bajo una wiki; autorizar solo `a1` de A (no `a2`, B, C ni capas DepthWiki); validar señal «listo», entrega, respuesta mixta con `global_patterns` y recibo firmado de Estimador | Solo viaja la proyección exacta de `a1`; respuesta mixta o conversación cerrada rechazada; `2xx`/`delivered` no confirman; solo recibo verificable de Estimador avanza a `confirmed` (sintético local verificado en `T068`–`T073`, `T083`; real bloqueado en `T084`–`T085`) |
| SC-009 (US6 — verificado local) | Guardar experiencia privada del agente propietario vinculada a empresa A, reiniciar SQLite e iniciar otra conversación | El propietario la recupera en tarea autorizada de A; otro agente y el propio propietario en tarea de B reciben cero resultados (verificado en `T074`–`T077`, `T083`) |
| SC-010 (US6 — verificado local) | Registrar un candidato generalizado aprobado, uno pendiente y uno con información privada; consultar `DepthWiki global` | Solo se devuelve el patrón aprobado; cero candidatos pendientes o privados y cero referencias que revelen origen privado o empresa (verificado en `T078`–`T083`) |

## 4. Comprobaciones automatizadas

Entorno comprobado: Rust/Cargo 1.98.0, Node 24.22.1 y npm 11.19.1; versiones resueltas en `backend/Cargo.lock` y `frontend/package-lock.json`. `typecheck` usa vue-tsc; `test` usa Vitest y `build` usa Vite. Las pruebas de continuidad e intercambio interno requieren la feature `spec001-exchange-contract`; no conectan agentes reales.

```powershell
$env:SIPIBRAIN_TEST_DATA_DIR = Join-Path ([System.IO.Path]::GetTempPath()) ("sipibrain-tests-" + [guid]::NewGuid().ToString('N'))
cargo fmt --manifest-path backend/Cargo.toml --all -- --check
cargo clippy --manifest-path backend/Cargo.toml --offline --locked --all-targets --features spec001-exchange-contract -- -D warnings
cargo test --manifest-path backend/Cargo.toml --offline --locked --features spec001-exchange-contract --no-fail-fast
npm --prefix frontend run typecheck
npm --prefix frontend run test -- --run --pool=threads --maxWorkers=1
npm --prefix frontend run build
```

Las pruebas Rust usan SQLite en archivo temporal y conexiones SQLx independientes para concurrencia; nunca la base habitual del piloto. La suite ordinaria usa dobles y no contacta servicios ni bóveda reales. La comprobación separada en Chromium sirvió Vue compilado sobre Rust local, abrió la misma SQLite ficticia tras reiniciar y verificó las rutas y resultados indicados en [tasks.md](tasks.md). La mediación ausente y los fallos de bóveda ambiguos se prueban con dobles; no son evidencia de sistemas reales.

Prueba Windows separada y explícita, con target/nombre ficticio exclusivo y pruebas marcadas para no ejecutarse por defecto:

```powershell
$env:SIPIBRAIN_ENABLE_WINDOWS_VAULT = '1'
cargo test --manifest-path backend/Cargo.toml --offline --locked --test windows_vault -- --ignored
Remove-Item Env:SIPIBRAIN_ENABLE_WINDOWS_VAULT
```

El caso Windows ejecutó una prueba: comprobó persistencia al volver a abrir el adaptador, rechazo de sobrescritura y borrado únicamente de su propio fixture. También se comprobó creación y rechazo desde la interfaz sobre un proceso local, sin el valor ficticio en respuestas, búsquedas, SQLite ni logs inspeccionados y sin solicitudes salientes en el flujo. No acredita protección frente a otra aplicación con la misma cuenta Windows, uso de valores reales ni prevención de pegado accidental.

## 5. Integración real — no reemplazable por mocks

Después de recibir los contratos reales, configurar SIPIBRAIN_LIVE_CONFIG con una ruta aprobada de destinos, protocolos, puertos y referencias de autorización, sin credenciales en texto. Adaptadores deshabilitados por defecto y sin reutilizar sesiones ambientales.

```powershell
cargo test --manifest-path backend/Cargo.toml --test live_agents -- --ignored
```

La invocación expresa requiere configuración y autorización, y falla/declara bloqueo si faltan; no se omite silenciosamente. Comprobar número de casos ejecutados y evidencia, no solo código de salida.

1. Respuesta e identidad de ambos servicios en sus puertos configurados, sin escaneo.
2. Conversación nueva en Estimador; solicitar antecedentes de Alfa.
3. Comprobar que la solicitud queda pendiente sin datos de Insight. Intentar decidir con otra cuenta administradora: se rechaza sin cambiar estado ni entregar datos. Aprobar desde la interfaz con la cuenta designada. Con mediación válida, observar RFD-001/002/003 desde Insight en la misma conversación de Estimador que inició la solicitud, más su nota propia, sin repetir la solicitud ni reintroducir antecedentes.
4. RFD-004 de Beta excluido; proyectos/procedencia intactos; recibo sin secretos.
5. Con una solicitud separada, denegar desde la cuenta designada y comprobar que no hay entrega. Con mediador ausente tampoco hay datos ajenos aunque el puerto responda.
6. Medir tiempo con dispositivo/volumen documentados; el minuto propuesto no es un umbral aprobado.

Sin contratos, servicios y mediador, SC-002 queda **bloqueado/no ejecutado**, no PASS. Los secretos reales siguen bloqueados por las políticas pendientes, no se habilitan por usar Rust ni almacenamiento del sistema.

## 6. Evidencia

Registrar versiones/lockfiles, entorno, comandos, código de salida y casos aprobados/fallidos/no ejecutados con referencias sanitizadas. Comparar hash del estado de negocio antes/después de rechazos; los eventos de denegación pueden crecer sin cambiar propuestas o permisos. No guardar cuerpos de secretos, volcados, credenciales o capturas con valores.

Resultado comprobado local (piloto + núcleo sintético US6; ver detalle por tarea en [tasks.md](tasks.md)): `cargo fmt --check` y `cargo clippy --offline --locked --all-targets --features spec001-exchange-contract -- -D warnings` salida 0; suite Rust completa con feature **70 ejecutadas, 70 aprobadas, 1 ignorada** (`windows_vault`, ejecutada aparte con `SIPIBRAIN_ENABLE_WINDOWS_VAULT=1` y resultado **1/1 PASS** con limpieza de su fixture), incluyendo `company_compartments` (2/2), `nexus_exchange` (2/2), `private_depthwiki` (1/1 tras reinicio SQLite) y `global_depthwiki` (2/2, incluida ausencia del señuelo secreto en las tres capas); frontend `vue-tsc --noEmit`, `vite build` y **Vitest 17/17** (6 archivos con `--pool=threads --maxWorkers=1`, incluido `global_patterns.spec.ts`), salida 0. Flujo Chromium + API local del piloto verificado en dos ejecuciones separadas por reinicio.

Servicios reales y aceptación `SC-002` (`T036`–`T038`, `T052`) y la aceptación real conjunta con SIPI Nexus/Estimador (`T084`–`T085`, `SC-008` real) siguen **bloqueados / no ejecutados**. La aprobación manual desde la interfaz vinculada a servicios reales y las políticas operativas SIPECOM permanecen pendientes. Cuatro advertencias npm moderadas transitivas del entorno de desarrollo no tienen corrección compatible automática y no se declaran resueltas. La revisión nativa se registra por separado y no se infiere de pruebas funcionales.
