# Guía rápida de validación (Fase 1): Detección de agentes desde SIPI Nexus

**Feature**: `specs/003-nexus-agent-detection/spec.md`  
**Contratos**: `specs/003-nexus-agent-detection/contracts/nexus-agent-detection.md`  
**Modelo de datos**: `specs/003-nexus-agent-detection/data-model.md`

> **Advertencia de datos**: Todas las pruebas utilizan instancias, agentes (`a2a`, `cli`, `foundry`), empresas, registros y secretos exclusivamente ficticios. SIPI-brain accede a `registry.db` de SIPI Nexus únicamente en modo solo lectura y nunca lee `.env` ni `secret_sha256`.

---

## 1. Prerrequisitos y comandos de verificación

1. **Pruebas del backend Rust**:
   - `cargo test --manifest-path backend/Cargo.toml`
   - `cargo test --manifest-path backend/Cargo.toml --features spec001-exchange-contract`
2. **Comprobación de tipos, pruebas unitarias y build del frontend Vue 3**:
   - `.\frontend\node_modules\.bin\vue-tsc.cmd -p frontend/tsconfig.json --noEmit`
   - `.\frontend\node_modules\.bin\vitest.cmd run --root frontend`
   - `.\frontend\node_modules\.bin\vite.cmd build frontend`

---

## 2. Escenarios de validación extremo a extremo

### Escenario 1 — Reemplazo de «Manage assignments» y detección inicial de los 3 tipos (`US1`, `SC-001`, `SC-002`, `SC-004`)
1. Preparar una carpeta temporal con estructura válida de SIPI Nexus y un archivo `registry.db` con 3 agentes ficticios (`a2a` con `ready_url = http://127.0.0.1:8101/ready`, `cli` sin `ready_url`, y `foundry` sin `ready_url`), cada uno con su `secret_sha256` ficticio.
2. Iniciar sesión como `admin` en SIPI-brain.
3. **Resultado esperado**:
   - «Manage assignments» no aparece en la navegación; en su lugar aparece `Detectar en SIPI Nexus`.
   - Configurar la ruta de la carpeta de SIPI Nexus y ejecutar `Guardar y detectar en SIPI Nexus` descubre los 3 agentes con sus tipos y puertos (`8101` en `a2a`, `Sin puerto configurado` en `cli` y `foundry`), con **0** apariciones de `secret_sha256` o credenciales en la respuesta HTTP y en la UI.
   - Ejecutar `Detectar ahora` una segunda vez devuelve `added = 0` y cero agentes duplicados (`SC-003`).

### Escenario 2 — Visibilidad automática en el mapa y protección empresarial (`US2`, `SC-005`)
1. Iniciar sesión como `programmer` (sin asignaciones manuales previas).
2. Abrir el mapa de capas de memoria (`GET /api/memory-map`).
3. **Resultado esperado**:
   - El programador ve automáticamente las 3 columnas detectadas (`a2a` activo, `cli` activo, `foundry` con indicador `Conexión no disponible`) y puede consultar/registrar lógica operativa en `DepthWiki privado` y ver `DepthWiki global`.
   - Al desplegar `LLMWiki`, solo ve empresas con permiso empresarial explícito (`0` permisos empresariales creados por la detección).
   - Un intento del programador de modificar la ruta de SIPI Nexus (`POST /api/admin/nexus-detection/config`) devuelve `403 forbidden`.

### Escenario 3 — Revocación / desaparición en Nexus con preservación histórica en solo lectura (`US3`, `FR-006`)
1. Guardar una entrada ficticia en `DepthWiki privado` del agente `cli` detectado.
2. Marcar `revoked = 1` en `registry.db` de SIPI Nexus para ese agente `cli` y refrescar el mapa.
3. **Resultado esperado**:
   - El refresco automático sincroniza la revocación sin intervención manual.
   - En la vista activa por defecto, el agente revocado queda oculto.
   - Al activar `Mostrar revocados/inactivos`, el agente reaparece marcado como `Revocado — solo lectura`, conserva intacta la entrada previamente guardada y rechaza con `403 forbidden` cualquier intento de crear nuevas entradas.

### Escenario 4 — Configuración inválida o registro inaccesible (`FR-009`, `SC-006`)
1. Intentar guardar una ruta inexistente, una ruta UNC `\\servidor\recurso` o una carpeta sin `registry.db` válido.
2. **Resultado esperado**:
   - Devuelve `400 invalid_input` con mensaje claro en español profesional.
   - Conserva intacta la configuración válida anterior y el 100 % de los agentes y registros previos sin inventar agentes.

---

## 3. Evidencia de verificación y comprobaciones pendientes

### Comprobaciones automatizadas verificadas (2026-12-08)
- `cargo test --manifest-path backend/Cargo.toml`: **PASS** (`48 passed, 0 failed, 1 ignored` prueba opt-in de bóveda Windows; incluye las 3 pruebas de integración de `backend/tests/nexus_agent_detection.rs` cubriendo `US1`, `US2` y `US3`).
- `cargo test --manifest-path backend/Cargo.toml --features spec001-exchange-contract`: **PASS** (exit `0`, todas las suites de contrato de intercambio, identidad de agente, continuidad, RFD, compartimentos de empresa, DepthWiki privado/global, mapa de memoria y detección de SIPI Nexus en verde; `1 ignored` opt-in de bóveda Windows).
- `.\frontend\node_modules\.bin\vue-tsc.cmd -p frontend/tsconfig.json --noEmit`: **PASS** (`0` errores de tipos).
- `.\frontend\node_modules\.bin\vitest.cmd run --root frontend`: **PASS** (`10` archivos de prueba, `28` pruebas aprobadas, `0` fallos; incluye `nexus_detection.spec.ts`, ampliaciones en `memory_map.spec.ts`, `layer_inspector.spec.ts` y regresión en `auth.spec.ts`).
- `.\frontend\node_modules\.bin\vite.cmd build frontend`: **PASS** (`48 modules transformed`, salida `frontend/dist/`).
- Auditoría estática (`T021`): **0** usos de `v-html` en `frontend/src/**/*.vue`, **0** apariciones de `Manage assignments` en vistas activas, y **0** lecturas de `.env` o `secret_sha256` en `backend/src/nexus_registry.rs`.

### Comprobaciones manuales pendientes
- Prueba manual en navegador local (`http://127.0.0.1:8080`) apuntando la vista `Detectar en SIPI Nexus` a una instalación local real de `sipe-sipi-nexus` tras recompilar y reiniciar el servidor local `sipibrain.exe serve` (no ejecutada automáticamente en esta corrida para no acoplar pruebas automatizadas a datos locales del usuario).
