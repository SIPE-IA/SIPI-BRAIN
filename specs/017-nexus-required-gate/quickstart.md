# Quickstart: validar el bloqueo de Brain

Prerrequisitos: instalación nueva (spec 015/016) y un administrador creado.

1. **Bloqueo inicial (US1)**: abrir `https://localhost:8443/`, iniciar sesión. Esperado: aviso «Se requiere conectar Nexus»; `GET /api/wikis` responde `503 nexus_required`.
2. **URL inválida (US2.2)**: en la pestaña de Nexus guardar `ftp://x`. Esperado: rechazo con explicación del formato.
3. **URL sin Nexus (US2.3)**: guardar `https://localhost:9` . Esperado: «No alcanzable», Brain sigue bloqueado.
4. **Conectar (US2.1)**: guardar la URL del Nexus activo. Esperado: «Conectado» y Brain se desbloquea sin reiniciar.
5. **No administrador (US2.4)**: `PUT /api/admin/nexus-connection` con una sesión normal → `403`.
6. **Caída (US3)**: detener Nexus; en < 1 min Brain se bloquea. Reiniciarlo; en < 1 min se desbloquea. Una pausa < 10 s no bloquea.
7. **Agentes (US1.4)**: con Brain bloqueado, un agente en `/agent-memory/v1` recibe rechazo sin contenido.

Automatizado: `cargo test --test nexus_required_gate` (Nexus de prueba en loopback). Comprobaciones pendientes: canal `mTLS → stdio` y pruebas existentes que asumen arrancar sin Nexus.
