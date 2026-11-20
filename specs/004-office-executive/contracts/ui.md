# Contrato de interfaz: Oficina ejecutiva

La interfaz permanece en inglés. Se conserva el cliente existente, sin rutas, operaciones, permisos ni formatos nuevos. Las reglas visuales (colores, escala, foco y dimensiones) se mantienen en la [especificación](../spec.md#dirección-a-reglas-de-diseño).

| Superficie | Comportamiento contractual |
| --- | --- |
| Inicio de sesión y cabecera | La vista domina sobre la marca; cuenta y **Sign out** son secundarios. Los controles de inicio de sesión conservan etiquetas y comportamiento. |
| Navegación | La vista activa presenta una señal no cromática además del color. **Manage assignments** y **Wiki activity** solo heredan la base. |
| **Manage wikis** | Nombre de wiki como dato principal y agente como dato secundario. **Create wiki** es la acción primaria; **Register agent** y **Configure connections** son secundarias. Inventario cargado y vacío no equivale a carga ni a fallo. |
| Formularios | Títulos distintos, etiquetas asociadas, **Agent** para crear una wiki y **Connection agent** para la conexión. Los controles deshabilitados no permiten acciones inválidas o repetidas ni aparentan estar disponibles. |
| **My wikis** | Representa solo las wikis asignadas a la sesión; no muestra acciones ni destinos administrativos a personas no administradoras. |
| Avisos | El mensaje está junto a la tarea y distingue espera, fallo, confirmación y confirmación con fallo de refresco. La actualización relevante se anuncia sin tener que moverle el foco. Un reintento de refresco no repite el guardado. |

En la configuración, **No approved destinations** describe un catálogo consultado con éxito y vacío. No es una prueba de identidad ni un error de red. Las respuestas conservan su significado:

| Resultado existente | Mensaje en la UI |
| --- | --- |
| `verified` | **Connection verified** |
| `unreachable` | **Destination did not respond** |
| `identity_unverified` | **Agent identity could not be verified** |
| `not_testable` | **Connection cannot be tested** |

Ningún resultado concede acceso ni indica un intercambio de información. Ver [contrato 003](../../003-admin-agent-onboarding/contracts/agent-onboarding.md) para la API que se conserva y [quickstart](../quickstart.md) para la matriz de aceptación.
