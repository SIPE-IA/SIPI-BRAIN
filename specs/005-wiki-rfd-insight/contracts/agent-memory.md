# Contrato propuesto — SIPI Insight ↔ LLMwiki (005)

**Estado:** diseño para implementar y probar; no describe endpoints ya desplegados. Superficie HTTP/JSON interna bajo `/api/agent-memory/v1`. No sustituye las operaciones humanas ni el chequeo 003.

## Seguridad y contexto común

El mecanismo de identidad de servicio se configura solo en el entorno autorizado y se prueba con un verificador controlado local. El servidor deriva principal, wiki asignada y permisos; el cuerpo no puede imponerlos. El host proporciona IDs canónicos de `client_id`, `project_id` y, donde aplique, `task_id`; el servidor comprueba el vínculo y el permiso de cada operación. El autor técnico se designa al crear una cuenta dedicada, inactiva y no interactiva; no se reclasifican cuentas humanas. El prompt del agente, un título de proyecto, un folio de RFD o una ruta local no son credenciales ni concesiones. El material de autenticación nunca llega al prompt, consultas de memoria, registros de uso ni citas.

## Operaciones

Rutas relativas a la base; detalles de validación y estado en el [modelo de datos](../data-model.md).

| Operación | Entrada principal | Resultado |
| --- | --- | --- |
| `GET /context` | Cliente y proyecto canónicos | Antecedentes confirmados con sus citas; las decisiones en disputa se devuelven aparte. En HU2, una consulta autorizada y exitosa incluye `preguntas_pendientes: []`; en HU4, el mismo campo devuelve las preguntas del cliente y proyecto autorizados. No devuelve consumo al contexto del modelo. |
| `POST /records` | Ámbito/tarea, identificador de envío, hecho o decisión y de 1 a 32 referencias distintas a fuentes comprobables de la misma wiki y proyecto | Referencias al registro y revisión confirmados. |
| `POST /records/{id}/revisions` | Ámbito/tarea, identificador de envío, revisión base y referencia comprobable a una fuente autorizada para el cliente y proyecto que identifica la decisión anterior y explicita el cambio o la contradice sin sustituirla | Nueva revisión confirmada, «disputa registrada» sin cambiar la revisión vigente, o «solicitud rechazada» sin modificar datos. En ambos resultados confirmados, conservar las referencias de origen y de la nueva evidencia. |
| `POST /pending-questions` | Ámbito/tarea, identificador de envío, pregunta y procedencia | Pregunta guardada como pendiente, separada del conocimiento confirmado. |
| `PUT /tasks/{task_id}/usage` | Ámbito/tarea, modelos observados y total verificable (admite ausencia) | Registro correlacionado. El host autorizado lo envía; no se expone como herramienta decidida por el modelo. |

Las citas usan referencias existentes de fuente y revisión o una lectura de detalle equivalente que aplique exactamente el mismo ámbito. El servidor exige al revisor una sesión válida, asignación vigente y un permiso de lectura activo para la combinación exacta de wiki, cliente y proyecto. Solo el responsable de permisos designado por SIPECOM puede conceder o revocar ese permiso por el canal aprobado. Comprobar su estado en cada solicitud; tras la revocación, la siguiente debe denegarse sin indicar si existe el recurso. Recibir un RFD o una cita no concede acceso. Para la revisión humana, la lectura propuesta `GET /api/wikis/{wiki_id}/insight-tasks/{task_id}/usage` devuelve ámbito, modelos observados y total o ausencia. Aplica la misma autorización de revisión humana que la apertura de citas. Esta operación no cambia las rutas existentes ni devuelve consumo al contexto del agente.

## Resultado y fallos

- Lectura autorizada sin datos: resultado exitoso con listas vacías. Una denegación o un fallo conserva su respuesta de error y no se reemplaza por una lista vacía.
- Petición inválida: error de validación. En `POST /records`, una lista vacía, duplicada o de más de 32 referencias se rechaza antes de abrir la transacción. Identidad no verificada: rechazo. Fuera de autorización: denegación uniforme sin devolver contenido ni indicar si existe el recurso; misma regla para lecturas directas por ID.
- Una fuente autorizada que contradice la revisión aún vigente sin declarar sustitución produce «disputa registrada» solo después de persistirla. Una lectura posterior autorizada devuelve esa decisión separada de los antecedentes confirmados. Una fuente no autorizada, una base desactualizada, evidencia no concluyente o un identificador reutilizado con contenido distinto producen «solicitud rechazada», sin modificar datos. Una fecha más reciente o una inferencia no constituyen prueba de sustitución. Ante respuesta perdida, repetir el mismo envío o declarar «guardado no confirmado»; nunca confirmar sin evidencia.
- Una concesión retirada impide nuevas operaciones. Las credenciales, destinos y condiciones reales están pendientes de autorización; no se infieren del código ni se añaden al repositorio.
