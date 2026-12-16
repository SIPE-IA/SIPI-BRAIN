# AGENTS.md — SIPI-brain

## Propósito
Gestor de LLM wikis para agentes de IA: memoria persistente por agente,
con fuentes originales, conocimiento sintetizado, referencias, índice e historial.

## Stack
Backend: Rust. Frontend: Vue 3 + TypeScript.
Este stack es la instrucción vigente del usuario; el plan de
specs/001-sipibrain-collective-memory/plan.md describe backend Rust y frontend Vue 3 + TypeScript.

## Desarrollo local
La base ejecutable está en backend/ (Cargo) y frontend/ (npm/Vite).
El quickstart de specs/001-sipibrain-collective-memory/ distingue comandos y resultados
comprobados de las historias pendientes. El estado por tarea y su evidencia viven en
specs/001-sipibrain-collective-memory/tasks.md; no presentar tareas pendientes como verificadas.

## Convenciones
- Preferir cambios mínimos, reutilizar patrones y no ampliar alcance sin permiso.
- Código, identificadores y UI en inglés; documentación técnica en español profesional.
- Conservar fuentes originales; distinguir hechos, decisiones y suposiciones.
- Aislar wikis por agente; compartir solo mediante mediación autorizada.
- No guardar secretos en código, memoria, prompts ni registros.
- [010] SIPECOM autorizó el 2026-12-10 usar datos reales de clientes en demostraciones; las pruebas automatizadas siguen usando datos sintéticos.
- Verificar cambios con pruebas y declarar comprobaciones pendientes.
- [003] La verificación de conexión de agentes depende únicamente del catálogo aprobado y activo del entorno (incluido `port` de solo lectura); nunca aceptar puertos desde el cliente ni habilitar el doble sintético fuera de `local-connection-fixture` + `SIPIBRAIN_LOCAL_FIXTURE_CATALOG` en loopback.
- [004] Mantener la tipografía IBM Plex Sans y su licencia como recursos locales; centralizar la base visual común en `frontend/src/styles/office-executive.css`.
- [004] En formularios, distinguir una lectura vacía confirmada de un fallo, y no repetir un guardado confirmado al reintentar un refresco.
- [005] Las rutas de memoria de agentes exigen principal verificado por canal privado (`mTLS → stdio`), permisos separados de lectura/escritura por `(client_id, project_id)` y lecturas multi-sentencia bajo `REPEATABLE READ READ ONLY`; la revisión humana de citas/uso exige además `insight_human_project_permissions` activo con denegación uniforme `404`.
- [006] El runtime principal opera exclusivamente sobre PostgreSQL 18 + `pgvector` 0.8.7 vía `SIPIBRAIN_DATABASE_URL` (sin dependencias SQLite en `backend/Cargo.toml`); la importación legada vive aislada en `backend/migrate/`.
- [006] La búsqueda semántica por coseno exacto permanece desactivada por defecto mediante el control único compartido `semantic_activation_state` para web y canal privado mTLS → stdio, nunca indexa `original_sources.body` y usa inferencia local sin descargas fijada por SHA-256.
- [009] El grafo de dependencias técnicas (`tech_entities`, `tech_dependency_edges`, `tech_dependency_disputes`, `tech_entity_knowledge_links`) y la recuperación híbrida (`POST .../hybrid-context`, cuota mixta 70 % semántica / 30 % expansión en grafo) viven en PostgreSQL 18 + `pgvector` sin motores externos, exigen `REPEATABLE READ READ ONLY` en recorridos `WITH RECURSIVE ... CYCLE` (1–3 saltos), bloquean aristas empresa A ↔ B y clientes distintos, emiten eventos mínimos en `wiki_events` filtrados por compartimento, aíslan el canal privado de agentes exclusivamente en `mTLS → stdio` (`404` en HTTP público) y degradan de forma explícita cuando la semántica está deshabilitada o no disponible sin afectar el grafo estructural.
- [012] Con `SIPIBRAIN_SEMANTIC_MODEL_DIR` (y `SIPIBRAIN_PYTHON` con `scripts/semantic-inference/requirements.txt`) se usa el modelo local `multilingual-e5-small` y se indexa en segundo plano; sin la variable se usa el perfil determinista de pruebas. Las líneas de similitud de `GET /api/sectors` se calculan al leer, solo entre registros visibles de la misma empresa, y no se almacenan. La activación exige la CLI `semantic-index activate`.
- [013] La persona de un aporte de CLI se identifica por el `person_email` que declara el CLI (no verificado) y que un administrador asocia a un usuario; sin asociación se responde `403` y no se guarda el texto. Agrupar por persona nunca amplía los permisos por empresa.
- [014] Con `SIPIBRAIN_RELATION_MODEL` (p. ej. `claude-haiku-5-5`), el CLI de Claude revisa los pares de registros parecidos de una misma empresa y el texto sale a Anthropic; sin la variable no se envía nada. El veredicto se guarda por par de revisiones en `record_relations` y no se vuelve a pedir; no activarlo sobre datos reales sin la confirmación de SIPECOM.
- Commits convencionales, sin atribución a IA; Makefiles con targets canónicos y alias universales.

## Cierre de una feature

Solo cuando el usuario pida explícitamente «cerrar la feature», ejecutar en este orden:

1. Revisar `git status`. Si hay cambios pendientes de la feature, hacer los commits correspondientes y confirmar que el árbol de trabajo quede limpio. Si quedan cambios ajenos, detenerse sin incluirlos.
2. Ejecutar las pruebas del proyecto. Si alguna falla o no se puede ejecutar, detenerse antes de cambiar de rama.
3. Guardar el nombre de la rama de la feature y ejecutar `git checkout main`. Si `main` no existe localmente, detenerse sin sustituirla por otra rama.
4. Ejecutar `git merge --no-ff -m "merge feature NNN:<nombre>" <rama-feature>`, sustituyendo `NNN` y `<nombre>` por los valores de la feature. Este mensaje es la excepción al formato de commits convencionales. Si el merge falla, no borrar la rama.
5. Borrar solo la rama local de la feature con `git branch -d <rama-feature>`, sin forzar.
6. Mostrar la salida de `git log --oneline --graph -10`. No hacer push como parte del cierre.

Las reglas de producto viven en .specify/memory/constitution.md y el estado del producto en specs/README.md
