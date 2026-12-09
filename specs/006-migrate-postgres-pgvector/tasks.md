---
description: "Tareas de implementación de la feature 006"
---

# Tareas: Migración de SQLite a PostgreSQL con pgvector

**Entrada:** [plan](plan.md), [especificación](spec.md), [investigación](research.md), [modelo](data-model.md), contratos de [migración](contracts/migration.md) y [búsqueda](contracts/semantic-search.md), y [guía de validación](quickstart.md).
**Rama:** `006-migrate-postgres-pgvector` (sincronizada con `main` hasta migración `0021`). **Baseline:** `0bd7dd2`.
**Estado:** En progreso — Fases 1–4 (`T001`–`T021`, 21/36, MVP operativo US1 + US2) verificadas; US3 (`T022`–`T033`, búsqueda semántica) y cierre (`T034`–`T036`) pendientes.

`[P]` indica que el trabajo puede ejecutarse en paralelo con el par identificado, una vez cumplidos sus prerrequisitos y sin compartir archivos. Las rutas son relativas a la raíz; los archivos nuevos se crean donde se indica. Para cambios de comportamiento: observar RED antes del cambio, GREEN después y comparar con el baseline los resultados no modificados deliberadamente.

## Fase 1: Preparación

- [X] T001 [P] Preparar PostgreSQL 18 con pgvector 0.8.x en `scripts/postgres-test.compose.yml`; comprobar compatibilidad, fijar versión de parche e imagen por digest y habilitar roles separados de aprovisionamiento, traslado y runtime sin DDL. No publicar credenciales ni conectarse a entornos remotos.
- [X] T002 [P] Capturar en `backend/tests/fixtures/sqlite-006/` un origen sintético de `0bd7dd2` hasta la migración 0013, su DDL/digests y evidencia de los contratos vigentes (incluidos errores, orden, nulos y denegaciones); añadir origen vacío y variantes inválidas mediante fixtures reproducibles. No usar datos ni secretos reales.
- [X] T003 Montar en `backend/tests/common/postgres.rs` y `backend/tests/common/mod.rs` un destino descartable aislado por prueba o suite, con limpieza acotada y sin aceptar un DSN de producción; conservar los fixtures SQLite únicamente para el importador. Depende de T001.

## Fase 2: Fundamentos compartidos

- [X] T004 Escribir pruebas RED del esquema y del rol de runtime en `backend/tests/postgres_schema.rs`: esquema nuevo, extensión obligatoria, vínculos inválidos, historial inmutable, duplicados, autores técnicos y referencias de recibos.
- [X] T005 Diseñar las migraciones PostgreSQL en `backend/migrations/` bajo un esquema SQLx nuevo; conservar el DDL legado en `backend/tests/fixtures/sqlite-006/`. Aplicar literalmente los invariantes del modelo: «Preservar identificadores, hashes protegidos, actividad y roles. Administración no implica lectura.» y «El proyecto pertenece al cliente; se conserva idempotencia de envíos. La revisión cabeza debe pertenecer al mismo registro.»
- [X] T006 Completar en `backend/migrations/` las restricciones de procedencia, mantenimiento e integración: «Conservar bytes de fuentes y contenidos, referencias, autores y cadena de revisiones. Vínculos dentro de su ámbito e historial inmutable. Cargar referencias circulares con FK diferidas, ancestros primero y validar antes del commit.»; «Mantener secuencia, estado, relaciones e inmutabilidad; un solo conflicto pendiente por ámbito de unicidad vigente.»; «El autor técnico no es un usuario activo; un legado sin marca no se convierte en una identidad autorizada por inferencia. Mantener alcance, estado e idempotencia de recibos, y validar pertenencia de referencias entregadas.» Hacer pasar T004.

## Fase 3: US1 — Conservar los datos al cambiar de almacenamiento (P1)

