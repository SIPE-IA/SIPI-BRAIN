# Plan de implementación: alta de agentes y prueba de conexión

**Rama de la especificación:** `codex/003-admin-agent-onboarding` | **Fecha:** 2026-11-18 | **Especificación:** [003](spec.md)
**Contexto local:** esta actualización de planificación selecciona explícitamente el directorio de la 003 sin cambiar de rama ni modificar `.specify/feature.json`.

## Resumen

Ampliar el panel administrativo para registrar el primer agente, crearle una wiki reutilizando el flujo 002 y verificar su identidad contra un destino compatible preaprobado. Alta, wiki y prueba son independientes. La prueba no concede permisos, no usa contenido y no se confunde con el intercambio de la 001.

**Ampliación FR-008 / SC-005:** la persona responsable autorizada cambia el puerto de SIPI Insight en el catálogo del entorno. Después de activar la versión aprobada, el panel muestra el puerto vigente al refrescar y una nueva prueba usa esa versión. No hay editor de puertos en el panel ni migración de SQLite para este cambio.

## Contexto técnico

| Aspecto | Decisión |
| --- | --- |
| Lenguaje y dependencias | Rust 1.98 (edición 2024), Axum 0.8, Tokio, SQLx/SQLite; Vue 3.5, TypeScript 5.9 y Vite 8 según manifiestos locales. Reutilizar las dependencias y guardas existentes; el transporte real depende del contrato aprobado. |
| Persistencia | Tablas existentes para agente y wiki; una configuración opcional por agente. Resultados de prueba efímeros. Catálogo autoritativo del entorno, versionado y activado de forma atómica fuera del panel, en el backend en ejecución y sin reinicio; la lectura al arrancar no basta. La activación del catálogo, el inicio del contacto y la confirmación del resultado tienen un orden inequívoco. Si no se puede comprobar la aprobación vigente, no se inicia el contacto ni se confirma el éxito. |
| Pruebas y plataforma | Aplicación web local del piloto. Integración Rust con SQLite temporal y doble local controlado; pruebas de la vista con Vitest y Vue Test Utils; aceptación separada desde el panel con un agente SIPI real autorizado. |
| Límites | 10 s totales iniciales (hasta 3 s de conexión si el transporte lo permite); sin reintentos automáticos ni redirecciones. No se fija un SLO de negocio no solicitado. |
| Alcance | Registro, reutilización de alta de wiki, configuración y prueba. Sin aprobación de destinos desde el panel, descubrimiento automático, credenciales nuevas ni intercambio. |
| Puerto activo | Conservar la clave y la identidad de la configuración guardada. El catálogo activo es la única autoridad del puerto. Extender la lectura administrativa con `port`; conservar las entradas de guardado y prueba. No se introduce un transporte ni dependencia nuevos para SC-005. |

## Verificación constitucional

| Principio | Evaluación previa | Reevaluación tras el diseño |
| --- | --- | --- |
| 1. Simplicidad y alcance | Reutilizar la 002; separar las tres historias. | Conforme: sin editor de destinos, nueva bóveda ni historial de pruebas. |
| 2. Memoria basada en LLM Wiki | Preservar los flujos de contenido existentes. | Conforme: no se modifican fuentes, síntesis, índice ni historial. |
| 3. Aislamiento e intercambio mediado | La administración no otorga lectura. | Conforme: no se tocan asignaciones ni se invoca el mediador; una prueba exitosa no autoriza intercambio. |
| 4. Trazabilidad verificable | Correlacionar la operación con el agente y la configuración, sin contenidos. | Conforme en diseño: revisión y estado acotados; evidencia no sensible en la validación real. |
| 5. Contexto, no autoridad | No tratar memoria, disponibilidad o configuración como permiso. | Conforme: el servidor verifica aprobación vigente e identidad por separado. |
| 6. Datos mínimos y secretos | No exponer ni persistir credenciales en las entidades de la 003. | Conforme: clave opaca, identidad y revisión; el canal autorizado permanece fuera del panel. |
| Verificación | Casos observables y prueba real no sustituible. | **Verificación de entrega pendiente.** Además de SC-001 a SC-005, el cierre exige evidencia aplicable al candidato de persistencia, recuperación, separación, trazabilidad e intercambio permitido y denegado. SC-005 comprueba el cambio de puerto con un doble; no sustituye SC-004. SC-004 acredita identidad, no intercambio. Si falta evidencia constitucional, informar el resultado como parcial y no cerrar la entrega. Ver [evidencia de cierre](quickstart.md#evidencia-de-cierre-constitucional). |

## Estructura del proyecto

- Diseño: [investigación](research.md), [modelo de datos](data-model.md), [contrato API/panel](contracts/agent-onboarding.md), [guía de validación](quickstart.md).
- Backend: `backend/src/agent_connection.rs`, `backend/src/api.rs` y `backend/tests/agent_onboarding_connection.rs` para la ampliación. Reutilizar catálogo, guardas y revalidación; conservar las rutas y las tablas existentes.
- Frontend: `frontend/src/api.ts`, `frontend/src/views/` y `frontend/src/tests/`. Reutilizar el cliente y la vista administrativa existente; gestionar resultados asíncronos por revisión.

## Fases 0 y 1

- **Fase 0:** decisiones de persistencia, catálogo, identidad, límites y vigencia en [research.md](research.md).
- **Fase 1:** diseño local y criterios observables documentados. Riesgos a cubrir en implementación: concurrencia en el alta, permisos administrativos, contacto restringido y resultados obsoletos.
- **Secuencia propuesta para FR-008:** primero fijar las regresiones con dos puertos y con respuestas demoradas. Luego proyectar el puerto vigente en la lectura del catálogo y verificar la sustitución de la aprobación en el backend. Por último, mostrar el puerto al refrescar **Approved destination**, conservar selección e identidad y descartar resultados de solicitudes anteriores. Validar [SC-005 de forma controlada](quickstart.md#cambio-controlado-de-puerto-sc-005).
- **Bloqueo de entrega real:** no se identificó un contrato concreto de identidad SIPI en el repositorio. No inventar un adaptador ni declarar completado SC-004. El trabajo local con dobles puede avanzar; la prueba real requiere contrato, destino, operación y canal autorizados, y evidencia desde el panel.

## Complejidad

Sin excepciones constitucionales de diseño. El puerto se muestra solo a administradores y no da autoridad para contactar ni conceder acceso. [tasks.md](tasks.md) conserva las tareas y la evidencia histórica e incorpora T026–T031 para FR-008 y SC-005. La ampliación sigue pendiente de implementación y validación; la prueba controlada de SC-005 no sustituye la aceptación real de SC-004.

## Fase final: cierre de implementación

- [ ] Actualizar `AGENTS.md` con las decisiones de diseño y convenciones nuevas de esta feature, una línea por decisión, con referencia a la spec (p. ej. «[003] ...»). No incluyas entradas por incluir, asegúrate siempre de que es información transversal y relevante para el proyecto que puedan aprovechar futuras features.
