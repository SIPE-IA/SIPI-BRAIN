# Plan de implementación: SIPI-brain — Oficina ejecutiva

**Rama**: `codex/004-office-executive` | **Fecha**: 2026-11-18 | **Entrada**: [Especificación 004](spec.md)

## Resumen

Aplicar la dirección A a la interfaz Vue existente. Priorizar la jerarquía y el inventario en **Manage wikis**, distinguir estados sin depender del color y mantener **My wikis** utilizable con teclado y a 320 px. Cambiar composición y presentación solo donde lo pide la especificación, conservando rutas, asignaciones, permisos y contratos existentes.

## Contexto técnico

| Área | Decisión |
| --- | --- |
| Lenguaje y herramientas | Vue 3.5, TypeScript 5.9 y Vite 8, según los manifiestos existentes. Backend Rust 1.98.0 sin cambios. |
| Presentación | CSS compartido para colores, tipografía, foco y controles; CSS local para la composición de cada vista. IBM Plex Sans servido por la aplicación; sin peticiones a un CDN ni nuevas dependencias npm. |
| Datos | Sin migraciones, campos persistentes ni cambios de API. Los estados visuales derivan de las operaciones existentes. |
| Pruebas | Vitest, Vue Test Utils y jsdom para DOM e interacciones; Chromium de escritorio para geometría y teclado; un lector de pantalla para avisos; revisión humana separada para SC-010. |
| Objetivos observables | 1440 × 900 para densidad; 390 × 844 y 320 px de ancho para adaptación; contraste y objetivos de pulsación según SC-008. Sin objetivos nuevos de latencia o volumen. |
| Alcance | Cabecera, navegación, inicio de sesión, inventario y sus tres flujos, **My wikis** y componentes compartidos. **Manage assignments** y **Wiki activity** heredan la base sin cambios de composición ni comportamiento. |

## Control constitucional

| Principio | Antes de investigar | Revisión posterior al diseño |
| --- | --- | --- |
| Simplicidad y alcance | Limitar a presentación y validación. | Se conservan Vue, CSS, API y almacenamiento; no se incorpora otro sistema de diseño. |
| Memoria LLM Wiki y trazabilidad | No cambiar fuentes, registros, índice ni historial. | Sin cambios de persistencia. Referenciar evidencia aplicable de la 001 y verificar recuperación, separación y trazabilidad en el candidato cuando corresponda. |
| Aislamiento e intercambio mediado | Conservar fronteras de asignación y acceso; no implementar el mediador. | La UI no sustituye la autorización del servidor. No se presenta la verificación de identidad como autorización. |
| Contexto, no autoridad | Distinguir ausencia de destinos, error de operación y resultado de identidad. | El contrato visual separa estos estados sin reinterpretar respuestas. |
| Datos mínimos y protección | Usar exclusivamente cuentas, datos y destinos sintéticos. | Recursos de fuente locales y evidencia sin contraseñas, tokens ni contenido real. |

**Resultado de las dos revisiones:** sin violaciones de diseño. La entrega solo puede aprobarse con evidencia aplicable al candidato de persistencia, recuperación, separación, trazabilidad e intercambios permitidos y denegados. Si falta alguna evidencia, registrar qué falta y mantener la entrega bloqueada, aunque la validación visual haya concluido. Se puede reutilizar evidencia anterior si se justifica su aplicabilidad; las simulaciones no acreditan intercambio real.

Este control no incorpora el mediador al alcance de la 004. SC-004 y T025 de la 003 siguen pendientes y fuera de la aceptación visual de la 004.

## Estructura

| Ruta | Responsabilidad |
| --- | --- |
| [research.md](research.md) | Decisiones y alternativas de la fase 0. |
| [data-model.md](data-model.md) | Entidades existentes y transiciones de presentación. |
| [contracts/ui.md](contracts/ui.md) | Contrato visible, de accesibilidad y de preservación. |
| [quickstart.md](quickstart.md) | Preparación sintética y matriz de validación. |
| `frontend/src/App.vue`, `frontend/src/main.ts` | Cabecera, navegación, listado **My wikis** y punto de entrada de estilos compartidos. |
| `frontend/src/views/LoginView.vue`, `WikiAdminCreateView.vue`, `AgentConnectionForm.vue` | Inicio de sesión, inventario y formularios. |
| `frontend/src/tests/` | Pruebas de interacción y regresión sobre el cliente existente. |

## Secuencia propuesta de implementación

1. Base visual, cabecera y navegación; aplicar el estilo a inicio de sesión y **My wikis**; comprobar las superficies que heredan solo estilos.
2. **HU1:** organizar el inventario y las acciones y formularios administrativos sin cambiar sus guardas.
3. **HU2:** distinguir estados de guardado, refresco y conexión sobre las respuestas y guardas actuales; fijar las regresiones con dobles.
4. **HU3 y validación integral:** comprobar acceso asignado, teclado, adaptación y contraste; producir la evidencia sintética de demostración. `$speckit-tasks` detallará tareas y dependencias.

## Fase final: cierre de implementación

- [ ] Registrar la evidencia del candidato y declarar las comprobaciones pendientes sin confundirlas con la aceptación de la 003.
- [ ] Actualizar `AGENTS.md` con las decisiones de diseño y convenciones nuevas de esta feature, una línea por decisión, con referencia a la spec (p. ej. «[004] ...»). Incluir solo información transversal y relevante para futuras features.
