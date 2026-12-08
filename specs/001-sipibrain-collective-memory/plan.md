# Implementation Plan: SIPI-brain — LLMwikis por agente

**Branch**: `codex/sipibrain-mvp` (identificador lógico de Spec Kit: `001-sipibrain-collective-memory`). **Date**: 2026-11-16 (actualizado: 2026-12-07). **Spec**: [spec.md](spec.md).

**Input**: `specs/001-sipibrain-collective-memory/spec.md`, incluidas las aclaraciones de 2026-11-16 y 2026-12-04, la definición de RFD y la arquitectura de tres capas con frontera SIPI Nexus.

**Estado**: Piloto Rust + Vue 3 + TypeScript y núcleo sintético local de **US6 (`FR-014`–`FR-017`)** implementados y comprobados con datos ficticios (**79/85 tareas** verificadas en `tasks.md`: 63/67 del piloto + 16/18 de US6). La aceptación con servicios reales (`SC-002`: `T036`–`T038`, `T052`; y `SC-008` real con SIPI Nexus/Estimador: `T084`–`T085`) permanece bloqueada. No autoriza información ni secretos reales.

## Summary

Stack obligatorio del [AGENTS.md](../../AGENTS.md): **backend Rust; frontend Vue 3 + TypeScript**. Este plan sustituye la propuesta tecnológica anterior sin modificar las reglas de producto. Backend Axum/Tokio con API JSON y cliente Vue/Vite, desplegados bajo un mismo origen local; proxy explícito para desarrollo, sin CORS general.

Cada agente mantiene una LLMwiki lógica propia. Varios programadores aportan solo a las wikis asignadas por el administrador. SQLite conserva fuentes originales inmutables, revisiones Markdown, referencias, revisión humana, índice y eventos. Ante ediciones concurrentes conserva ambas propuestas y el administrador resuelve manualmente, sin ganador automático ni restauración general.

Windows Credential Manager se integra desde Rust mediante windows-sys con persistencia explícita CRED_PERSIST_LOCAL_MACHINE. Valores secretos fuera de base de conocimiento, sesiones, logs y contexto de agentes. Adaptadores de Insight/Estimador solo tras recibir contratos y autorización reales; conexión por puertos no sustituye recuperación de RFDs. Este párrafo describe el piloto anterior; no presupone una conexión real con SIPI Nexus. Un RFD es un requerimiento funcional individual de su proyecto.

### Arquitectura objetivo: tres capas, permisos empresariales y contrato Nexus

