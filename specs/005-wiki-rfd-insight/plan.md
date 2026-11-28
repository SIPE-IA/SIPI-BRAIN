# Plan de implementación: memoria persistente de SIPI Insight (005)

**Fecha:** 2026-11-21 · **Spec:** [005](spec.md)  
**Rama de referencia de la 005:** `codex/005-wiki-rfd-insight` · **Checkout de planificación:** `codex/004-office-executive` · **Piloto integrado:** árbol de trabajo `codex/005-wiki-rfd-insight`.

## Resumen

Conectar SIPI Insight a su LLMwiki para guardar hechos y decisiones por cliente/proyecto y recuperarlos en una conversación nueva. Separar el conocimiento verificable de las preguntas pendientes y del registro de uso de cada tarea. Conservar las revisiones y sus citas. Validar primero sin servicios reales; habilitar el piloto solo con autorizaciones y evidencia de la 003.

## Contexto técnico

| Aspecto | Decisión |
| --- | --- |
| Servicios | SIPI-brain: Rust 1.98, Axum 0.8, SQLx 0.8.6 y SQLite. Insight: Python 3.12+ y el host del agente de su repositorio. |
| Integración | Contrato interno de agente, separado de las sesiones de navegador. El host de Insight vincula una tarea a IDs canónicos; el registro de uso observado sigue pendiente. El piloto agrega un adaptador mTLS optativo y acotado a loopback, separado de la API de navegador; no agrega una pasarela general ni otro almacén. |
| Almacenamiento | Reusar conocimiento, fuentes y revisiones existentes. Agregar persistencia separada para tareas, consumo y preguntas pendientes; no incluir conversaciones completas, secretos ni RFD completos. |
| Interfaz humana | Mantener Vue 3/TypeScript, el RFD existente y sus citas. La consulta humana de pendientes y consumo reutilizará la superficie de revisión autorizada; no rediseñar la UI ni los flujos de la 004. |
| Verificación | Pruebas Rust de contrato/persistencia, pruebas controladas del host Insight y aceptación CA1–CA8; prueba real aparte. Piloto ejecutado en Windows en loopback, con Insight y modelo local reales y datos sintéticos. No se ha validado un destino fuera de ese entorno. |
| Alcance y rendimiento | Un agente y una wiki asignada; búsqueda limitada al par cliente/proyecto. Usar los plazos del entorno aprobado y no prometer un objetivo de latencia sin línea base. |

## Verificación de la constitución

| Control | Antes del diseño | Resultado del diseño |
| --- | --- | --- |
| Simplicidad y alcance | Un agente real y una wiki propia. | Reutilización de almacén y proyecto actual; RFD como recorrido de prueba. |
| Memoria y trazabilidad | Persistencia, procedencia y contexto son obligatorios. | Revisión inmutable y atribuible, con reapertura y recuperación en otra conversación. Para cambiar la vigencia se exige una fuente autorizada que documente la sustitución explícita y una base aún vigente. Una contradicción autorizada sin sustitución se registra como disputa aparte: no cambia la revisión vigente ni se devuelve como conocimiento confirmado. |
| Aislamiento | Prohibido compartir sin mediación y autorización. | Permisos independientes por operación y par canónico. Los revisores requieren sesión, asignación y permiso de lectura específico, concedido o revocado por el responsable designado por SIPECOM. La 005 no implementa intercambio entre wikis. |
| Contexto y datos mínimos | Distinguir hechos, decisiones, preguntas y secretos. | Solo hechos/decisiones comprobables como conocimiento; preguntas y uso separados; exclusión de secretos y del historial completo. |
| Evidencia y revisión | Resultados controlados y reales deben distinguirse. | CA1–CA8 mapeados en el quickstart. CA5 exige evidencia de identidad, permisos y ejecución real. El cierre constitucional exige además la evidencia aplicable de intercambio mediado permitido y denegado de la 001 (T038); CA5 no la sustituye. |

**Resultado de la revisión de diseño:** no se identifican excepciones constitucionales para planificar. El diseño no acredita el piloto real ni el cierre constitucional. Si falta la evidencia aplicable de la 001 (T038), registrar «Cierre constitucional pendiente»; esto no bloquea las pruebas controladas ni impide registrar CA5 por separado.

## Estructura del proyecto

- Documentación de 005: [research.md](research.md), [data-model.md](data-model.md), [contrato](contracts/agent-memory.md) y [quickstart.md](quickstart.md). El seguimiento vive en [tasks.md](tasks.md).
- SIPI-brain: `backend/src/`, `backend/migrations/` y `backend/tests/`. Extender la frontera de servicio sin modificar las rutas humanas por compatibilidad. Usar el frontend existente solo para lectura autorizada si no hay una superficie existente que ya cubra esa evidencia.
- SIPI Insight: `apps/agents/sipi-insight/` en su repositorio local. Integrar el contexto y el registro de uso en el host y sus pruebas. El código local observado no acredita despliegue ni permisos.

## Fases

0. **Investigación:** confirmar límites de autorización, reutilización del almacén y procedencia de la medición. Decisiones en [research.md](research.md).
1. **Diseño:** contrato interno, almacenamiento y recorrido de aceptación en los artefactos de esta spec.
2. **Implementación futura:** pruebas RED primero; frontera de identidad y ámbito; guardado, consulta y revisión transaccional; preguntas y uso por tarea; integración Insight y comprobación de citas. En HU2, la respuesta autorizada y exitosa reserva `preguntas_pendientes: []`; HU4 conecta su almacenamiento y añade la recuperación de disputas sin cambiar ese campo. Los errores no se convierten en listas vacías. Mantener inactiva la conexión real hasta disponer de verificación 003 y permisos independientes en los sentidos necesarios.
3. **Validación futura:** ejecutar escenarios controlados, regresiones humanas, verificación independiente de autorización y concurrencia, y luego el piloto con el agente real. Registrar evidencia no sensible; no marcar CA5 en ausencia de ella.

## Estado del piloto local

La autenticación de servicio usa certificados de cliente y servidor. LLMwiki verifica la huella del agente para la prueba de la 003; en memoria, el adaptador local comprueba la huella cliente y pasa la identidad por tuberías anónimas al backend Rust, que aplica los permisos por ámbito. Insight exige además un certificado de operador para los pedidos del piloto y usa Ollama local. El arranque habitual no activa el piloto. La [evidencia](quickstart.md#repetición-en-los-repositorios-originales) cubre guardado y recuperación sin historial en el ámbito sintético; no acredita CA5 completa ni cambia el cierre constitucional. El lanzador operativo usado para dejar los servicios activos es externo al repositorio; su incorporación reproducible no forma parte de esta reconciliación.

## Complejidad

Sin excepciones al alcance: no se incorpora otro almacén, pasarela general de agentes ni una nueva bóveda.

## Fase final: cierre de implementación

- [ ] Registrar evidencia por CA y distinguir las pruebas controladas de CA5. La 005 no se declara cerrada hasta vincular en la guía de validación la evidencia aplicable de intercambio mediado permitido y denegado de la 001 ([T038](../001-sipibrain-collective-memory/tasks.md)). Si falta, registrar «Cierre constitucional pendiente». No modificar los criterios de la 001 ni de la 003.
- [ ] Actualizar `AGENTS.md` como último paso de implementación, solo con decisiones y convenciones transversales de la 005 que sean útiles para futuras features.
