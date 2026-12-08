# SIPI Nexus: fragmento empresarial y confirmación de entrega

**Estado:** diseño de integración de SIPI Brain 001 (FR-014–FR-017, SC-008–SC-010), contrastado con el checkout local de Nexus `b3526e0` (6 de diciembre de 2026). No acredita integración real. El [piloto anterior](agent-exchange.md) y su aprobación humana (FR-006/SC-002) conservan su alcance.

**Regla:** Brain solo expone al conector de Nexus una proyección empresarial autorizada; Nexus la facilita al agente de la credencial; **solo Estimador puede confirmar que la incorporó a la conversación original**. Ni la respuesta de Nexus ni la señal «listo» constituyen ese recibo.

## 1. Compatibilidad con Nexus

Para Estimador, la base es la entrada **A2A JSON-RPC `/a2a/jsonrpc`**, no la entrada MCP para clientes CLI. Nexus autentica el `Authorization: Bearer` del agente contra su autoridad vigente y deriva el destinatario de esa credencial, no del cuerpo. El transporte entre servicios requiere un canal protegido y destinos autenticados y configurados; mTLS puede acordarse para el despliegue, pero no reemplaza Bearer ni es parte del contrato A2A comprobado.

| Paso | Contrato existente de Nexus | Regla de Brain y Estimador |
|---|---|---|
| Pedir | `request_context` con `company_id`, `client_id`, `project_id`, `purpose` y `person_email`; `contextId` en A2A. | Estimador mantiene del lado servidor el vínculo entre su conversación original, el `contextId` A2A, el ámbito y, al obtenerlo, el `request_id`. Un identificador escrito en un prompt no establece ese vínculo. |
| Esperar | `pending` no trae contenido. La señal «listo» envía solo `request_id` y `context_id` al destino registrado; su `2xx` acusa la señal. | No incorporar nada. Resolver la señal contra el vínculo original. Si la conversación cerró o cambió de ámbito, no recoger ni redirigir el contenido. |
| Recoger | `collect_context` con `request_id`, misma credencial de agente y mismo `contextId`; Nexus revalida autorización y vencimiento y permite una sola recogida. | Usar el mismo vínculo y controles que para la respuesta inmediata. Otra conversación, incluso del mismo agente, no puede reutilizarlo. |
| Confirmar | `delivered` de Nexus indica respuesta con contenido o recogida, no incorporación en Estimador. | Brain traduce ese estado a `awaiting_receipt` en su seguimiento y solo marca `confirmed` tras validar el recibo del apartado 3. |

## 2. Solo el fragmento autorizado

- **Identidad y permisos no son lo mismo.** Una asignación de wiki, el rol administrador o una credencial Bearer no conceden derechos empresariales. La fuente de autoridad designada permite o deniega para agente, empresa, cliente, proyecto, finalidad y referencias concretas. Leer y escribir en la wiki no autorizan exportar ni recibir. Nexus aplica esa decisión vigente: no es quien la aprueba.
- **Brain cierra el acceso al origen.** Su conector de bóveda de solo lectura verifica origen, pertenencia inequívoca a empresa/cliente/proyecto, permiso de salida y la autorización vigente antes de exponer contenido. Devuelve únicamente la proyección aprobada de cada fragmento, no el registro para que Nexus lo recorte. Nexus intersecta los identificadores de la decisión con el ámbito y vuelve a filtrar. Sin una autoridad verificable compartida, o si esa verificación falla, no se habilita el conector. El JSON de demostración de Nexus no es la autoridad de producción de Brain.
- **Fragmento inmutable.** Vincular `fragment_id` a una revisión y una proyección exactas mediante un manifiesto verificable emitido por Brain. El manifiesto se asocia a la solicitud, el destino, el ámbito y los identificadores y huellas de las proyecciones autorizadas; no contiene cuerpos. La referencia aprobada en la autoridad debe identificar inequívocamente esa versión; si cambia el texto o revisión, la aprobación anterior no vale. No incluir títulos, adjuntos, enlaces ni campos no aprobados. El contrato actual de Nexus devuelve `fragment_id` y `text`; el intercambio y verificación de ese manifiesto es una **extensión propuesta**, no un campo existente en A2A.
- **Canal solo empresarial.** En A2A, el objetivo es que `company_context` contenga solo los fragmentos aprobados y **no viaje ningún patrón global ni entrada privada**. El Nexus vigente puede adjuntar `global_patterns` de forma separada; para este perfil se requiere acordar y probar una modalidad del lado de Nexus que no los emita. No se considera suficiente recortarlos después de enviarlos. Mientras no esté disponible, no habilitar el flujo empresarial estricto con datos protegidos; si Estimador recibe una respuesta con patrones no vacíos, campos de memoria privada o contenido fuera del manifiesto, la rechaza completa y no confirma. No se consulta `own_experience` ni se escribe en ninguna memoria como parte de este flujo.