**Objetivo:** conciliar el traslado antes de ceder autoridad a PostgreSQL.
**Prueba independiente:** importar una copia sintética, verificar el 100 % de registros y relaciones elegibles, repetir sin duplicados y ensayar fallos antes y después de habilitar escrituras (SC-001 y SC-004). El importador se puede probar sin la nueva API; la reapertura completa requiere también US2.

### Pruebas primero

- [X] T007 [P] [US1] Añadir pruebas RED del contrato `preflight/import/verify` en `backend/migrate/tests/cli_contract.rs`: códigos y estados, DB de destino ajena, origen vacío/corrupto/no admitido, reporte sin secretos y operaciones de lectura sin mutación.
- [X] T008 [P] [US1] Añadir pruebas RED de datos en `backend/migrate/tests/reconciliation.rs`: integridad por tabla, simular fallo antes del commit, reintentar con misma y distinta huella, comprobar huella del origen inalterada y ausencia de filas parciales o duplicadas.

### Implementación

- [X] T009 [US1] Crear el paquete aislado `backend/migrate/Cargo.toml` y `backend/migrate/src/main.rs` para `sipibrain-migrate`; leer el destino desde `SIPIBRAIN_DATABASE_URL` privada, no desde argv, y conservar SQLite fuera del runtime principal.
- [X] T010 [US1] Implementar en `backend/migrate/src/snapshot.rs` y `backend/migrate/src/preflight.rs` snapshot consistente mediante SQLite Backup API, lectura posterior solo lectura, validación de integridad/versión hasta 0013, `vector` disponible y destino dedicado. Detectar autores técnicos históricos sin marca sin conceder acceso; tratar el origen vacío sin crear datos de negocio.
- [X] T011 [US1] Implementar el mapa tipado en `backend/migrate/src/mapping.rs`: «El mapa de importación debe enumerar **todas** las tablas y columnas persistentes encontradas en el manifiesto admitido, y rechazar las no clasificadas.»; «No se importan sesiones ni las tablas de control del motor/SQLx; el destino genera sus propios metadatos.»; «Distinguir nulo, cadena vacía, booleano legado, texto y bytes; conservar el valor exacto cuando sea observable y mantener el orden de agregados donde forme parte del contrato.»
- [X] T012 [US1] Implementar en `backend/migrate/src/import.rs` y `backend/migrate/src/reconcile.rs` transferencia en una transacción, conciliación de conteos, claves, contenido tipado y relaciones, y manifiesto privado de huellas. «El registro del traslado confirmado se escribe con la importación.»; «No guarda DSN, hashes de contraseña ni valores de filas en reportes.»
- [X] T013 [US1] En `backend/migrate/src/cutover_state.rs` y `backend/migrate/src/main.rs`, implementar `preflight → imported → validated → writes_enabled`, conciliación por huella y rechazo de estados ajenos o ya promovidos. Documentar en `specs/006-migrate-postgres-pgvector/contracts/migration.md` el paso explícito del operador: bloquear el origen, comprobar conciliación e identidad del destino, y confirmar juntos `writes_enabled` y permisos de escritura del rol de ejecución. Los comandos del importador no promueven. Completar T007–T008.
- [X] T014 [US1] Ensayar en `backend/migrate/tests/recovery.rs` y `specs/006-migrate-postgres-pgvector/quickstart.md` el bloqueo del rol de ejecución antes del corte y el cierre de ambas rutas si una interrupción deja autoridad incierta. Recuperar el origen validado sin sesiones antiguas antes de habilitar el destino; después, recuperar PostgreSQL con almacenamiento intacto y contrastar los efectos de todas las operaciones confirmadas con un registro independiente. No reabrir si no se verifica. Medir snapshot, importación, conciliación y recuperación; repetir con todos los canales en T034.

## Fase 4: US2 — Mantener flujos e instalaciones (P1)

