# Auditoría de flujos — 2026-12-10

Basada en la demostración local del día y en las pruebas ejecutadas. No incluye una revisión de código línea por línea ni vuelve a probar las specs 001–009.

Estados: **Funciona** (probado hoy) · **Manual** (funciona, pero alguien lo hace a mano) · **Parcial** · **Falta**.

| # | Flujo | Estado | Observación |
|---|---|---|---|
| 1 | Entrar a la web de SIPI Brain y ver wikis | Funciona | Comprobado por API; las pantallas no se revisaron en navegador. |
| 2 | Generar un RFD con SIPI Insight | Funciona | Una sección quedó sin detalle al agotarse el límite del modelo; la línea de comandos no permite indicar revisor. |
| 3 | El RFD llega solo a SIPI Brain | Falta | Insight no envía nada a Brain ni a Nexus en esta instalación. El cliente de memoria de la spec 005 no se configuró. |
| 4 | Registrar una empresa nueva | Manual | Se hizo con un script que escribe en la base de datos; no se probó una vía desde la web. |
| 5 | Guardar una decisión desde la CLI (Nexus → Brain) | Funciona | Solo si la persona lo pide; solo registros nuevos, sin edición. |
| 6 | Captura automática de decisiones | Falta | Spec 010, T039. No existe el interruptor encender/apagar. |
| 7 | Leer desde la CLI lo guardado | Falta | Spec 010, T019: falta la consulta de fragmentos. |
| 8 | Guardar en DepthWiki privada | Manual | El grupo «empresas médicas» se escribió a mano. |
| 9 | Clasificar el conocimiento por sector | Falta | Objeto de la spec 011. |
| 10 | Proponer y aprobar un patrón global | Funciona | Probado con «guardar el RFD» como primer paso. |
| 11 | Reutilizar un proceso entre empresas | Falta | Spec 010, historia 4. |
| 12 | Agentes que entran solo por Nexus | Falta | Spec 010, historia 2. |
| 13 | Dos programadores sin pisarse | Parcial | Spec 010, historia 3: sin edición ni resolución de conflictos desde la CLI. |
| 14 | Publicar en la red por HTTPS | Parcial | El proxy se probó; el instalador no se ha ejecutado. |

## Hallazgos

1. **La cadena está cortada entre Insight y Brain** (flujo 3). Es el primer paso que el patrón global declara obligatorio y hoy depende de un script.
2. **Se guarda pero no se lee** (flujo 7). La memoria todavía no ayuda al siguiente agente.
3. **La web contradice la autorización vigente**: muestra «Local synthetic pilot» y «Do not enter real data».
4. **Costo del RFD**: 70 % se va en el paso de detalle, que reenvía todas las fuentes en cada requerimiento (7,03 USD en total).

## Orden sugerido

1. Flujo 3 (Insight → Brain).
2. Flujo 7 (lectura).
3. Spec 011, historias 1 y 2 (clasificar y ver grupos).
4. Resto de la spec 010 y spec 011, historias 3 y 4.
