# Modelo de datos y estados de presentación

No se introducen entidades, migraciones ni cambios de API. Los tipos de origen están en `frontend/src/types.ts`. Esta tabla refiere solo al subconjunto usado por la interfaz.

| Entidad existente | Datos y relaciones |
| --- | --- |
| Sesión y usuario | Sesión anónima o usuario autenticado con `id`, `username` y `role`. Se utiliza el flujo de sesión existente; los valores de autenticación no se exponen en la evidencia. |
| Wiki asignada | `id`, `name`, `agent_id`; la relación usuario–wiki usa `user_id` y `wiki_id`. **My wikis** muestra las wikis devueltas para la sesión. |
| Inventario administrativo | `WikiAdminIndex.items` contiene `WikiAdminItem` con `id`, `name` y `agent`; `eligible_agents` contiene los candidatos aceptados por el flujo vigente. Un inventario cargado puede tener cero filas y agentes elegibles. |
| Agente | Identificador, nombre, estado activo y resumen de conexión opcional. Se conserva la validación vigente de identificador, nombre y selección. |
| Configuración y prueba de conexión | La configuración existente identifica el destino aprobado, la identidad esperada y su revisión. El resultado corresponde a la revisión probada, es transitorio y no modifica roles, asignaciones ni permisos. |

## Transiciones observables

| Flujo | Transiciones e invariantes |
| --- | --- |
| Consulta de inventario | Cargando → lista válida (con filas o vacía) o error. No confundir una consulta fallida con un resultado vacío. Con una lista anterior que sigue siendo válida para mostrar, no borrarla por un fallo de refresco. |
| Alta de agente o de wiki | Incompleto → listo → guardando → guardado o error. No iniciar solicitudes con entradas incompletas ni duplicarlas durante la espera. Si el guardado se confirma y luego falla la lectura, conservar la confirmación y permitir reintentar solo la lectura. |
| Configuración de conexión | Cargando → catálogo disponible, vacío confirmado o error. Guardar configuración y probar identidad son operaciones distintas. Una prueba no se habilita si la configuración no cumple sus guardas existentes. |
| Prueba de identidad | En curso → `verified`, `unreachable`, `identity_unverified` o `not_testable` si responde el contrato existente. Un fallo de solicitud es distinto de estos resultados; se descartan respuestas obsoletas según las guardas actuales. |

Los nombres y relaciones anteriores describen el dominio, no un nuevo modelo persistente ni otra máquina de estados en código. Ver [contrato de interfaz](contracts/ui.md).