**Objetivo:** conservar los contratos actuales, arrancar desde cero y reabrir con la búsqueda actual aunque la semántica esté pendiente.
**Prueba independiente:** usar PostgreSQL vacío y, para paridad, una copia aislada migrada; verificar SC-002 sin habilitar la semántica. La prueba en base vacía no depende de ejecutar el importador.

### Pruebas primero

- [X] T015 [P] [US2] En `backend/tests/server_startup.rs` y `scripts/dev.test.mjs`, escribir pruebas RED de instalación vacía y arranque sin SQLite; comprobar diagnóstico sin secretos con DSN ausente o extensión faltante.
- [X] T016 [P] [US2] En `backend/tests/postgres_parity.rs` y `backend/tests/postgres_concurrency.rs`, escribir pruebas RED de CHECK/FK, autenticación y asignaciones, listados con orden/nulos/errores iguales, alta única, conflicto pendiente, idempotencia concurrente y recibos; incluir reautenticación y denegación después del corte.

### Implementación

- [X] T017 [US2] Portar SQLx a PostgreSQL en `backend/Cargo.toml`, `backend/Cargo.lock`, `backend/src/config.rs` y `backend/src/db.rs`; requerir DSN y extensión, separar inicialización/ejecución y definir el bloqueo transaccional de escritores de negocio. No inferir éxito o reintentar a ciegas ante un commit de estado incierto.
- [X] T018 [US2] Migrar identidad, sesiones y acceso en `backend/src/auth.rs`, `backend/src/access.rs` y `backend/src/api.rs`; usar `PostgresStore`, instalar su esquema durante inicialización y mantener verificación de contraseña, cookies/CSRF y asignaciones vigentes. No trasladar IDs de sesión.
- [X] T019 [US2] Portar las operaciones de negocio, validación de relaciones y consultas en `backend/src/services.rs`, `backend/src/integrations.rs` y `backend/src/insight_memory.rs`; aplicar el mismo bloqueo a todos los escritores, preservar agregados, tipos/errores observables y no hacer llamadas externas bajo el bloqueo.
- [X] T020 [US2] Portar `init-db`, alta, seed, servidor y stdio en `backend/src/main.rs`, `backend/src/pilot.rs`, `backend/src/local_memory_stdio.rs`, `scripts/local_memory_mtls.py` y `scripts/dev.mjs`; quitar dependencia del archivo legado sin cambiar `/context` ni `/records`. Actualizar ayuda y operación en `specs/006-migrate-postgres-pgvector/quickstart.md`.
- [X] T021 [US2] Pasar los fixtures SQL de `backend/tests/common/` y las suites con SQLite de `backend/tests/` a PostgreSQL; verificar T015–T016 y las suites existentes, incluido el mTLS sintético, en destino limpio y en una copia migrada con T013. Documentar en `specs/006-migrate-postgres-pgvector/quickstart.md` cualquier comprobación no ejecutada; no completar pruebas de integración real fuera del alcance.

## Fase 5: US3 — Recuperar conocimiento por significado dentro del ámbito autorizado (P2)

**Objetivo:** búsqueda separada para web y agentes, exacta y limitada a entradas vigentes autorizadas.
**Prueba independiente:** sembrar PostgreSQL con wikis y ámbitos sintéticos, corpus etiquetado y una fuente con coincidencia exclusiva; probar ambos canales, sin importar SQLite (SC-003).

### Pruebas primero

- [ ] T022 [P] [US3] Crear pruebas RED web en `backend/tests/semantic_web_contract.rs` y `frontend/src/tests/semantic-search.spec.ts`: contrato, CSRF, asignaciones actuales, 404 indistinguible, interfaz accesible y búsqueda actual operativa ante 503.
- [ ] T023 [P] [US3] Crear pruebas RED en `backend/tests/semantic_agent_contract.rs`: solo mTLS → stdio, principal verificado, alcance y revocación, 403/503, e igualdad de contratos existentes.
- [ ] T024 [P] [US3] Crear pruebas RED en `backend/tests/semantic_index.rs`: reservas recuperables, reintentos, exclusión de pasajes originales y cabezas obsoletas, publicación tardía, límites y ranking con resultados deduplicados. Definir corpus sintético multilingüe reproducible en `backend/tests/fixtures/semantic-006/`.

