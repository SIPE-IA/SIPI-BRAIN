# Modelo de datos — Migración 006

## Datos de negocio que se conservan

| Grupo | Entidades y relaciones | Invariantes que verifica el traslado |
| --- | --- | --- |
| Identidad y acceso | `users`, `agents`, `wikis`, `wiki_assignments`; una wiki por agente y asignaciones por usuario y wiki. | Preservar identificadores, hashes protegidos, actividad y roles. Administración no implica lectura. |
| Conocimiento | `clients`, `projects`, `records`, `record_submissions`; registros y envíos conservan su identidad y alcance. | El proyecto pertenece al cliente; se conserva idempotencia de envíos. La revisión cabeza debe pertenecer al mismo registro. |
| Procedencia | `original_sources`, `revisions`, `source_references`, `record_links`. | Conservar bytes de fuentes y contenidos, referencias, autores y cadena de revisiones. Vínculos dentro de su ámbito e historial inmutable. Cargar referencias circulares con FK diferidas, ancestros primero y validar antes del commit. |
| Mantenimiento | `wiki_maintenance`, `knowledge_reviews`, `wiki_events`, `edit_proposals`, `edit_conflicts`, `conflict_candidates`, `conflict_resolutions`. | Mantener secuencia, estado, relaciones e inmutabilidad; un solo conflicto pendiente por ámbito de unicidad vigente. |
| Integración | `agent_connections`, `agent_endpoints`, `insight_principals`, `insight_grants`, `insight_tasks`, `insight_record_tasks`, `exchange_receipts`. | El autor técnico no es un usuario activo; un legado sin marca no se convierte en una identidad autorizada por inferencia. Mantener alcance, estado e idempotencia de recibos, y validar pertenencia de referencias entregadas. |

El mapa de importación debe enumerar **todas** las tablas y columnas persistentes encontradas en el manifiesto admitido, y rechazar las no clasificadas. No se importan sesiones ni las tablas de control del motor/SQLx; el destino genera sus propios metadatos. Distinguir nulo, cadena vacía, booleano legado, texto y bytes; conservar el valor exacto cuando sea observable y mantener el orden de agregados donde forme parte del contrato.

## Preparación semántica

| Entidad propuesta | Campos y relación | Reglas |
| --- | --- | --- |
| Perfil | `profile_id`, revisión del modelo, digest, dimensión y versión del segmentador. | Identifica un espacio vectorial único. Un cambio exige regenerar y volver a validar antes de activar. |
| Trabajo | `record_id`, `revision_id`, `profile_id`, estado, intentos, próximo intento, expiración de reserva y código de error. | Único por revisión/perfil; `pending → running → ready`, con `failed` reintentable y cancelación si la revisión deja de ser elegible. Una reserva expirada no bloquea el proceso indefinidamente. |
| Representación | `record_id`, `revision_id`, `profile_id`, `chunk_index`, `embedding vector(384)`; alcance derivado de la entrada. | Vectores finitos y no nulos para coseno. Usar título y cuerpo de la entrada, nunca texto de una fuente original. Segmentar de modo determinista por tokens sin exceder el límite del modelo, y agrupar por entrada antes de limitar resultados. No guardar texto duplicado en la tabla de vectores. |

Tras confirmar la revisión, una operación durable registra la necesidad de preparación en la misma transacción o la recupera con reconciliación idempotente. La inferencia no ocurre dentro de esa transacción. El trabajo solo publica un conjunto completo de vectores si la revisión sigue vigente. Incluso con un trabajo atrasado, la consulta exige estado elegible, cabeza y perfil actuales y referencias permitidas en ese momento.

## Conciliación y autoridad operativa

- **Ejecución de importación:** identificador, huella del snapshot y del mapa, versión de origen/destino, fase y resumen por entidad (conteos, comparación de claves/contenido, integridad y diferencias). No guarda DSN, hashes de contraseña ni valores de filas en reportes. Mantener el manifiesto de huellas en un ámbito privado; no publicar digests de registros individuales.
- **Estados:** `preflight → imported → validated → writes_enabled`; un fallo nunca aprueba la fase siguiente. El registro del traslado confirmado se escribe con la importación. Repetir la misma huella solo revalida si no se habilitaron escrituras y se prueba propiedad e invariancia del destino; huella distinta, datos ajenos o autoridad ya transferida se rechazan. La transición explícita del operador identifica destino, traslado y evidencia de conciliación; se confirma junto con el permiso de escritura del rol de ejecución una vez bloqueados los escritores de SQLite.
- **Control de activación:** un único estado del despliegue decide si la búsqueda semántica está disponible en ambos canales. Solo se activa tras cubrir las entradas elegibles del destino y validar evidencia de ambos canales, obtenida en un candidato aislado con la versión y el perfil de modelo desplegados. Restaurar un entorno no lo activa por defecto.
