# Guía rápida de validación (Fase 1): Mapa visual por cuadros de capas de memoria

**Feature**: `specs/002-layered-memory-ui/spec.md`  
**Contratos**: `specs/002-layered-memory-ui/contracts/layered-memory-ui.md`  
**Modelo de datos**: `specs/002-layered-memory-ui/data-model.md`

> **Advertencia de datos**: Todas las pruebas locales deben utilizar exclusivamente usuarios, agentes, empresas, registros y secretos ficticios hasta aprobación formal de SIPECOM.

---

## 1. Prerrequisitos y comandos de verificación

Desde la raíz del repositorio:

1. **Pruebas y compilación del backend Rust**:
   - `cargo test --manifest-path backend/Cargo.toml`
   - `cargo test --manifest-path backend/Cargo.toml --features spec001-exchange-contract` (regresión de contratos de `001`)
2. **Comprobación de tipos, pruebas unitarias y build del frontend Vue 3**:
   - `npm --prefix frontend run typecheck`
   - `npm --prefix frontend test -- --run`
   - `npm --prefix frontend run build`
3. **Ejecución local en desarrollo (cuando se verifique manualmente en navegador)**:
   - Construir `frontend/dist` y levantar el servidor local de `backend/` en loopback (`127.0.0.1`), o usar el `Makefile` del repositorio si aplica.

---

## 2. Escenarios de validación extremo a extremo

### Escenario 1 — Mapa visual por cuadros y escalabilidad a N agentes (`US1`, `SC-001`)
1. Preparar en SQLite local al menos cuatro agentes ficticios (`Agente A`, `Agente B`, `Agente C`, `Agente D`), con puertos configurados en algunos y sin puerto en otro, asignando tres al programador de prueba y dejando uno sin asignar.
2. Iniciar sesión con ese programador en la interfaz.
3. **Resultado esperado**:
   - Se visualizan únicamente las 3 columnas de agentes asignados (identidad + puerto o `Sin puerto configurado`, cuadro `LLMWiki`, cuadro `DepthWiki privado`) y el cuadro transversal `DepthWiki global` con la nota de frontera SIPI Nexus.
   - El agente no asignado no aparece en el mapa ni en la respuesta de `GET /api/memory-map`.
   - Toda la interfaz del mapa presenta etiquetas en español profesional y estética limpia basada solo en cuadros.

### Escenario 2 — Despliegue de empresas en `LLMWiki` y aislamiento (`US2`, `SC-002`, `SC-004`)
1. Configurar compartimentos `Empresa A` y `Empresa B` en la `LLMWiki` de `Agente A`, otorgando al programador permiso de lectura/escritura solo en `Empresa A` y cargando un registro en conflicto pendiente dentro de `Empresa A`.
2. Tocar el cuadro `LLMWiki` de `Agente A`.
3. **Resultado esperado**:
   - El mapa superior permanece visible y el cuadro `LLMWiki` queda marcado como activo.
   - El cuadro de inspección inferior despliega únicamente el cuadro de `Empresa A` (cero rastros de `Empresa B`).
   - Al tocar `Empresa A`, aparecen sus registros con autoría, proyecto y marca visible de conflicto pendiente; al desplegar una empresa sin registros se muestra un estado vacío explícito.
   - Un intento directo a `GET /api/wikis/{wiki_id}/companies/empresa-b/records` responde `403 forbidden` sin revelar metadatos.

### Escenario 3 — Despliegue de `DepthWiki privado` y `DepthWiki global` (`US3`, `SC-003`)
1. Con la sesión del programador (no aprobador global), tocar `DepthWiki privado` de `Agente A`.
2. Registrar una entrada de lógica operativa del agente (sin especificar empresa) y verificar que aparece al desplegar `DepthWiki privado` tras recargar, pero nunca aparece bajo `Agente B`.
3. Tocar el cuadro `DepthWiki global`.
4. **Resultado esperado**:
   - El cuadro inferior reemplaza completamente el contexto de `DepthWiki privado` por `DepthWiki global`.
   - Se muestran únicamente patrones aprobados (cero candidatos pendientes, cero entradas privadas y cero referencias de empresa).
   - Iniciar sesión con una cuenta designada en `global_publication_approvers`, desplegar `DepthWiki global`, verificar visibilidad de la cola pendiente y aprobar un candidato confirmando ausencia de datos privados; verificar que una cuenta `admin` sin designación global recibe `403 forbidden` al intentar acceder a la cola.

### Escenario 4 — Gobierno de reglas por capa y selector de destino (`US4`, `SC-005`)
1. Iniciar sesión como `admin`, abrir la opción de reglas por capa y actualizar los criterios de `LLMWiki por empresa` y `DepthWiki privado`.
2. Verificar que los nuevos criterios persisten tras recargar y se muestran tanto en los cuadros como junto al selector de destino al aportar conocimiento.
3. Intentar modificar reglas con sesión de `programmer` y comprobar rechazo `403 forbidden` sin cambios.
4. Usar el selector de destino para crear:
   - Un registro en `LLMWiki` verificando que exige empresa autorizada.
   - Una entrada en `DepthWiki privado` verificando que no exige empresa.
   - Una propuesta para `DepthWiki global` verificando que queda pendiente de aprobación y no aparece publicada automáticamente.

### Escenario 5 — Exclusión de secretos y cero regresiones del piloto (`FR-008`, `FR-009`, `SC-003`, `SC-006`)
1. Crear un secreto ficticio único (`BETA_DEMO_KEY`) desde la sección independiente de secretos locales.
2. Inspeccionar la respuesta de `GET /api/memory-map` y desplegar `LLMWiki`, `DepthWiki privado` y `DepthWiki global`.
3. **Resultado esperado**:
   - Cero apariciones del valor secreto en cualquier respuesta o cuadro del mapa.
   - Siguen accesibles y funcionales: búsqueda manual, aportación colaborativa, resolución manual de conflictos, gestión de asignaciones por el administrador y creación de secretos locales.

---

## 3. Evidencia de verificación registrada (2026-12-08)

### Comprobaciones automatizadas ejecutadas y aprobadas
- `cargo test --manifest-path backend/Cargo.toml`: **PASS** (0 fallos; incluye las 4 suites nuevas `memory_map.rs`, `company_records_ui.rs`, `private_depthwiki_ui.rs` y `layer_rules.rs` más toda la regresión de `001`; 1 prueba opt-in de Windows Credential Manager ignorada por diseño).
- `cargo test --manifest-path backend/Cargo.toml --features spec001-exchange-contract`: **PASS** (0 fallos; regresión completa de contratos de intercambio, `private_depthwiki` y `nexus_exchange`).
- `vue-tsc -p frontend/tsconfig.json --noEmit`: **PASS** (0 errores de tipos).
- `vitest run --root frontend`: **PASS** (`9/9` archivos, `23/23` pruebas: 6 suites de regresión `001` + `memory_map.spec.ts`, `layer_inspector.spec.ts` y `layer_governance.spec.ts`).
- `vite build frontend`: **PASS** (bundle generado en `frontend/dist/`).
- Auditoría de renderizado seguro: cero usos de `v-html` en `frontend/src/**/*.vue`.

### Comprobaciones pendientes declaradas
- Pruebas presenciales de usabilidad con usuarios para medir los umbrales humanos de `SC-001` (`< 15 s`) y `SC-005` (`>= 90 %` en primer intento) en navegador real.
- Prueba manual opt-in del adaptador de Windows Credential Manager (`tests/windows_vault.rs`) e integración en vivo con SIPI Nexus (fuera de alcance hasta definición formal de contratos y aprobación de SIPECOM).

