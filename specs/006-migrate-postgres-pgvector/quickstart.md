# Validación 006 — Guía de ensayo

**Estado:** Fases 1–6 (`T001`–`T036`: esquema PostgreSQL `0001`–`0006`, importador aislado `sipibrain-migrate` / US1, runtime principal puro en PostgreSQL 18 + pgvector 0.8.7 sin SQLite / US2, búsqueda semántica por coseno exacto con control de activación único desactivado por defecto / US3 y cierre transversal) verificadas localmente contra PostgreSQL 18.7 + pgvector 0.8.7 descartable en Docker. El corte real, el despliegue en producción y las pruebas sobre entornos o datos reales permanecen fuera de alcance y requieren autorización explícita aparte. No apuntar la guía a una base o un agente real.

## Preparar destinos aislados

1. Provisionar una instancia descartable con `vector` habilitado y un destino distinto por ensayo; configurar `SIPIBRAIN_DATABASE_URL` de forma privada. Guardar instantáneas e informes en un directorio privado fuera del repositorio.
2. Usar el baseline `0bd7dd2` para generar una base SQLite representativa que incluya casos de identidad, conocimiento, vínculos, conflictos, Insight y recibos. Grabar resultados esperados del corpus y de los flujos antes de migrar.
3. Ejecutar, tras la implementación, las pruebas de backend, contratos y web:

```powershell
cargo test --manifest-path backend/Cargo.toml --features local-connection-fixture,spec001-exchange-contract
npm --prefix frontend test -- --run
npm --prefix frontend run typecheck
```

Las pruebas deben usar destinos PostgreSQL descartables y la pasarela mTLS sintética. Los fixtures SQLite solo corresponden a las pruebas de importación. Verificar instalación nueva con `cargo run --manifest-path backend/Cargo.toml --bin sipibrain -- init-db` tras portar el comando; debe crear el esquema esperado sin generar un archivo SQLite.

## Ensayar traslado y reapertura

Después de implementar el [contrato de migración](contracts/migration.md), ejecutar:

```powershell
sipibrain-migrate preflight --source "$Snapshot" --report "$PreflightReport"
sipibrain-migrate import --source "$Snapshot" --report "$ImportReport"
sipibrain-migrate verify --source "$Snapshot" --report "$VerifyReport"
```

| Criterio | Ensayo | Resultado esperado |
| --- | --- | --- |
| SC-001 | Importar y repetir; probar origen vacío, corrupto y de esquema no admitido, destino ajeno e interrupción antes del commit. | Preservación del 100 % de registros y relaciones, cero duplicados y diferencias no explicadas; intentos inválidos no alteran el destino. |
| SC-002 | Comparar autenticación, asignaciones, listado actual, lectura/escritura, auditoría e Insight/intercambio disponibles con el baseline; simular preparación semántica pendiente. | Mismos resultados y denegaciones, sesiones antiguas sin validez, flujo actual operativo y ninguna respuesta semántica parcial en web ni agente. |
| SC-004 | Intentar escribir por HTTP, CLI, seed y agentes antes y después de la transición del [contrato de corte](contracts/migration.md); interrumpirla y comprobar el cierre si la autoridad es incierta. Ensayar fallo previo y retorno al origen validado sin reactivar sesiones antiguas. Tras habilitar PostgreSQL, registrar fuera del destino todas las operaciones confirmadas del ensayo y simular una caída con su almacenamiento intacto. | Nunca se habilitan ambos destinos para escribir ni se abre un destino no validado. Antes de reabrir PostgreSQL, verificar por identificador y efecto todas las operaciones del registro independiente. Si no se verifica alguna, mantener cerrado el servicio sin volver a SQLite. Pérdida total del primario fuera de alcance. |

### Evidencia verificada de US1 (`T007`–`T014`, 2026-12-08)

Comandos ejecutados contra contenedores PostgreSQL 18.7 + pgvector 0.8.7 descartables en loopback (`127.0.0.1`, `--pull=never`):

```powershell
cargo test --manifest-path backend/Cargo.toml --test postgres_schema --test postgres_fixture_safety
cargo test --manifest-path backend/migrate/Cargo.toml -- --nocapture --test-threads=2
```

