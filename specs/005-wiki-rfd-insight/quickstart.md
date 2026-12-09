# Guía de validación — piloto 005

**Estado:** piloto local parcial verificado con Insight real y datos sintéticos: identidad por mTLS, guardado y recuperación sin historial. Véase la [repetición en los repositorios originales](#repetición-en-los-repositorios-originales) y el [estado por tarea](tasks.md). CA5 completa y el cierre constitucional siguen pendientes.

## Preflight T001 — 2026-11-21

- LLMwiki: carpeta principal en `codex/004-office-executive` (`893d02c`), con cambios preexistentes. La rama de la 005 está en `257346f`. Una simulación de la actualización del índice y el árbol de trabajo hacia la 005 rechazó la operación por cambios locales en `AGENTS.md`; no se cambió de rama ni se movieron esos cambios.
- SIPI Insight: checkout local en `749261a`, con cambios y archivos sin seguimiento en módulos que necesitan T007 y T011. No se escribieron archivos en ese repositorio ni se conectó el agente real.
- Herramientas comprobadas: Rust y Cargo 1.98.0 en el canal local `stable`, compatible con `backend/rust-toolchain.toml`; el alias fijado `1.98.0` no figura como toolchain instalado. Python 3.13.5 cumple el mínimo 3.12 de `apps/agents/sipi-insight/pyproject.toml`; entorno local con pytest 9.2.0 y uv 0.12.5.
- En ese momento solo se había completado el preflight.

## Resultado del MVP controlado — 2026-11-21

- T002–T011: Rust con SQLite temporal; Insight con cerebro sintético y `MockTransport`. No se conectaron los servicios entre sí ni se usaron credenciales reales.
- RED: el contrato Rust devolvía 403 en vez de 401 y, tras autorizar el ámbito, 501 en vez de validar el guardado. Pytest no podía importar el adaptador todavía inexistente.
- GREEN: `cargo +stable test --locked --offline --manifest-path backend/Cargo.toml --test insight_memory_contract`, 5/5; suite Rust completa, 40/40; `wiki_contract`, 4/4 tanto en la base `257346f` como en el candidato. Pytest local con `PYTHONPATH` al `src`, `-B -m pytest -p no:cacheprovider -q` sobre `test_memoria_llmwiki.py` y `test_herramientas.py`, 8/8.
- Verificación independiente: Rust 6/6 (incluidos dos sondeos), Insight 4/4. El sondeo concurrente de reintentos y revocación quedó como prueba de regresión.
- Límite: la lectura humana anterior conserva su autorización por wiki. El candidato no acredita CA3 completo ni debe usarse con datos reales. HU2/HU3, CA5 y el cierre constitucional siguen pendientes.
- Stash local `4d0885e37410b35fedde1197501048339f659090`: conserva los 31 archivos ajenos a la 005.
- Refuerzo posterior de la 005: `0010_insight_technical_author.sql` agrega la designación explícita e inmutable del autor técnico sin reescribir `0009`. Se prueba vinculación, rechazo de cuentas humanas inactivas y rechazo de una activación directa. El guardado admite de 1 a 32 referencias distintas y las valida por wiki y proyecto en una consulta. La regresión previa al arreglo falló en la vinculación de una cuenta humana inactiva y en el rechazo antes del bloqueo de escritura. Suite Rust tras el refuerzo: 42/42, contrato focalizado: 7/7. El verificador real sigue pendiente.

## Evidencia controlada de HU2 (T012–T015)

- RED: las dos pruebas Rust recibían 404 sin la ruta de contexto; las dos pruebas nuevas de Insight fallaban porque la conversación nueva no recibía antecedentes.
- GREEN: `insight_memory_continuity` 2/2, `insight_memory_contract` 7/7 y suite Rust 44/44 (`cargo +stable test --locked --offline --manifest-path backend/Cargo.toml`). Pytest del agente sintético y sus herramientas: 10/10.
- LLMwiki recuperó una decisión confirmada tras reabrir el mismo archivo SQLite y excluyó otras wikis, clientes, proyectos, supuestos, conflictos y registros con fuentes fuera de ámbito. La lectura autorizada devolvió `preguntas_pendientes: []`; la denegación y el fallo no lo hicieron. El permiso de escritura no concedió lectura ni viceversa.
- En Insight se usó un transporte simulado: una petición nueva, sin historial, usó el antecedente del ámbito autorizado como dato, sin añadir el contenido guardado a las instrucciones. Vacío, denegación y fallo dieron resultados distintos.
- No se ejecutó una integración entre procesos ni se conectó SIPI Insight real. Citas verificables en el RFD, persistencia de preguntas y aceptación real (CA5) quedan pendientes.

## Preparar la prueba controlada

- Desde la carpeta principal de SIPI-brain, usar el Rust fijado en `backend/rust-toolchain.toml`; desde el checkout local de Insight, usar el Python declarado para el agente. Usar directorio temporal, SQLite en archivo y un agente/credencial **sintéticos** en el arnés, sin servicios o cuentas reales.
- Sembrar dos proyectos del mismo cliente, un proyecto homónimo de otro cliente, otra wiki, una pareja de fuentes con sustitución explícita, una contradicción autorizada sin sustitución, una pregunta pendiente y un comprobante sintético de modelo/tokens. Configurar permisos de lectura y escritura por separado.
- Una vez implementadas las suites de 005, ejecutar estos comandos. Las suites de contrato y continuidad ya cubren HU1 y HU2 en el entorno controlado.

```powershell
# Desde la raíz de SIPI-brain, con dependencias previamente disponibles.
Push-Location backend
cargo test --locked --offline --test insight_memory_contract
cargo test --locked --offline --test insight_memory_continuity
cargo test --locked --offline --test wiki_contract --test authorization_regressions --test conflicts
Pop-Location

# Desde la raíz de SIPI Insight, con el entorno de prueba instalado.
uv run --offline pytest apps/agents/sipi-insight/tests/test_memoria_llmwiki.py
```

## Escenarios y resultados esperados

| Criterio | Comprobación | Resultado esperado |
| --- | --- | --- |
| CA1–CA2 | Guardar durante un RFD, cerrar la conversación, reabrir el almacén local con el mismo archivo y crear otra conversación sin historial. | El agente propone el guardado sin confirmación manual. Recupera hecho/decisión, cita fuente/revisión y no solicita el antecedente de nuevo. |
| CA3 | Repetir con otro proyecto, cliente homónimo, otra wiki, permiso revocado y una referencia fuera de ámbito. Comparar estados antes/después de un rechazo. | Cero contenido ajeno, cero escrituras y cero señal de existencia al denegar. Probar para citas y uso: permiso humano concedido para el ámbito, permiso solo para otro proyecto de la misma wiki y nueva solicitud tras revocación. Solo el primer caso permite la lectura. |
| CA4 | Probar consulta vacía, fallo de consulta y pérdida de respuesta tras guardar; repetir el mismo envío. | Estados distintos y ningún éxito inventado; como máximo un guardado. En HU2, verificar `preguntas_pendientes: []` en una lectura autorizada exitosa, antes de conectar el almacenamiento de preguntas; una denegación o fallo devuelve error, no esa lista. |
| CA6 | Probar fuente autorizada que identifica la decisión y explicita el cambio con base aún vigente, fuente no autorizada, contradicción sin sustitución explícita y base desactualizada. | Solo una sustitución válida cambia la vigencia. Tras una contradicción autorizada, reabrir el mismo almacén e iniciar una conversación sin historial: la disputa permanece visible, ambas fuentes se conservan y el RFD no presenta la decisión como confirmada. La fuente no autorizada y la base desactualizada no registran disputa ni cambian datos. |
| CA7 | Guardar una pregunta y abrir una conversación nueva en el mismo ámbito y otra en distinto proyecto. | En HU4, el mismo campo `preguntas_pendientes` contiene la pregunta en el ámbito correcto, no como hecho ni en el otro proyecto. |
| CA8 | Contrastar una tarea de uso observado con otra de uso incompleto. | Coinciden ámbito, modelo y tokens del comprobante; lo no acreditado figura como «No disponible». |

## Ejecutar el piloto real (CA5)

1. Cerrar PA1: identificar entorno, destino, operación y credencial/canal autorizado explícitamente; comprobar la verificación 003/SC-004 y el permiso separado de lectura/escritura en la wiki y ámbito de la 005. Sin estos insumos no contactar el destino.
2. Con la instancia real y datos autorizados, ejecutar CA1, CA2 y CA6–CA8. Elegir una ejecución con modelo y total comprobables; comprobar la cita con una persona revisora autorizada. No reutilizar el historial de la primera conversación.
3. Anotar fecha, entorno, resultado por CA y referencias sanitizadas a los comprobantes, sin secretos, contenido de clientes ni tokens de autenticación. Si algún paso no se ejecutó o solo hubo un doble, CA5 queda pendiente.

## Cierre constitucional separado de CA5

Vincular la evidencia aplicable de intercambio mediado **permitido y denegado** de la 001 ([T038](../001-sipibrain-collective-memory/tasks.md)). Si no está disponible, anotar «Cierre constitucional pendiente». No bloquear las pruebas controladas ni omitir un resultado de CA5 ya obtenido. No implementar ni ejecutar intercambio entre wikis como parte de la 005.

## Piloto aislado de identidad, 2026-11-23

La [guía de la 003](../003-admin-agent-onboarding/quickstart.md#piloto-local-mtls-2026-11-23) registra la evidencia de identidad y sus pendientes formales. Esta sección registra el alcance y las pruebas de memoria de la 005.

El usuario autorizó mTLS en loopback para una copia aislada, sin publicar, compartir secretos ni usar tráfico externo. Con una CA y certificados desechables, el panel de LLMwiki informó «Connection verified.» al comprobar la instancia real de Insight registrada como insight-local. La API rechazó una identidad distinta frente al catálogo y el transporte rechazó la huella incorrecta y la ausencia de certificado de cliente. Puertos efímeros en 127.0.0.1, SQLite temporal, cuenta administrativa temporal y sin acceso a contenido al verificar. El resultado acredita la conexión del piloto, no acceso a memoria. Para la llamada inversa, el ámbito autorizado está limitado a la wiki de insight-local y al cliente/proyecto sintético client-a/project-a con la fuente source-a; se deben comprobar por separado los permisos de lectura y escritura.

### Guardado y conversación nueva sin historial

El piloto del 2026-11-23 ejecutó Insight y LLMwiki en procesos reales en loopback. El puerto de memoria comprueba el certificado cliente por CA y huella; el principal se pasa al verificador Rust por tuberías anónimas y la autorización sigue en SQLite. El modo piloto de Insight se activa explícitamente y exige una CA de operador separada para aceptar pedidos. La ruta normal no cambia. El modelo se ejecutó en Ollama local, sin descargar modelos ni usar un proveedor remoto.

La primera instancia guardó una decisión de 17 minutos. Se detuvo y se levantó otra con tarea distinta: recibió únicamente la solicitud para continuar el RFD, sin el historial ni el valor, recuperó 17 minutos y citó source-a. Se cotejó un único registro/revisión en LLMwiki. Se rechazaron la ausencia de certificado, el certificado de la misma CA con huella distinta, el permiso de lectura revocado y el operador sin certificado. La cuenta, el SQLite y los certificados desechables se destruyeron al finalizar la prueba.

Para reproducir desde la raíz de LLMwiki, se necesita el modelo qwen2.5-coder:1.5b ya cacheado, Python con las dependencias locales de Insight y OpenSSL local. Compilar con cargo +stable build --locked --offline --manifest-path backend/Cargo.toml; definir SIPI_MTLS_TEST_INSIGHT_SRC con la ruta absoluta al directorio src del agente en el repositorio de Insight. Ejecutar python -B tests/test_offline_agent_memory_e2e.py seguido de la ruta del binario. La prueba crea sus propios directorios temporales y detiene los procesos que lanzó. No se acredita la aceptación CA5 completa: este recorrido comprueba únicamente la identidad del piloto y el guardado/continuidad pedidos, no las demás historias de 005.

### Repetición en los repositorios originales

Se aplicaron los cambios acotados del piloto sin hacer commits ni modificar el índice de Git. Las referencias de partida fueron 257346f (LLMwiki) y 749261a (Insight). La compilación y las pruebas se ejecutaron a partir de esos dos árboles de trabajo, con puertos de loopback, un modelo ya cacheado, datos sintéticos y credenciales desechables.

El panel volvió a verificar la conexión y la prueba de memoria rechazó certificados ausentes o no autorizados y una lectura sin permiso. Insight guardó una decisión y otra instancia, con tarea diferente y sin historial, recuperó los 17 minutos y citó source-a. SQLite confirmó una sola revisión: e919581c-b662-439b-9bfa-eae6176e7d0c. Rust: 49 pruebas aprobadas; Insight: 19 aprobadas (un aviso de obsolescencia de Starlette). Estos resultados no amplían el alcance a CA5 completa.

## Evidencia controlada en LLMwiki de HU3, HU4 y HU5 (2026-12-08)

- **Migración aditiva**: `backend/migrations/0021_insight_memory_hu3_hu4.sql` (siguiente numeración libre tras `0020`, sin editar migraciones aplicadas) añade `insight_human_project_permissions`, `insight_pending_questions`, `insight_decision_disputes` e `insight_revision_submissions`.
- **Rutas implementadas en LLMwiki**:
  - Servicio (`backend/src/insight_memory.rs` + `local_memory_stdio.rs`): `GET /records/{record_id}` (HU3), `POST /records/{record_id}/revisions` y `POST /pending-questions` (HU4), `PUT /tasks/{task_id}/usage` (HU5), y `GET /context` extendido con `preguntas_pendientes` persistidas y `disputas` separadas de `antecedentes`.
  - Revisión humana (`backend/src/api.rs` + `frontend/src/components/InsightTaskUsage.vue`): `GET /api/wikis/{wiki_id}/insight-citations/{record_id}` y `GET /api/wikis/{wiki_id}/insight-tasks/{task_id}/usage` con sesión, asignación de wiki y permiso exacto por proyecto (`insight_human_project_permissions`) con denegación uniforme `404`.
- **Suites ejecutadas y aprobadas (SQLite descartable)**:
  - `cargo test --manifest-path backend/Cargo.toml --test insight_memory_contract --test insight_memory_continuity --test local_memory_stdio`: **PASS** (`10/10` contrato HU1–HU5, `2/2` continuidad, `2/2` stdio).
  - `cargo test --manifest-path backend/Cargo.toml --test wiki_contract --test authorization_regressions --test conflicts`: **PASS** (`4/4` wiki_contract, `3/3` authorization_regressions, `2/2` conflicts).
  - `vue-tsc -p frontend/tsconfig.json --noEmit`: **PASS** (`0` errores).
  - `vitest run --maxWorkers=2` (desde `frontend/`): **PASS** (`15/15` archivos, `40/40` pruebas; incluye `insight-task-usage.spec.ts` `2/2`).
  - `vite build frontend`: **PASS** (`59 modules transformed`).
- **Pendientes fuera de LLMwiki / cierre formal**:
  - Integración en el repositorio separado `sipe-sipi-insight` (`T017`, `T019`, `T021`, `T024`, `T026`, `T028`).
  - Puerta externa formal `PA1` (`T032`–`T033`), aceptación `CA5` completa con SIPI Insight real (`T034`) y cierre constitucional ligado a `001/T038` (`T035`).

## Verificación independiente de autorización y concurrencia (T031, 2026-12-09)

Auditoría adversaria independiente ejecutada sobre `backend/src/insight_memory.rs`, `backend/src/local_memory_stdio.rs`, `backend/src/api.rs` y `backend/src/semantic_search.rs` sobre PostgreSQL 18 + pgvector:

- **Hallazgos remediados en código antes de aprobar T031:**
  1. **HIGH-1 (lecturas partidas bajo `READ COMMITTED` en PostgreSQL):** las lecturas multi-sentencia (`context`, `get_record_citation`, `human_citation_detail`, `human_task_usage` y consultas semánticas) ahora fijan `SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY`, evitando que un registro aparezca simultáneamente en `antecedentes` y `disputas` ante una disputa concurrente.
  2. **HIGH-2 (`GET /api/agent-memory/v1/records/{record_id}` sin filtro epistémico ni de fuentes):** la ruta de agente ahora exige `records.state = 'active'`, `epistemic_kind IN ('verified_fact', 'decision')` y procedencia completa en `(wiki_id, project_id)`, devolviendo `403` uniforme en caso contrario.
  3. **MEDIUM-2 (`POST /records/{id}/revisions` en reintento y base inelegible):** el replay filtra `orig_sources` por `(wiki_id, project_id)` con `ORDER BY s.id COLLATE "C"`, y la ruta principal rechaza bases `assumption` o con fuentes de otro proyecto (`403`).
  4. **MEDIUM-3 (revocación concurrente fuera de banda en `insight_grants`):** `authority()` adquiere `FOR SHARE OF a, g` en operaciones de escritura dentro de `db::write`.
  5. **MEDIUM-4 (`change_note > 2000`):** validado antes del bloqueo de escritura con `400 invalid_input` en lugar de `500`.
  6. **LOW-2/LOW-3:** `disputas` en `GET /context` enlaza contra `records.head_revision_id` activa y se aplica `COLLATE "C"` de forma uniforme.
- **Notas de frontera verificadas (sin ampliar alcance):**
  - `PUT /tasks/{task_id}/usage` mantiene semántica de reemplazo idempotente del comprobante de tarea (sin doble conteo en reintentos).
  - Las rutas humanas generales de la `001` (`GET /api/wikis/{wiki_id}/records/{record_id}`) no fueron modificadas por la `005`: no asignar `wiki_assignments` generales en una wiki de Insight a usuarios que deban restringirse a un único proyecto sin compartimentación empresarial (`007`).
- **Suites y sondas ejecutadas en verde sobre PostgreSQL 18 descartable (`2026-12-09`):**
  - `backend/tests/insight_memory_contract.rs`: **14/14 PASS** (incluye 4 sondas T031: agente inactivo + separación estricta `can_read`/`can_write` + desactivación del gestor de permisos; rechazo de `assumption`/`conflicted`/fuentes ajenas y `change_note` de 2001 caracteres; concurrencia en sustituciones, disputas con `GET /context` bajo `REPEATABLE READ` y reintentos concurrentes de preguntas pendientes; carrera de revocación `can_write=false` bajo `BUSINESS_WRITE_LOCK_KEY`).
  - `backend/tests/insight_memory_continuity.rs`: **2/2 PASS**.
  - `backend/tests/local_memory_stdio.rs`: **2/2 PASS**.
  - `backend/tests/semantic_agent_contract.rs`: **3/3 PASS** y `backend/tests/semantic_web_contract.rs`: **2/2 PASS**.
- **Estado de cierre constitucional:** **Pendiente de `PA1`/`CA5` (`T032`–`T034`)**; la evidencia de intercambio mediado permitido y denegado del piloto local sintético quedó cubierta por `001/T084`–`T085` (`SC-008` vía SIPI Nexus, decisión formal `2026-12-09` que sustituye a `001/T038`). Convenciones transversales de la `005` en LLMwiki registradas en `AGENTS.md`.


## Integración controlada en `sipe-sipi-insight` (T017, T019, T021, T024, T026, T028 — 2026-12-09)

Completadas en `C:\Users\kfernandez\projects\sipe-sipi-insight\apps\agents\sipi-insight` (rama `dev/ftr-sipi-insight`) siguiendo TDD estricto (**RED** `3 failed, 6 passed` → **GREEN** `27 passed` en `6.00 s`, preservando la verificación de capas hexagonales `test_capas_sin_imports_hacia_afuera`):

- **HU3 (`T017`, `T019`)**: `application/agent.py` valida toda procedencia de antecedentes (`record_id`, `revision_id`, `source_ids` no vacíos, `epistemic_kind IN ('decision', 'verified_fact')`), rechaza antecedentes sin respaldo verificable antes de invocar al modelo y propaga las referencias verificadas (`Referencias verificadas: ...`) al RFD sin alterar el flujo legado.
- **HU4 (`T021`, `T024`)**: `application/tools.py`, `application/agent.py` e `infrastructure/llmwiki/__init__.py` incorporan `context_bundle()`, `record_citation()`, `update_revision()` (`POST /records/{id}/revisions`) y `save_pending_question()` (`POST /pending-questions`), manteniendo las preguntas pendientes y las decisiones en disputa (con fuentes originales y contradictorias) estrictamente separadas de los hechos confirmados.
- **HU5 (`T026`, `T028`)**: `infrastructure/llm_cli/__init__.py` (`UsageEvidence`, `extract_cli_usage`, `aggregate_usage`, `ClaudeBrain.last_usage`), `infrastructure/llmwiki/__init__.py` (`record_usage`) e `infrastructure/api/__init__.py` correlacionan modelos efectivamente observados y tokens no solapados exclusivamente desde el host (sin exponer `PUT /tasks/{task_id}/usage` como herramienta del modelo, sin tomar el modelo solicitado como observado y dejando `total_tokens = None` ante captura ausente o parcial).
- **Pendientes restantes de la 005 (`4/35`)**: puerta externa formal `PA1` (`T032`–`T033`), aceptación `CA5` completa con SIPI Insight real (`T034`) y cierre constitucional dependiente de `001/T038` (`T035`).


## Sonda E2E en loopback sobre PostgreSQL 18 + mTLS (CA1–CA4, CA6–CA8 — 2026-12-09)

Se amplió `scripts/local_memory_mtls.py` con las rutas privadas HU3–HU5 (`GET /records/{id}`, `POST /records/{id}/revisions`, `POST /pending-questions`, `PUT /tasks/{task_id}/usage` + `do_PUT`) y se actualizó `tests/test_offline_agent_memory_e2e.py` a **PostgreSQL 18 + `pgvector` 0.8.7** descartable (sin SQLite).

- **Ejecución real en loopback (`11 s`, `PASS`, `0` contenedores residuales):**
  - Procesos reales: PostgreSQL 18 + `pgvector` 0.8.7 descartable → `backend/target/debug/sipibrain.exe` (`init-db` + `memory-local-stdio`) → `scripts/local_memory_mtls.py` (CA y certificados OpenSSL desechables con pinning SHA-256) → `sipe-sipi-insight` (`LocalMemory`, `api.create_app`, `run_controlled`, `extract_cli_usage`).
  - **Controles verificados en vivo**:
    - **mTLS**: rechazo de certificado ausente y de certificado no aprobado de la misma CA (`403 unverified_client`).
    - **CA1 + CA4**: guardado con `source-a` + reintento idempotente (`1` registro en PostgreSQL: `f62474f2-7b44-4852-bf1f-1d8e0433e0e4`, revisión `1c98e133-43f5-4517-bb75-e4e72b1a030f`).
    - **CA2**: conversación nueva sin historial recupera la decisión, propaga `record_id`, `revision_id` y `source-a` en el RFD y consulta el historial completo en `GET /records/{id}`.
    - **CA6**: sustitución explícita con `source-b` avanza vigencia a `b98b22d3-f1ea-4a72-a430-757ff4b19cb9` conservando la revisión previa; contradicción sin sustitución (`source-c`) registra disputa (`dispute_recorded`) y en conversación nueva excluye la decisión de `antecedentes` y la muestra aparte en `disputas` con `source-b` y `source-c`; fuente ajena (`source-other`) y base obsoleta son rechazadas (`revision_rejected`) sin alterar datos.
    - **CA7**: pregunta pendiente guardada vía `POST /pending-questions` reaparece separada en `preguntas_pendientes` dentro de `project-a` y nunca en `project-other`.
    - **CA8**: envío de uso únicamente desde el host (`PUT /tasks/{id}/usage`): `task-ca5-2` persiste `["claude-sonnet-4-5"]|170` y `task-ca5-3` (captura parcial) persiste `["claude-haiku-4-5"]|NULL` (nunca `0`).
    - **CA3**: `project-other` recibe contexto vacío y la revocación inmediata de `can_read = false` deniega la siguiente consulta con `403`.
- **Alcance honesto:** esta sonda valida toda la cadena real de transporte mTLS, `sipibrain.exe`, PostgreSQL 18 y cliente `sipe-sipi-insight` en loopback con datos sintéticos; la evidencia de intercambio mediado de la `001` queda vinculada a `001/T084`–`T085` (`SC-008` vía SIPI Nexus, que reemplaza formalmente a `001/T038`), pero **`T032`–`T035` (puerta formal `PA1`, prueba completa `CA5` con LLM y revisor humano en entorno autorizado, y cierre final) siguen declaradas pendientes.**