### Implementación

- [ ] T025 [US3] Añadir en `backend/migrations/0014_semantic_search.sql` (usar la siguiente numeración libre) y `backend/src/semantic_index.rs` perfil y trabajo: «Identifica un espacio vectorial único. Un cambio exige regenerar y volver a validar antes de activar.»; «Único por revisión/perfil; `pending → running → ready`, con `failed` reintentable y cancelación si la revisión deja de ser elegible. Una reserva expirada no bloquea el proceso indefinidamente.» Persistir `embedding vector(384)` por entrada/revisión/perfil/segmento e indexar los filtros relacionales.
- [ ] T026 [US3] Integrar en `backend/src/semantic_index.rs` y `scripts/semantic-inference/` inferencia privada persistente para web y stdio, candidato E5 multilingüe fijado por revisión/digest y sin descargas en ejecución. Registrar trabajo durable con la revisión o reconciliar idempotentemente; publicar solo conjuntos completos para la cabeza vigente. «Vectores finitos y no nulos para coseno. Usar título y cuerpo de la entrada, nunca texto de una fuente original. Segmentar de modo determinista por tokens sin exceder el límite del modelo, y agrupar por entrada antes de limitar resultados. No guardar texto duplicado en la tabla de vectores.»
- [ ] T027 [US3] Implementar en `backend/src/semantic_search.rs` el servicio y un control compartido de disponibilidad, desactivado por defecto. Autorizar antes de inferir y reaplicar alcance, vigencia y referencias en la misma lectura; ordenar por coseno exacto sin ANN. Validar límites, errores y `no-store`; no registrar consulta ni contenido. T032 implementa y prueba los controles de evidencia y cobertura.
- [ ] T028 [P] [US3] Montar la ruta web nueva en `backend/src/api.rs` y añadir el modo semántico en `frontend/src/api.ts` y `frontend/src/views/WikiView.vue`; mantener listo el listado actual, enlazar citas autorizadas y mostrar estados de carga/vacío/no disponible. Depende de T027.
- [ ] T029 [P] [US3] Montar la ruta privada en `backend/src/insight_memory.rs`, `backend/src/local_memory_stdio.rs` y `scripts/local_memory_mtls.py`; restringir a principal y permiso de cliente/proyecto vigentes y mantener las rutas previas. No montar la ruta en HTTP público. Depende de T027.
- [ ] T030 [US3] Escribir pruebas RED de la CLI privada en `backend/tests/semantic_operator_contract.rs`: estado por wiki/perfil, operador denegado, diagnóstico sin contenido, reintento idempotente, revisión obsoleta rechazada y búsqueda actual disponible.
- [ ] T031 [US3] Implementar `sipibrain semantic-index status` y `sipibrain semantic-index retry --record-id <id>` en `backend/src/main.rs`, `backend/src/semantic_ops.rs` y `backend/src/semantic_index.rs` según `specs/006-migrate-postgres-pgvector/contracts/semantic-search.md`; restringir a operadores autorizados y reutilizar la unicidad del trabajo para reencolar únicamente la revisión vigente. Hacer pasar T030.
- [ ] T032 [US3] Implementar y probar RED → GREEN el control único de activación en `backend/src/semantic_search.rs` y `backend/tests/semantic_activation.rs`. Ambos canales quedan deshabilitados por defecto y ante cobertura incompleta del destino, fallo de un canal o evidencia ausente o incompatible con el artefacto y el perfil desplegados. Restaurar un entorno no activa la búsqueda. Verificar con evidencia sintética que ambos canales se habilitan juntos cuando se cumplen los controles, y que el modo de ensayo con ambos canales activos solo está disponible en el entorno aislado. Completar esta tarea antes de fijar el candidato.
- [ ] T033 [US3] Una vez completada T032, fijar el artefacto candidato por digest y ejecutar T022–T024 y SC-003 sobre ese mismo artefacto, con ambos canales activos solo en el entorno aislado. Registrar en `specs/006-migrate-postgres-pgvector/quickstart.md` el digest del artefacto, el perfil y digest del modelo, el corpus, la latencia p95 y el resultado de cada canal: al menos 90 % con un resultado relevante entre los cinco primeros cuando existe, y cero resultados no autorizados o procedentes de pasajes originales. Confirmar que las rutas actuales siguen disponibles ante un fallo de inferencia. Habilitar ambos canales en el servicio solo con esa evidencia aprobada y la cobertura verificada en el destino. Si cambia el artefacto o el perfil, repetir SC-003 antes de habilitar.