- `backend/tests/postgres_fixture_safety.rs`: 3/3 en verde.
- `backend/tests/postgres_schema.rs`: 4/4 en verde (incluye migraciones PostgreSQL `0001`–`0005`, cobertura de `0014`–`0021` y guardas de monotonicidad/inmutabilidad de `migration_cutover_state`).
- `backend/migrate/tests/cli_contract.rs`: 2/2 en verde (`preflight`/`import`/`verify`, exit code `2` sin `SIPIBRAIN_DATABASE_URL`, rechazo de DSN por argv, rechazo de base ajena, fuentes corruptas/no admitidas/FK rotas/autores técnicos sin marca/tablas sin clasificar, soporte de ledger CRLF, origen vacío sin inventar filas, cero secretos ni contenido de filas en reportes/stdout/stderr/manifiesto).
- `backend/migrate/tests/reconciliation.rs`: 2/2 en verde (conciliación 100 % sobre baseline `0013` de 26 tablas y esquema actual `0021` de 44 tablas con exclusión de `tower_sessions`, rollback limpio ante fallo previo al commit, reintento idempotente con misma huella, rechazo con huella distinta, SHA-256 del origen inalterado).
- `backend/migrate/tests/recovery.rs`: 2/2 en verde (rol de ejecución bloqueado antes del corte, cierre de ambas rutas ante corte interrumpido/autoridad incierta, retorno a SQLite validado purgando sesiones antiguas, corte explícito atómico a `writes_enabled`, rechazo de reimportación tras corte, recuperación en PostgreSQL intacto contrastando registro externo de operaciones confirmadas).
- Tiempos medidos en fixture sintético representativo (`T014`):
  - Captura de instantánea (SQLite Online Backup API): `22 ms`
  - Importación atómica + conciliación en transacción: `495–496 ms`
  - Verificación independiente en solo lectura (`verify`): `107–123 ms`
  - Recuperación pre-corte en SQLite (integridad + purga de sesiones): `15 ms`
  - Recuperación post-corte en PostgreSQL (pausa de escritores + conciliación con registro externo + reapertura): `73 ms`
- Pendiente de repetir con los canales HTTP, CLI, seed y agentes completos en `T034` una vez completada US2.

### Evidencia verificada de US2 (`T015`–`T021`, 2026-12-09)

Operación vigente del servicio (sin archivo SQLite ni `SIPIBRAIN_DATA_DIR`; destino exclusivamente por `SIPIBRAIN_DATABASE_URL`):

```powershell
$env:SIPIBRAIN_DATABASE_URL = "postgresql://<role>:<password>@127.0.0.1:<port>/<db>?sslmode=disable"
cargo run --manifest-path backend/Cargo.toml --bin sipibrain -- init-db
cargo run --manifest-path backend/Cargo.toml --bin sipibrain -- serve --bind 127.0.0.1:8080 --static-dir frontend/dist
```

Comprobaciones ejecutadas en verde sobre PostgreSQL 18.7 + pgvector 0.8.7 descartable en loopback:

- `cargo tree --manifest-path backend/Cargo.toml --all-features | Select-String -Pattern 'sqlite'`: salida vacía (cero dependencias SQLite en `backend/Cargo.toml`). La lectura en solo lectura del registro externo de SIPI Nexus (`backend/src/nexus_registry.rs`, Spec `008`) permanece aislada de la BD operativa de SIPI-brain.
- `node --test scripts/dev.test.mjs`: 3/3 en verde (incluye rechazo de `dev-backend` sin `SIPIBRAIN_DATABASE_URL` y sin crear archivos SQLite).
- `cargo test --manifest-path backend/Cargo.toml --all-features`: 38/38 suites de integración en verde (incluidas `server_startup` 4/4 con rol `runtime` sin DDL y fallo sin secretos ante DSN ausente o falta de `vector`, `postgres_parity` 2/2 en base vacía y en copia migrada con `sipibrain-migrate` exigiendo reautenticación, `postgres_concurrency` 3/3 con bloqueo `pg_advisory_xact_lock`, `agent_onboarding_real_contract` mTLS sintético 1/1, `local_memory_stdio` 2/2, `seed_pilot` 2/2, `nexus_agent_detection` 3/3, `insight_memory_contract` 10/10, `exchange_contract` 8/8, `wiki_admin` 4/4).
- `python -m py_compile scripts/local_memory_mtls.py`: sin errores (pasa `SIPIBRAIN_DATABASE_URL` sin `--data-dir` ni `sipibrain.db`).
- Comprobaciones no ejecutadas aquí (fuera del alcance de US2): prueba opt-in `windows_vault::fictitious_credential_persists_after_reopening_the_adapter_and_is_cleaned_up` (`#[ignore]`), pruebas de integración contra un primario real externo y ensayo integrado final con búsqueda semántica (`US3` / `T034`).

