# Research: Brain bloqueado hasta conectar Nexus

## R1 — Dónde aplicar el bloqueo
- **Decision**: un middleware en `api.rs`, junto a `protect`, con una lista corta de rutas siempre abiertas (`/session`, `/login`, `/logout`, `/nexus-connection*`, `/admin/nexus-detection*`). Todo lo demás, incluidos `/agent-memory/v1` y `/nexus-exchange/v1`, responde `503 nexus_required`.
- **Rationale**: un solo punto cubre pantalla, llamadas directas y agentes (FR-004, FR-006). La lista de excepciones es explícita y pequeña; una ruta nueva queda bloqueada por defecto.
- **Alternatives**: comprobar en cada handler (fácil de olvidar); bloquear solo en el frontend (incumple FR-006).
- **Pendiente**: el canal privado `mTLS → stdio` (`local_memory_stdio.rs`) no pasa por axum; debe consultar el mismo estado (tarea propia).

## R2 — Cliente de salud
- **Decision**: añadir `reqwest` (sin características por defecto, `rustls-tls`, timeout 3 s) para `GET <url>/health/ready`. Nexus ya expone `/health/ready` (visto en `backend/tests/live_nexus.rs:504`).
- **Rationale**: una URL `https` exige TLS; implementarlo a mano es mayor riesgo que una dependencia estándar. Un certificado no confiable se muestra como «No alcanzable» con motivo (edge case de la spec).
- **Alternatives**: sockets tokio a mano (solo vale para `http` loopback); `ureq` (bloqueante).
- **Riesgo**: dependencia nueva en el árbol de compilación; confirmar con el responsable.

## R3 — Estado y tolerancia de 10 s
- **Decision**: un bucle en segundo plano comprueba cada 5 s; el estado vive en memoria compartida (`Arc`) y se persiste en la fila de la tabla. `connected` pasa a `unreachable` tras 10 s continuos sin respuesta correcta (dos fallos seguidos); vuelve a `connected` con la primera respuesta correcta.
- **Rationale**: cumple FR-008/FR-013 y SC-003 (< 1 min) sin consultar a Nexus por petición.
- **Alternatives**: comprobar por petición (latencia y carga); push de Nexus (requiere cambios en Nexus).

## R4 — Validación de URL
- **Decision**: `https://` en cualquier host; `http://` solo si el host es loopback; sin usuario/contraseña, sin fragmento; rechazar la propia URL de Brain (`SIPIBRAIN_ORIGIN`).
- **Rationale**: FR-002 y edge cases; evita enviar tráfico sin cifrar fuera del equipo.

## R5 — Relación con la detección por carpeta (spec 008)
- **Decision**: independiente. `nexus_detection_config` no se toca; no desbloquea Brain (spec, edge case).

## R6 — Pruebas y Docker
- **Decision**: las pruebas levantan un servidor de salud local en loopback y fijan su URL; la instalación Docker no precarga URL (FR-010). Las pruebas existentes que usan rutas bloqueables deben conectar el Nexus de prueba antes (impacto en `backend/tests/common`).
- **Pendiente**: contar cuántas pruebas dependen de arrancar sin Nexus; puede requerir un ayudante común.