## Fase 6: Cierre transversal

- [ ] T034 Repetir en `specs/006-migrate-postgres-pgvector/quickstart.md` el ensayo integrado de instalación, traslado y reapertura con semántica deshabilitada. Comprobar HTTP, CLI, seed y agentes a ambos lados de la transición, y reconciliar todas las operaciones confirmadas al recuperar PostgreSQL con almacenamiento intacto. Conciliar el candidato sin mutarlo (pruebas de escritura en copia separada). Documentar SC-001–SC-004, la ventana medida, responsables, prerrequisitos y resultados pendientes. No ejecutar un corte real.
- [ ] T035 Auditar en `backend/Cargo.toml`, `backend/src/` y `scripts/` que no queden SQLite en ejecución normal, credenciales en salida ni dependencias de la base del usuario. Ejecutar Cargo, Vitest y control de tipos según `specs/006-migrate-postgres-pgvector/quickstart.md`; registrar el resultado de cada comprobación.
- [ ] T036 Actualizar `AGENTS.md` como último paso de implementación, una línea por decisión transversal relevante de la feature 006.

## Dependencias y oportunidades de paralelo

```text
T001 ─┐
T002 ─┴─ preparación / fundamentos (T003–T006)
         ├─ US1 (T007–T014) ─┐
         └─ US2 (T015–T021) ─┴─ MVP operativo / ensayo integral
                             └─ US3 (T022–T033) → cierre (T034–T036)
```

- **US1:** T007 y T008 se escriben en archivos distintos tras T006; el importador y sus pruebas no necesitan la nueva API.
- **US2:** T015 y T016 pueden correr en paralelo después de T006. T017–T020 no comparten una entrega en paralelo; la prueba migrada de T021 requiere T013, pero la instalación vacía puede verificarse antes. No tocar simultáneamente los fixtures históricos desde US1 y US2.
- **US3:** T022–T024 pueden desarrollarse en paralelo sobre el runtime portado. Tras T027, T028 y T029 integran canales distintos. T030 → T031 prueba e incorpora la CLI privada; T032 completa el control de activación; T033 fija y valida el candidato antes de habilitarlo.
- **Cierre:** T034 → T035 → T036. Las tareas de código y operación con persistencia, autorización, concurrencia o entorno requieren la verificación independiente que corresponda según las reglas del repositorio; no se supone aprobación.

## Estrategia de implementación

1. Preparación y fundamentos → **US1 como primer incremento demostrable**: importación aislada y recuperación, sin habilitar servicio.
2. **MVP operativo = US1 + US2**: restauración ensayada, paridad de flujos y reapertura con búsqueda actual. No se publica búsqueda semántica parcial.
3. **US3**: activar la búsqueda semántica en ambos canales únicamente tras demostrar cobertura y aceptación. El corte real, despliegue y acceso a entornos o datos reales requieren autorización aparte.
