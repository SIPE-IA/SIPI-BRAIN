# Modelo de datos: alta de agentes y prueba de conexión

| Entidad | Campos y relaciones | Reglas |
| --- | --- | --- |
| Agente (existente) | `id`, `name`, `active`; cero o una wiki y cero o una configuración de conexión. | Identificador y nombre no vacíos tras quitar espacios exteriores. Alta activa. PK existente; un duplicado no cambia la fila. No incorporar otra operación de edición o baja. |
| Wiki (existente) | `id`, `name`, `agent_id`. | FK y unicidad sobre `agent_id`; solo agente activo elegible. No depende de conexión y no crea asignaciones. |
| Configuración de conexión (nueva) | `agent_id` PK/FK, `destination_id`, `expected_identity`, `revision` opaca. | Identidad no vacía, compatible con el contrato de identidad. Guardar solo una clave de catálogo aprobada y compatible. Generar revisión nueva en cada cambio efectivo en la misma escritura atómica; guardar los mismos valores no invalida. No guardar URL, secreto ni copia de la aprobación. |
| Destino aprobado (configuración del entorno) | Clave estable, etiqueta no sensible, puerto vigente, alcance del destino efectivo, contrato/adaptador y versión de aprobación; canal autorizado si aplica. | Puerto entero entre 1 y 65535; la aprobación abarca el destino efectivo, incluido el puerto. Una modificación aprobada conserva la clave y recibe una versión de aprobación distinta al activarse. Fuera de administración web. Proyectar solo clave, etiqueta y puerto al panel; una entrada retirada no se puede volver a seleccionar ni contactar. |
| Resultado de prueba (efímero) | Revisión probada y código cerrado: `verified`, `unreachable`, `identity_unverified`, `not_testable`. | Fuera de SQLite. No incluir respuestas remotas. Solo es aplicable a la revisión y aprobación vigentes; el panel no restaura resultados tras recargar. |

## Estados observables

- **Agente registrado → wiki creada**: operaciones independientes. Rechazar duplicados, agente inactivo o segunda wiki sin alterar lo existente.
- **Sin configuración → configurada → modificada**: la primera escritura crea la revisión; cada cambio efectivo sustituye la revisión anterior. Revocar el destino deja la configuración guardada pero no disponible para pruebas.
- **Puerto aprobado anterior → puerto actualizado y aprobado**: publicar no cambia el estado; activar la nueva versión sustituye el destino efectivo para esa clave. No modifica `destination_id`, `expected_identity` ni la revisión persistida de la configuración. Invalida la verificación anterior aunque se vuelva a un puerto usado previamente. Una edición sin aprobación no se activa ni aparece en el panel.
- **Sin resultado → prueba en curso → resultado**: el backend verifica aprobación antes de contactar y revalida configuración y aprobación antes de confirmar éxito. El panel borra el resultado al cambiar la configuración y descarta respuestas desplazadas por una revisión o solicitud nueva. Un fallo no muta agente, wiki ni asignaciones.

Permisos, fuentes, registros e historial conservan el modelo de la 001 y la proyección administrativa de la 002.
