# Validación 006 — Guía de ensayo

**Estado:** plan de prueba, no resultados. Los comandos marcados como propuestos estarán disponibles tras implementar las tareas correspondientes. Usar PostgreSQL 18 con pgvector, Rust según Cargo, Node según `frontend/package.json`, y un origen SQLite sintético. No apuntar la guía a una base o un agente real.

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

## Ensayar búsqueda semántica

1. Preparar entradas vigentes de varias wikis y clientes/proyectos, más versiones anteriores y fuentes con coincidencias exclusivas. Acordar con el responsable las consultas reformuladas y etiquetas de relevancia antes de medir.
2. En un candidato aislado, habilitar solo allí ambos canales y ejecutar la batería en cada uno: ≥90 % con coincidencia relevante en el top 5 cuando existe; ningún contenido ajeno ni fuente original como resultado. Registrar versión, perfil del modelo y digest, corpus y resultados por canal. En el servicio, comprobar que ambos canales permanecen apagados si falta cobertura, si falla un canal o si la evidencia no corresponde a la versión o al perfil desplegados; habilitarlos juntos solo tras superar los controles.
3. Probar revocación y cambios de revisión concurrentes, una entrada no elegible, un trabajo tardío y caída del modelo. Deben excluirse las revisiones anteriores, mantenerse el aislamiento y conservarse la recuperación actual.
4. Provocar un fallo de preparación y comprobar con la [CLI privada](contracts/semantic-search.md#operación-privada-del-índice) que el operador puede encontrar la entrada fallida y reintentar dos veces sin duplicarla. Verificar que una revisión obsoleta no se reencola, que un actor sin permiso no obtiene acceso y que la búsqueda actual sigue disponible. Registrar caso, esperado y resultado observado sin contenido protegido.
