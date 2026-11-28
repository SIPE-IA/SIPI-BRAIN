# MVP controlado de memoria de SIPI Insight (005)
Objetivo: completar solo T002–T011 en la carpeta principal, desde `257346f` en `codex/005-wiki-rfd-insight`.
Entrega: ask-on-risk; Rust/Cargo 1.98.0 (`+stable` local), SQLite temporal y pytest local de Insight, sin red.

## Specs
- S1. «Retoma T002–T011 con datos sintéticos, sin conectar el agente real ni crear otro worktree.» Fuente funcional: [tareas 005](../../specs/005-wiki-rfd-insight/tasks.md), [spec 005](../../specs/005-wiki-rfd-insight/spec.md), RF1, RF2, RF5 y CA1, CA3, CA4.
- S2. «guarda en un stash local solo los cambios ajenos a la 005, deja sus documentos en la carpeta principal y cambia a la rama 005.» Stash comprobado: `4d0885e37410b35fedde1197501048339f659090`.

- S3. «solo T012–T015 (HU2)»; recuperación por cliente/proyecto en conversación nueva, sin historial. Fuentes: RF2/RF3/RF5 y CA2–CA4, sin cita de HU3.

## Tasks
- [x] T012–T015 | S3 | inline | RED Rust y Python; recuperación autorizada desde SQLite y doble de Insight, con vacío, denegación y fallo distinguidos.
- [x] T002–T007 | S1 | inline | Arnés y frontera de servicio inyectada; RED/GREEN antes de integrar el guardado. Exploración de Insight delegada por cruce de repositorios; escritura en serie, sin worktree.
- [x] T008–T011 | S1 | inline | Guardado autónomo, idempotente y confirmado; prueba y verificación independiente (riesgo: autorización y transacción).
- [x] S2 | inline | 31 archivos no 005 en stash; ocho documentos 005 comprobados byte a byte tras cambiar de rama.

## Log
- L1. Sí, guarda en un stash local solo los cambios ajenos a la 005, deja sus documentos en la carpeta principal y cambia a la rama 005. Retoma T002–T011 con datos sintéticos, sin conectar el agente real ni crear otro worktree.
- L2. Checklist 7/7. Base LLMwiki `257346f`; Insight `749261a`, con contenido local preexistente que no se debe incluir en commits de la 005.
- L3. RED: contrato Rust 403/501; Python sin adaptador. GREEN: Rust 5/5 focal, 40/40 suite; diferencial humano 4/4; Insight 8/8. Verificación independiente Rust 6/6, Insight 4/4, sin bloqueador para el alcance sintético. CA3 completo, CA5 y el cierre siguen pendientes.
- L4. Riesgo 2 (identidad y autorización) y 4 (reintentos transaccionales); sin entrega remota ni datos reales. El cambio Rust supera el umbral orientativo de unas 400 líneas contando pruebas. No se incluyó en commits el contenido de Insight que ya existía sin seguimiento.
- L5. Hu2 autorizado: «Retoma $speckit-implement para la 005, solo T012–T015 (HU2), en mi carpeta principal. Usa datos sintéticos y deja pendiente el verificador real, sin conectar el agente real, hacer commits ni crear otro worktree.» Se ejecutará en serie entre repositorios para preservar los archivos locales sin crear worktrees. Riesgo 2: nueva lectura autorizada de antecedentes; verificación independiente antes de entregar.
- L6. RED: Rust 2/2 fallaron en 404; Insight 2/2 fallaron sin contexto. GREEN: Rust 2/2 en HU2, 7/7 regresión HU1 y 44/44 suite; Insight 10/10 en el entorno sintético. No se efectuó integración real ni se amplió el alcance.
- L7. La verificación independiente en copia temporal observó 10/10 de Python, pero no emitió un veredicto Rust; la comprobación focal del autor dio 9/9. La evaluación nativa marcó riesgo alto y el candidato de carpeta principal incluye cambios rastreados ajenos de .atl; no se inició una revisión mezclada ni se modificó el índice. Riesgos: 2 (autorización de lectura) y 3 (autorización compartida con guardado).
