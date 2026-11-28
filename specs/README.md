# Índice de especificaciones de SIPI-brain

| Spec | Estado de la spec | Rama de implementación | Integración local | Evidencia de entrega |
| --- | --- | --- | --- | --- |
| [001 — Memoria colectiva](001-sipibrain-collective-memory/spec.md) | Publicado | `codex/sipibrain-mvp` | Spec en `main`; el incremento del MVP aún no está integrado. | [Tareas y comprobaciones pendientes](001-sipibrain-collective-memory/tasks.md). |
| [002 — Creación y supervisión de LLMwikis](002-wiki-admin-monitoring/spec.md) | Publicado | `codex/002-wiki-admin-monitoring` | No integrada en `main`. | [Tareas y evidencia](002-wiki-admin-monitoring/tasks.md). |
| [003 — Alta de agentes y prueba de conexión](003-admin-agent-onboarding/spec.md) | Publicado | `codex/003-admin-agent-onboarding` | Rama base incluida en `main` local. El adaptador mTLS del piloto se añadió en el árbol de trabajo de la 005. | [Identidad verificada en el piloto local](003-admin-agent-onboarding/quickstart.md#piloto-local-mtls-2026-11-23); SC-004/T022 cerrada para el piloto local sintético; T025 pendiente. |
| [004 — Office Executive](004-office-executive/spec.md) | En `main` local | `codex/004-office-executive` | Rama incluida en `main` local. | [Tareas y evidencia](004-office-executive/tasks.md). |
| [005 — Memoria persistente de SIPI Insight](005-wiki-rfd-insight/spec.md) | En trabajo local | `codex/005-wiki-rfd-insight` | Implementación parcial en el árbol de trabajo; no incorporada en `main`. | [Guardado y recuperación sin historial verificados](005-wiki-rfd-insight/quickstart.md#repetición-en-los-repositorios-originales); CA5 completa y cierre constitucional pendientes. |

«Publicado» es el estado de la especificación; no implica integración en `main`, publicación remota ni aceptación de la entrega.

## Relaciones entre las especificaciones

- **001 → 002:** La 001 define una wiki por agente, las asignaciones y el intercambio mediado. La 002 añade creación y supervisión desde el panel; el rol administrativo no sustituye la asignación necesaria para leer contenido.
- **002 → 003:** La 003 reutiliza el alta de wikis de la 002, añade el registro de agentes y separa la creación de la wiki de la configuración y la prueba de conexión.
- **001 y 003:** La prueba de la 003 verifica identidad, no concede acceso ni demuestra intercambio de conocimiento. La verificación del intercambio real autorizado sigue en la 001 y su evidencia se requiere para el cierre constitucional de la 003.

- **003 → 005:** La 003 comprueba la identidad del agente. La 005 reutiliza esa evidencia, exige permisos de lectura y escritura separados y comprueba el guardado y la recuperación de memoria. La prueba local no sustituye la aceptación completa ni el cierre constitucional.
