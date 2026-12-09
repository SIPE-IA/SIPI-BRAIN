# Contratos propuestos — Búsqueda semántica

La nueva operación no altera el listado web ni `/context` y `/records` de agentes. Ninguna ruta semántica devuelve pasajes de fuentes originales, puntuaciones ni conteos globales.

| Canal | Operación nueva | Identidad y alcance |
| --- | --- | --- |
| Web | `POST /api/wikis/{wiki_id}/semantic-search` | Sesión de usuario, asignación viva a la wiki y controles de origen/CSRF aplicables. Admin sin asignación no obtiene acceso. |
| Agente | `POST /api/agent-memory/v1/semantic-search` (solo canal privado mTLS → stdio → router Insight) | Principal verificado por el canal, wiki asignada y permiso de lectura vigente para `client_id`/`project_id`. No se admite una identidad o wiki afirmada por el cuerpo. |

**Solicitud:** JSON `{"query":"..." ,"limit":5}` en web; agentes añaden `client_id` y `project_id` obligatorios. Se rechazan cadenas en blanco, campos desconocidos, consulta superior a 512 caracteres o al límite del tokenizador y `limit` no entero entre 1 y 20; por defecto 5. No se trunca la consulta en silencio.

**Respuesta:** `200 {"results":[{"record_id":"…","revision_id":"…","title":"…","source_ids":["…"]}]}`. Cada entrada aparece una vez, ordenada por distancia y luego identificador para resolver empates; la UI enlaza a la entrada y a fuentes mediante las rutas ya autorizadas. Solo se incluyen las referencias autorizadas; vacío se representa como `{"results":[]}`. No incluir consulta ni contenido en registros ni cachear respuestas privadas (`Cache-Control: no-store`).

**Errores:** `400` entrada inválida, `401` sin identidad (o rechazo de transporte antes del router), `404` indistinguible para wiki web inexistente/no asignada, `403` para agente sin alcance permitido, `503` genérico si la búsqueda no está habilitada o no se puede ejecutar. Ante una respuesta `503` la UI conserva el listado existente, sin simular coincidencias semánticas. No montar la ruta de agente en el router público.

**Orden de seguridad:** autorizar antes de usar el modelo; reaplicar identidad, ámbito, permisos, elegibilidad, referencias y cabeza vigente en la misma lectura SQL que selecciona y clasifica candidatos. Para Insight, mantener las condiciones vigentes de entrada activa, hecho verificado o decisión y referencias del ámbito. Ni la recuperación ni sus citas otorgan permisos. La web conserva sus reglas existentes de visibilidad, excluyendo entradas o revisiones no vigentes de la nueva operación.

**Web:** dentro de la wiki, conservar el listado y distinguir carga, sin coincidencias y servicio no disponible. Probar uso con teclado, foco y mensajes anunciados.

## Operación privada del índice

| Comando futuro | Resultado observable |
| --- | --- |
| `sipibrain semantic-index status --wiki-id <id> --profile-id <id>` | Lista entradas elegibles aún no disponibles dentro del ámbito autorizado: identificadores de registro y revisión, estado y código de fallo no sensible, si aplica. No altera el índice. |
| `sipibrain semantic-index retry --record-id <id>` | Reencola solo un trabajo fallido de la revisión vigente para el perfil configurado. Una repetición devuelve que ya está en cola o en curso sin crear otro trabajo. Una entrada no elegible, una revisión obsoleta o un ámbito no autorizado no se reencolan. |

Solo los operadores autorizados pueden usar la CLI. La autorización se aplica antes de consultar o modificar trabajos y no concede acceso al contenido de las wikis. No se imprimen contenido, consultas, credenciales ni detalles internos de inferencia.

## Habilitación

SC-003 se ejecuta en un candidato aislado con ambos canales activos allí. Registrar la versión del candidato, el perfil de modelo (incluido su digest) y el resultado de cada canal. En el servicio, usar un único control para ambos canales: activarlo solo con evidencia aprobada que corresponda a la versión y al perfil desplegados y con cobertura verificada de las entradas elegibles en el destino. Ante un fallo, cobertura incompleta o evidencia ausente o incompatible, ambos canales permanecen deshabilitados; no cambia la búsqueda actual.
