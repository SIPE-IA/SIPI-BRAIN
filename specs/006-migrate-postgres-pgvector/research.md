# Investigación — Migración 006

Las decisiones son de diseño. La compatibilidad de dependencias, el rendimiento y los procedimientos de recuperación se comprobarán en implementación, sobre datos aislados.

| Decisión | Motivo | Alternativas descartadas |
| --- | --- | --- |
| PostgreSQL 18 con pgvector 0.8.x; fijar versión de parche e imagen por digest después del primer ensayo reproducible. Mantener SQLx 0.8.6 y cambiar a `PgPool` y `PostgresStore`, con un esquema PostgreSQL nuevo y un rol de runtime sin DDL. | El código ya usa SQLx y el almacén de sesiones ofrece la feature PostgreSQL. Una versión base común reduce diferencias entre desarrollo, pruebas y operación. | Motor dual o traducción SQL en ejecución: duplican mantenimiento y contradicen FR-001. |
| Importador Rust separado, con SQLite solo en ese ejecutable y sus fixtures; instantánea consistente mediante SQLite Backup API, con escritores detenidos para la copia final. Leer la copia en solo lectura y transferir en una transacción a un destino dedicado. | El origen usa WAL; copiar solo el archivo principal no garantiza recoger todos los cambios. Un mapa tipado conserva datos, valores protegidos y relaciones sin depender del DDL legado. | Copia cruda o conversión automática del esquema: no demuestran paridad de restricciones. Escritura dual: aumenta el riesgo de divergencia. |
| Inicializar almacén de sesiones vacío y anunciar reautenticación; preservar contraseñas en su forma protegida. Invalidar cookies/sesiones previas también en retorno al origen, sin modificar el respaldo original. | No se depende del formato interno del almacén de sesiones ni se reactiva una sesión vencida. | Copiar sesiones SQLite o reutilizarlas al revertir. |
| Reproducir primero la serialización de escrituras de negocio mediante un bloqueo transaccional PostgreSQL compartido por todos los escritores de ese dominio, incluidos auth, CLI y adaptadores. Liberar al terminar la transacción; sin llamadas a inferencia ni servicios remotos bajo el bloqueo. | El flujo vigente usa `BEGIN IMMEDIATE` en `db.rs`, `auth.rs` y `services.rs`; no se cambia su alcance implícitamente al portar. | Bloqueo por entidad o SERIALIZABLE con reintentos: optimizaciones posteriores, requieren demostrar los mismos invariantes. Nunca reintentar un commit incierto a ciegas. |
| Antes de habilitar escrituras en el destino, permitir volver al origen validado. Desde la habilitación (aunque sea incierto si hubo un primer commit), cercar escritores y recuperar hacia adelante con PostgreSQL autoritativo. El ensayo usa almacenamiento PostgreSQL intacto; la pérdida total del primario queda fuera de la 006. | Reabrir SQLite desactualizado puede perder escrituras confirmadas. Verificar cada confirmación mediante un registro independiente del ensayo. La prueba no acredita durabilidad ante pérdida total. | Copia inversa automática o restauración ciega a un punto anterior al último cambio confirmado. |
| E5 multilingüe pequeño local como candidato inicial (`intfloat/multilingual-e5-small`, 384 dimensiones), con revisión y digest verificados, sin descargas en ejecución ni envío externo. Mantener inferencia persistente privada, compartida por el servicio y la herramienta, porque el adaptador stdio arranca por petición. | Soporta una prueba en español con prefijos `query:`/`passage:`; la relevancia se valida en el corpus acordado, no por la ficha del modelo. | API de terceros: distinta frontera de datos. Cargar pesos en cada proceso stdio: costo repetido. |
| Coseno exacto en pgvector, sobre candidatos autorizados y vigentes, con índices relacionales de alcance. Un resultado por entrada después de agrupar coincidencias. | Facilita probar recuperación y aislamiento sin cambios de recall por aproximación; no exige ANN para la primera entrega. | HNSW/IVFFlat: reevaluar solo si el perfil representativo exige optimizar y se conserva aislamiento y relevancia. |

## Límites del baseline

- `backend/src/services.rs` y `frontend/src/views/WikiView.vue`: el canal web lista registros paginados; los filtros adelantados de búsqueda de 001 no forman parte de lo ya entregado. No se añaden a su ruta.
- `backend/src/insight_memory.rs`, `backend/src/local_memory_stdio.rs` y `scripts/local_memory_mtls.py`: el canal de agentes ya verifica principal y ámbito, y restringe operaciones. Se añade una operación privada y se preservan las anteriores.
- La versión admitida inicialmente para instalaciones existentes deriva del esquema completo del baseline `0bd7dd2` (hasta la migración `0013`); versiones menores requieren un ensayo y una ruta de actualización validada, nunca asumida. La base vacía es un caso explícito sin datos de negocio.

## Fuentes primarias

- [SQLite Backup API](https://www.sqlite.org/backup.html) y [SQLite WAL](https://sqlite.org/wal.html).
- [PostgreSQL 18: archivado continuo y recuperación](https://www.postgresql.org/docs/18/continuous-archiving.html) y [replicación síncrona](https://www.postgresql.org/docs/18/warm-standby.html#SYNCHRONOUS-REPLICATION).
- [Feature PostgreSQL del almacén de sesiones](https://docs.rs/crate/tower-sessions-sqlx-store/0.15.0/features).
- [pgvector: búsqueda e índices](https://github.com/pgvector/pgvector#indexing) y [filtrado](https://github.com/pgvector/pgvector#filtering).
- [Ficha oficial de multilingual-e5-small](https://huggingface.co/intfloat/multilingual-e5-small).