La [arquitectura de memoria](spec.md#arquitectura-de-memoria) y FR-014–FR-017 definen la dirección de la 001: LLMwiki por agente con compartimentos empresariales (`CompanyCompartment` / `CompanyPermission` / `CompanyFragment`), `DepthWiki privado` del agente (`PrivateExperience`) y `DepthWiki global` de patrones generalizados y aprobados (`GlobalPatternCandidate` → `GlobalPublicationDecision` → `GlobalPattern`). SIPI Nexus facilita solo el contexto empresarial autorizado; la aprobación manual del piloto se conserva. Los resultados del piloto anterior (63/67) no acreditan SC-008–SC-010. El [modelo de ámbitos empresariales y capas DepthWiki](data-model.md#modelo-objetivo-ámbitos-empresariales-transferencia-y-capas-depthwiki), el [contrato de capas DepthWiki](contracts/depthwiki.md) y el [contrato lógico de Nexus](contracts/nexus-context-exchange.md) definen entidades, permisos, proyección de fragmentos y separación estructural entre capas. La [compatibilidad A2A](contracts/nexus-context-exchange.md#1-compatibilidad-con-nexus) conserva Bearer, solicitud, recogida y contexto de Nexus. La modalidad solo empresarial, el manifiesto de Brain y el [recibo de Estimador](contracts/nexus-context-exchange.md#3-recibo-de-estimador--extensión-pendiente-de-acuerdo) son extensiones por acordar con Nexus y Estimador; el estado de Nexus no acredita incorporación. La implementación sintética local (`T068`–`T083`) y la aceptación con servicios reales (`T084`–`T085`) quedan pendientes.

## Technical Context

**Lenguaje y versiones**: Rust/Cargo 1.98.0 y Node 24.22.1/npm 11.19.1 comprobados en Windows. Los manifiestos fijan los requisitos de versión y `backend/Cargo.lock` y `frontend/package-lock.json` fijan el grafo de dependencias. Código/UI en inglés; documentación técnica en español profesional.

**Primary Dependencies**: Axum 0.8, Tokio 1, serde 1, SQLx 0.8.6 SQLite; tower-sessions 0.14.0 y tower-sessions-sqlx-store 0.15.0 como línea compatible documentada; RustCrypto argon2 0.6 y windows-sys 0.61.2. Frontend Vue 3/TypeScript/Vite, comprobación vue-tsc y pruebas Vitest. tower-http para servir el bundle. Resolver parches, features y lockfiles al implementar, sin mezclar familias incompatibles. [Investigación](research.md).

**Storage**: SQLite local mediante SQLx, en archivo privado con wiki_id obligatorio y transacciones cortas BEGIN IMMEDIATE sobre una conexión retenida. Sesiones persistentes en SQLite; valores secretos solo en la bóveda Windows, reservas/metadatos aparte. Sin almacenamiento de red o sincronización de secretos.

**Testing**: cargo test para unidad, integración y contrato del backend; SQLite temporal en archivo con conexiones independientes para concurrencia. Vitest para interacción/contrato Vue, vue-tsc para tipos, Vite para build. Bóveda Windows, navegador/API y agentes reales requieren comprobaciones explícitas separadas; mocks no aprueban SC-002.

**Target Platform**: un dispositivo Windows; aplicación local ligada a loopback. Vue compilado y API en el mismo origen. Desarrollo con Vite/proxy autorizado. Cuentas de aplicación distintas no aíslan frente a software con el mismo acceso Windows a la base/bóveda. Solo datos sintéticos mientras no se aprueben políticas reales.

**Project Type**: backend Rust y frontend Vue desacoplados en desarrollo, una aplicación local al distribuir el bundle. No microservicios, SSR, gestor de estado adicional ni proveedor LLM nuevo.

**Performance Goals**: medir búsquedas/persistencia/recuperación en datos de prueba; menos de un minuto sigue propuesto, no un SLO aprobado. No inventar latencia, carga máxima o límites de producción.

**Constraints**: stack de AGENTS.md obligatorio; una wiki por agente; asignación en toda operación; originales inmutables; dos propuestas conservadas y resolución administrativa; secretos sin salida ni fallback; intercambio solo mediado; sin integración real con SIPI Nexus en el piloto anterior; sin restauración general ni borrado autónomo.

**Scale/Scope**: un host, Insight/Estimador, dos programadores y administrador, proyectos Alfa/Beta y cuatro RFDs sintéticos. Son datos de prueba, no límites permanentes. SQLite serializa escritores; reevaluar almacenamiento si la carga real demuestra otra necesidad.

## Constitution Check

*Gate previo a investigación y reevaluado después del diseño. «Conforme en diseño» no acredita funcionamiento, ratificación ni políticas operativas aprobadas.*

| Principio | Antes de Phase 0 | Después de Phase 1 | Evidencia de diseño y límite |
|---|---|---|---|
| 1. Simplicidad y alcance | Conforme | Conforme | Stack Rust/Vue exigido, bibliotecas verificadas, sin funciones ajenas ni implementación en esta fase |
| 2. LLM Wiki | Conforme con obligación de separación | Conforme en diseño | OriginalSource, Revision, referencias, mantenimiento, índice derivado y WikiEvent; originales inmutables |
| 3. Aislamiento e intercambio mediado | Conforme; mediador no disponible por suposición | Conforme en diseño; aceptación externa pendiente | WikiAssignment e identidad verificada; una única cuenta decide desde la interfaz, el mediador verifica el ámbito y solo la conversación de origen recibe datos. Sin vía alternativa; la integración real con SIPI Nexus está pendiente. |
| 4. Trazabilidad | Conforme como requisito | Conforme en diseño | Autoría, origen/proyecto, propuestas, decisión administrativa y ExchangeReceipt sin secretos |
| 5. Contexto, no autoridad | Conforme como requisito | Conforme en diseño | Categoría epistemológica, referencias y revisión humana; texto recuperado no ejecuta reglas ni concede permisos |
| 6. Datos mínimos y secretos | Solo datos ficticios | Conforme para diseñar piloto sintético; no operación real aprobada | Bóveda local explícita, sin valores en wiki/log/sesión; políticas de secretos reales pendientes |
| Protección de datos y gobierno | Aprobaciones no acreditadas | Sin cambio; fuera de habilitación real | No se declara ratificación ni se cambian reglas de conservación/eliminación |
| Verificación | Criterios observables definidos | Piloto local y núcleo sintético US6 verificados (`79/85` tareas en `tasks.md`: 63/67 piloto + 16/18 US6 locales); aceptación externa bloqueada | SC-001, SC-003–SC-007 y núcleo sintético de SC-008–SC-010 verificados con datos ficticios; SC-002 (`T036`–`T038`, `T052`) y SC-008 real con Nexus (`T084`–`T085`) bloqueados externamente |

**Resultado de gates**: sin violaciones de diseño que requieran excepción. Está permitido documentar un piloto sintético que no elude las restricciones. No se habilita información real, secretos reales ni aceptación de intercambio hasta cumplir las dependencias. Si implementación propone eludir mediación, guardar valores en la base o publicar datos reales sin políticas, el gate debe fallar, no registrarse como riesgo aceptado automáticamente.

### Diseño del intercambio con aprobación manual

1. Estimador inicia una solicitud vinculada por el servidor a su identidad verificada y a la conversación que la originó. La interfaz muestra al responsable designado la solicitud pendiente y su ámbito, sin adelantar contenido de Insight.
2. El backend comprueba que la sesión activa pertenece a la única cuenta designada para el piloto antes de aceptar una aprobación o denegación. El rol de administrador no concede ese permiso. Una acción de otra cuenta no cambia el estado ni entrega contenido.
3. El mediador verifica una decisión vinculada a esa solicitud y a su ámbito exacto. Solo después de una aprobación válida se recuperan los RFD autorizados y se entregan a la conversación original sin repetir la solicitud. Si no puede verificarse el destino o la decisión, no se entrega contenido.
4. Se conserva la trazabilidad de la persona que decidió, la decisión del mediador y el resultado de entrega, sin guardar cuerpos ni credenciales en recibos. La aceptación cubre espera, cuenta ajena, denegación, aprobación y aislamiento Alfa/Beta.

Consultar [modelo de datos](data-model.md), [contrato de intercambio](contracts/agent-exchange.md) y [registro de servicios reales](contracts/live-services.md). La vinculación técnica de conversación y la verificación de decisiones requieren confirmación en T036, sin asumir endpoints.

## Project Structure

### Documentation (this feature)

```text
specs/001-sipibrain-collective-memory/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── tasks.md
├── contracts/
│   ├── application.md
│   ├── agent-exchange.md
│   ├── depthwiki.md
│   ├── live-services.md
│   └── nexus-context-exchange.md
└── checklists/requirements.md
```

`tasks.md` registra el estado ejecutable y la evidencia observada del piloto. Las notas históricas del checklist permanecen sin reescribir; sus marcas evalúan la calidad documental y no sustituyen pruebas de aplicación.

### Source Code (repository root)

**Estructura del piloto (extracto):**

```text
backend/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── migrations/              # 0001_identity.sql .. 0009_agent_attribution.sql (+ 0010..0012 planificadas para US6)
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── config.rs
│   ├── api.rs
│   ├── auth.rs
│   ├── access.rs
│   ├── models.rs
│   ├── db.rs
│   ├── pilot.rs
│   ├── services.rs
│   ├── integrations.rs
│   └── windows_vault.rs
└── tests/
    ├── common/              # mod.rs, exchange.rs, vault.rs
    ├── agent_identity.rs
    ├── authorization_regressions.rs
    ├── conflicts.rs
    ├── continuity.rs
    ├── dto.rs
    ├── exchange_boundaries.rs
    ├── exchange_contract.rs
    ├── exchange_storage.rs
    ├── persistence.rs
    ├── project_scope.rs
    ├── rfd_retrieval.rs
    ├── search.rs
    ├── secrets_contract.rs
    ├── secrets_state.rs
    ├── security.rs
    ├── seed_authorization_regressions.rs
    ├── seed_pilot.rs
    ├── server_startup.rs
    ├── wiki_contract.rs
    ├── windows_vault.rs
    ├── live_agents.rs       # Pendiente de contratos y autorización real; no implementado
    ├── company_compartments.rs  # Planificado US6 (FR-014)
    ├── nexus_exchange.rs        # Planificado US6 (FR-015 / SC-008 sintético)
    ├── private_depthwiki.rs     # Planificado US6 (FR-016 / SC-009)
    ├── global_depthwiki.rs      # Planificado US6 (FR-017 / SC-010)
    └── live_nexus.rs            # Bloqueo externo US6 (T084–T085 / SC-008 real)
frontend/
├── package.json
├── package-lock.json
├── tsconfig.json
├── vite.config.ts
└── src/
    ├── main.ts
    ├── App.vue
    ├── api.ts
    ├── types.ts
    ├── views/               # Login, Wiki, Search, Record, Conflicts, KnowledgeReview, Assignments, SecretCreate (+ GlobalPatternsView.vue planificada US6)
    ├── components/          # RecordEditor.vue
    └── tests/               # setup.ts, setup.spec.ts, auth.spec.ts, wiki.spec.ts, search.spec.ts, secrets.spec.ts (+ global_patterns.spec.ts planificada US6)
```

**Structure Decision**: los servicios Rust centralizan autorización, escritura, referencias y resolución; ni Vue ni los adaptadores de agentes reimplementan las reglas. SQLx gestiona persistencia/migraciones; la API utiliza DTO serde y el cliente DTO TypeScript. La frontera windows_vault encapsula el pequeño bloque unsafe de la API Windows para probarlo y revisarlo por separado, sin criptografía casera. Vue usa estado local/composición suficiente para las vistas, sin biblioteca global no justificada. El backend sirve únicamente el bundle compilado, sin convertir errores `/api` en fallback HTML.

## Phase 0 — Research

Actualizada mediante investigación delegada de solo lectura y comprobación puntual de fuentes oficiales, dentro del stack obligatorio del AGENTS.md actual. [research.md](research.md) registra decisión, motivo, alternativas y evidencia para plataforma, acceso, almacenamiento de wikis, concurrencia, bóveda e intercambio. Durante la fase de investigación inicial no se instalaron paquetes ni se contactaron agentes; las versiones y lockfiles del piloto ya están fijados y verificados en `backend/Cargo.lock` y `frontend/package-lock.json` (véase Technical Context y [quickstart.md](quickstart.md)).

## Phase 1 — Design & Contracts

- [data-model.md](data-model.md): entidades implementadas del piloto (migraciones 0001–0009), validaciones, pertenencia a wiki, fuentes/revisiones, conflicto, transiciones de bóveda y modelo lógico detallado de ámbitos empresariales y capas DepthWiki (migraciones planificadas 0010–0012).
- [contracts/application.md](contracts/application.md): interfaz local HTTP/JSON, sesiones, asignaciones, guardado, consulta, revisión/mantenimiento, resolución y creación de secretos; no endpoints supuestos de otros agentes.
- [contracts/agent-exchange.md](contracts/agent-exchange.md): adaptadores internos del piloto, conexión/autorización/recuperación diferenciadas y fallos cerrados.
- [contracts/depthwiki.md](contracts/depthwiki.md): contrato interno y rutas locales para compartimentos empresariales, `DepthWiki privado` y `DepthWiki global` con publicación aprobada (FR-014–FR-017; pendiente de implementación).
- [contracts/live-services.md](contracts/live-services.md): registro de contratos y autorizaciones pendientes para T036–T038 y T052 (SC-002).
- [contracts/nexus-context-exchange.md](contracts/nexus-context-exchange.md): contrato lógico de integración con SIPI Nexus, proyección empresarial y recibo verificable de Estimador (FR-014–FR-017, SC-008–SC-010; pendiente de acuerdo e implementación).
- [quickstart.md](quickstart.md): ejecución local con Cargo/npm, pruebas Rust/Vue, prueba opt-in de la bóveda, escenarios de validación US6 y condiciones de aceptación real.

### Cobertura verificable

| Requisito | Diseño principal | Verificación prevista |
|---|---|---|
| FR-001 | WikiAssignment, rol administrativo, acceso centralizado | SC-006; negar wiki ajena y autoasignación |
| FR-002 | Record, fuentes, revisiones y procedencia | Aportaciones de dos programadores conservadas |
| FR-003 | SQLite local y datos inmutables | SC-001; reinicio sin cambio de contenido |
| FR-004 | Wiki/Project/Client y filtros de ámbito | Separación por agente y clientes homónimos |
| FR-005 | Tipo rfd, proyecto obligatorio, cliente cuando corresponde | Cuatro RFDs individuales, sin formato documental supuesto |
| FR-006 | Aprobación manual por cuenta designada, mediación, entrega vinculada a conversación y recibos | SC-002 real; sin contenido en espera, cuenta no designada, denegación o fallo de mediación |
| FR-007 | Búsqueda autorizada por texto, agente y cliente | SC-003; resultados sin filtración de títulos/conteos ajenos |
| FR-008 | Detalle con origen, proyecto/cliente y referencias | Mismo RFD y procedencia en los tres tipos de búsqueda |
| FR-009 | Recuperación persistente independiente de conversación | SC-002/003; sin restauración de borrados/versiones |
| FR-010 | Bóveda Windows desde Rust con CRED_PERSIST_LOCAL_MACHINE y reservas | Crear ficticio, reiniciar y confirmar sin eco del valor |
| FR-011 | Frontera de secretos sin rutas de revelado | SC-005; inspección de DB/trazas/contexto y fallos del backend |
| FR-012 | Ausencia explícita, sin generación de antecedentes | SC-004 |
| FR-013 | Propuestas, conflictos, generación y resolución administrativa | SC-007; preservar ambas, negar resolución no autorizada/obsoleta |
| FR-014 | Compartimentos empresariales y permisos verificados por ámbito en [data-model.md](data-model.md#modelo-objetivo-ámbitos-empresariales-transferencia-y-capas-depthwiki) y [contracts/depthwiki.md](contracts/depthwiki.md) | SC-008 (`T068`, `T070`–`T071`, `T073`, `T083`); diseñado y desglosado, pendiente de implementación y verificación |
| FR-015 | Proyección empresarial acotada, manifiesto de Brain y recibo verificable de Estimador vía [contracts/nexus-context-exchange.md](contracts/nexus-context-exchange.md) | SC-008 (`T069`–`T070`, `T072`–`T073`, `T083`, `T084`–`T085`); núcleo sintético y acuerdo real pendientes de implementación y verificación |
| FR-016 | `DepthWiki privado` por agente (`PrivateExperience`) respetando propietario y ámbito empresarial en [data-model.md](data-model.md#2-depthwiki-privado-fr-016) y [contracts/depthwiki.md](contracts/depthwiki.md#3-capa-2--depthwiki-privado-por-agente-fr-016--sc-009) | SC-009 (`T074`–`T077`, `T083`); diseñado y desglosado, pendiente de implementación y verificación |
| FR-017 | `DepthWiki global` (`GlobalPatternCandidate` → `GlobalPublicationDecision` → `GlobalPattern`) con publicación aprobada e independencia de origen en [data-model.md](data-model.md#3-depthwiki-global-fr-017) y [contracts/depthwiki.md](contracts/depthwiki.md#4-capa-3--depthwiki-global-con-publicación-aprobada-fr-017--sc-010) | SC-010 (`T078`–`T083`); diseñado y desglosado, pendiente de implementación y verificación |

### Dependencias que impiden afirmar aceptación

1. Contratos, direcciones/puertos y autorización de prueba de Insight y Estimador, canal de identidad y mediador verificable. Sin ellos, implementar núcleo/dobles y fallo cerrado; no programar protocolos ficticios ni aprobar SC-002.
2. Permisos pendientes de uso/revelado/modificación/borrado de secretos, respaldo y prevención de entrada accidental. No se añaden esas operaciones ni se prueba con valores reales.
3. Responsables y reglas de datos reales, conservación/eliminación y ratificación. No se alteran fuentes ni políticas por conveniencia del piloto.
4. Dispositivo y volumen para aprobar objetivo temporal; medir sin prometer un umbral aún no acordado.

Estos límites son explícitos y compatibles con el alcance sintético aprobado. No son declaraciones de disponibilidad ni autorizaciones remotas implícitas.

## Complexity Tracking

No se solicita excepción constitucional ni cambio del stack. La separación backend/frontend viene impuesta por AGENTS.md. Las fronteras adicionales son necesarias para la bóveda del dispositivo y el intercambio mediado; los contratos reales de los agentes siguen pendientes. No se incluyen microservicios, agentes nuevos, colas, embeddings, sincronización de secretos o recuperación general de versiones.
