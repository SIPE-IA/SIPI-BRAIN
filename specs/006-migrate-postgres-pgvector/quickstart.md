# Validación 006 — Guía de ensayo

**Estado:** Fase 1–3 (`T001`–`T014`, esquema PostgreSQL `0001`–`0005` e importador aislado `sipibrain-migrate` / US1) verificadas localmente contra PostgreSQL 18.7 + pgvector 0.8.7 descartable en Docker; US2 (`T015`–`T021`), US3 (`T022`–`T033`) y cierre integrado (`T034`–`T036`) pendientes. Usar PostgreSQL 18 con pgvector, Rust según Cargo, Node según `frontend/package.json`, y un origen SQLite sintético. No apuntar la guía a una base o un agente real.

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

## Ensayar búsqueda semántica

1. Preparar entradas vigentes de varias wikis y clientes/proyectos, más versiones anteriores y fuentes con coincidencias exclusivas. Acordar con el responsable las consultas reformuladas y etiquetas de relevancia antes de medir.
2. En un candidato aislado, habilitar solo allí ambos canales y ejecutar la batería en cada uno: ≥90 % con coincidencia relevante en el top 5 cuando existe; ningún contenido ajeno ni fuente original como resultado. Registrar versión, perfil del modelo y digest, corpus y resultados por canal. En el servicio, comprobar que ambos canales permanecen apagados si falta cobertura, si falla un canal o si la evidencia no corresponde a la versión o al perfil desplegados; habilitarlos juntos solo tras superar los controles.
3. Probar revocación y cambios de revisión concurrentes, una entrada no elegible, un trabajo tardío y caída del modelo. Deben excluirse las revisiones anteriores, mantenerse el aislamiento y conservarse la recuperación actual.
4. Provocar un fallo de preparación y comprobar con la [CLI privada](contracts/semantic-search.md#operación-privada-del-índice) que el operador puede encontrar la entrada fallida y reintentar dos veces sin duplicarla. Verificar que una revisión obsoleta no se reencola, que un actor sin permiso no obtiene acceso y que la búsqueda actual sigue disponible. Registrar caso, esperado y resultado observado sin contenido protegido.