## 3. Recibo de Estimador — extensión pendiente de acuerdo

1. **Validar antes de incorporar.** Estimador contrasta respuesta y manifiesto con su vínculo local de `request_id`, agente y `contextId`, la conversación original y su ámbito activo. Comprueba la identidad del emisor del manifiesto y las huellas de los fragmentos exactos recibidos. Rechaza contenido alterado, extra o faltante y no crea una conversación alternativa. No se reutiliza una autorización vencida ni se reintenta ciegamente una recogida de resultado incierto.
2. **Incorporar una vez.** Estimador incorpora el contexto únicamente en la conversación original y registra el evento y la deduplicación por `request_id` y `contextId` sin guardar una copia como memoria reutilizable. Solo entonces emite el recibo. No se emite en un aviso, al descargar ni al poner el contexto en una cola.
3. **Confirmar con evidencia.** Estimador firma un recibo para Brain con una clave registrada para su runtime e independiente del Bearer. Firma versión, emisor, audiencia, `request_id`, `contextId`, referencia opaca a la conversación original, huella del manifiesto, identificador opaco del evento de incorporación y fecha. Brain comprueba firma y clave vigente, identidad, audiencia y coincidencia exacta con la solicitud y el manifiesto. Nexus, si actúa como relay del recibo, no lo firma ni modifica. El recibo no contiene texto.
4. **Conciliar sin reenviar.** El mismo recibo se acepta de forma idempotente; un recibo distinto para la misma entrega no sustituye al primero. Si se pierde la confirmación, consultar o reenviar únicamente el recibo de Estimador por la misma identidad, solicitud y conversación. Mientras no haya evidencia verificable, mantener `awaiting_receipt` o `indeterminate` si ya no puede determinarse la incorporación; nunca inferir `confirmed` ni volver a pedir el cuerpo automáticamente. La confirmación no acredita lectura humana.

El perfil anterior de pruebas firmadas en todos los enlaces no es requisito de compatibilidad A2A. Para este acuerdo se requieren un manifiesto de Brain y un recibo de Estimador verificables; quedan por pactar el formato interoperable de firma, la gestión de claves, las operaciones de consulta del recibo y la modalidad solo empresarial. No se declara que Nexus ni Estimador ya expongan esas extensiones.

## 4. Aceptación conjunta (SC-008)

| Escenario sintético | Evidencia requerida |
|---|---|
| A tiene `a1` y `a2`; hay coincidencias en B, C y ambas capas DepthWiki; solo se autoriza `a1` | En el mensaje A2A solo viaja la proyección aprobada de `a1`. No viajan `a2`, B, C, datos privados ni patrones globales. La respuesta mixta se rechaza sin incorporación. |
| Solicitud pendiente de X; luego se aprueba | La señal no lleva texto. Solo X puede recoger. Estimador incorpora exactamente una vez y Brain confirma solo con el recibo de X. |
| Credencial ajena, autorización revocada antes de recoger, manifiesto de ámbito distinto, revisión cambiada o conversación cerrada | No se entrega contenido si falla la autorización de origen; si falla la validación de destino, no se incorpora ni se confirma. Una segunda conversación recibe cero contexto. |
| Llega solo `2xx`, `delivered` de Nexus o un recibo con otra huella, agente o conversación | Brain no confirma; si se pierde el recibo válido, consultarlo no provoca un segundo envío de contenido. |

**Fuente del contraste:** Nexus `specs/001-context-mediation/contracts/agent-a2a.md` y `vault-source.md`; `specs/004-nexus-gap-closure/tasks.md`; implementación `apps/agents/sipi-nexus/src/nexus/application/context.py`. No se sustituye el contrato del otro repositorio ni se autoriza conexión a servicios reales.