## Ensayar búsqueda semántica

1. Preparar entradas vigentes de varias wikis y clientes/proyectos, más versiones anteriores y fuentes con coincidencias exclusivas. Acordar con el responsable las consultas reformuladas y etiquetas de relevancia antes de medir.
2. En un candidato aislado, habilitar solo allí ambos canales y ejecutar la batería en cada uno: ≥90 % con coincidencia relevante en el top 5 cuando existe; ningún contenido ajeno ni fuente original como resultado. Registrar versión, perfil del modelo y digest, corpus y resultados por canal. En el servicio, comprobar que ambos canales permanecen apagados si falta cobertura, si falla un canal o si la evidencia no corresponde a la versión o al perfil desplegados; habilitarlos juntos solo tras superar los controles.
3. Probar revocación y cambios de revisión concurrentes, una entrada no elegible, un trabajo tardío y caída del modelo. Deben excluirse las revisiones anteriores, mantenerse el aislamiento y conservarse la recuperación actual.
4. Provocar un fallo de preparación y comprobar con la [CLI privada](contracts/semantic-search.md#operación-privada-del-índice) que el operador puede encontrar la entrada fallida y reintentar dos veces sin duplicarla. Verificar que una revisión obsoleta no se reencola, que un actor sin permiso no obtiene acceso y que la búsqueda actual sigue disponible. Registrar caso, esperado y resultado observado sin contenido protegido.

### Evidencia verificada de US3 y SC-003 (`T022`–`T033`, 2026-12-09)

- **Artefacto candidato y worker privado:** `scripts/semantic-inference/server.py` (manifiesto `scripts/semantic-inference/manifest.json`, ejecución sin red ni descargas en tiempo de ejecución, `HF_HUB_OFFLINE=1`, `TRANSFORMERS_OFFLINE=1`).
- **Digest SHA-256 fijado (artefacto y modelo):** `0d2b1da6dbcdb9e9a708d1de05744e13301d8a1f12df11a2296b70b7e9f57c76`.
- **Perfil vectorial inmutable:** `e5-small-v1` (`intfloat/multilingual-e5-small`, revisión `local-deterministic-v1`, 384 dimensiones, coseno exacto `<=>` sin ANN, segmentador `e5-token-v1`, límite 256 tokens).
- **Corpus sintético reproducible:** `backend/tests/fixtures/semantic-006/corpus.json` (`semantic-006-synthetic-multilingual-v1`: 12 entradas autorizadas, 12 consultas reformuladas bilingües ES/EN, distractores en wiki y proyecto ajenos, entrada multi-segmento >256 tokens y entrada trampa cuya coincidencia existe únicamente en `original_sources.body`).
- **Comprobaciones ejecutadas en entorno aislado (ambos canales habilitados únicamente vía `isolated_eval_mode` en BD de prueba):**
  - `backend/tests/semantic_index.rs`: 3/3 en verde (inmutabilidad de perfil, verificación de digest del worker, trabajos durables, recuperación de reserva expirada, reintento con backoff sin exponer contenido, guarda de publicación tardía ante avance de cabeza, segmentación multi-chunk y exclusión de pasajes originales).
  - `backend/tests/semantic_web_contract.rs`: 2/2 en verde (validación estricta sin truncamiento, CSRF/Origin, 404 indistinguible para usuarios/admins sin asignación, permisos de compartimento de empresa y revocación inmediata, cabecera `Cache-Control: no-store`, degradación `503` con listado estándar operativo, **SC-003 web: 12/12 = 100,0 % en top-5, latencia p95 = 37,21 ms, 0 resultados no autorizados, 0 resultados desde fuentes originales**).
  - `backend/tests/semantic_agent_contract.rs`: 3/3 en verde (`POST /api/agent-memory/v1/semantic-search` ausente en HTTP público `404`; canal privado mTLS → stdio valida principal, permisos vigentes de cliente/proyecto, exclusión de suposiciones, disputas abiertas y fuentes ajenas, degradación `503` con `/context` operativo, **SC-003 agente: 12/12 = 100,0 % en top-5, latencia p95 = 14,40–65,12 ms, 0 resultados no autorizados, 0 resultados desde fuentes originales**).
  - `backend/tests/semantic_operator_contract.rs`: 1/1 en verde sobre rol `runtime` sin DDL (`sipibrain semantic-index status` y `retry`: autorización previa de operador administrador, diagnóstico JSON sin contenido ni credenciales, rechazo de revisión obsoleta, reintento idempotente `requeued` → `already_queued` sin duplicar trabajos y búsqueda estándar intacta).
  - `backend/tests/semantic_activation.rs`: 1/1 en verde (control único compartido `semantic_activation_state` deshabilitado por defecto en ambos canales, rechazo ante cobertura <100 %, evidencia parcial o divergencia de digest/perfil, habilitación conjunta de web y agente solo con evidencia completa y cobertura verificada, y `SemanticRuntime::default().isolated_eval_mode == false`).
  - `frontend/src/tests/semantic-search.spec.ts`: 1/1 en verde (formulario accesible por teclado, `aria-live="polite"`, navegación a entrada y fuente citada autorizadas, estado vacío y degradación `503` preservando el listado estándar).

### Ensayo integrado y auditoría transversal (`T034`–`T035`, 2026-12-09)

- **Resumen SC-001 – SC-004 (entorno sintético descartable en loopback, semántica deshabilitada por defecto):**
  - **SC-001 (Integridad de traslado):** `backend/migrate` 6/6 en verde (`cli_contract` 2/2, `reconciliation` 2/2 sobre esquemas `0013` y `0021` contra destino `0006`, `recovery` 2/2); 100 % de filas y relaciones conciliadas, 0 duplicados, origen inalterado.
  - **SC-002 (Paridad operativa):** `postgres_parity` 2/2 (instalación limpia y copia migrada exigiendo reautenticación), `postgres_schema` 4/4, `server_startup` 4/4 (rol `runtime` sin DDL), `scripts/dev.test.mjs` 3/3, `python -m py_compile scripts/local_memory_mtls.py scripts/semantic-inference/server.py` sin errores.
  - **SC-003 (Calidad y aislamiento semántico):** 100,0 % top-5 en ambos canales (umbral ≥90 %), 0 resultados no autorizados y 0 coincidencias de fuentes originales; deshabilitado por defecto hasta aprobación explícita y cobertura 100 % en destino.
  - **SC-004 (Corte, recuperación y cierre seguro):** bloqueo de rol runtime previo al corte, cierre ante autoridad incierta, retorno pre-corte purgando sesiones legadas y recuperación post-corte en PostgreSQL intacto contrastando el registro externo de operaciones confirmadas.
- **Ventana medida en ensayo sintético:** captura SQLite `22 ms`, importación + conciliación `495–496 ms`, verificación solo lectura `107–123 ms`, recuperación pre-corte `15 ms`, recuperación post-corte `73 ms`, latencia semántica p95 `37,21 ms` (web) / `14,40–65,12 ms` (agente).
- **Auditoría `T035`:**
  - `cargo tree --manifest-path backend/Cargo.toml --all-features | Select-String -Pattern 'sqlite'`: `0` coincidencias (cero SQLite en runtime principal; lectura solo lectura `?mode=ro` del registro externo de SIPI Nexus en `backend/src/nexus_registry.rs` permanece aislada).
  - `frontend`: `vue-tsc --noEmit` en verde, `vitest run --maxWorkers=2` 16/16 archivos (41/41 pruebas en verde), `vite build` en verde (`1.27s`).
  - Contenedores Docker descartables residuales (`label=sipibrain.test.owner`): `0`.
- **Responsables, prerrequisitos y pendientes fuera de alcance:** el operador autorizado debe provisionar PostgreSQL 18 + `pgvector` 0.8.7 con roles separados (`migrator` / `runtime`), definir `SIPIBRAIN_DATABASE_URL` por canal privado y aprobar explícitamente cualquier corte real o activación semántica tras verificar cobertura 100 % en el destino. Siguen pendientes fuera de alcance: prueba opt-in `windows_vault` (`#[ignore]`) y ejecución contra primario/agentes reales.
