# Research: SIPI en Docker

Rutas de Brain relativas a este repositorio; las de Nexus, a `sipe-sipi-nexus`.

## R1. Brain solo escucha en loopback

- **Hallazgo**: `backend/src/config.rs` (`validate_bind`) rechaza cualquier dirección que no sea loopback, y `main.rs` exige `127.0.0.1` para el intercambio con Nexus.
- **Decision**: el proxy es dueño de la red y Brain y Nexus la comparten (`network_mode: service:proxy`). Para ellos todo sigue siendo `127.0.0.1`. PostgreSQL queda en la red interna sin puertos publicados.
- **Rationale**: cumple FR-006 sin tocar las protecciones de Brain. El dueño de la red es el proxy porque casi nunca se reinicia; si fuera Brain, su reinicio dejaría sin red a los demás.
- **Alternatives**: permitir en Brain un bind no loopback por variable (cambia y debilita tres comprobaciones); `socat` dentro del contenedor (una pieza más).
- **FR-005**: Nexus tiene `127.0.0.1` fijo (`infrastructure/server.py:main`). Se agrega `NEXUS_HOST` (por defecto `127.0.0.1`). Con este diseño el compose no necesita cambiarlo.

## R2. Nexus no pide el contexto a Brain desde un CLI

- **Hallazgo**: `BrainVaultSource` solo consulta Brain si el pedido trae `enterprise_only`; la herramienta MCP no lo envía, y `fragments()` cae en un archivo JSON. Con Codex, el contexto saldría del archivo.
- **Decision**: si no hay archivo de respaldo (`NEXUS_VAULT_FILE` sin definir), `BrainVaultSource` usa siempre la proyección de Brain, en `request_context` y en `collect_context`.
- **Rationale**: es lo aclarado (el contexto sale de Brain); con archivo definido, nada cambia.
- **Alternatives**: agregar `enterprise_only` a la herramienta MCP (dependería de que el modelo lo envíe).

## R3. Brain no tiene pantalla ni comando para dar permisos de empresa

- **Hallazgo**: `grant_company_permission` y `create_company_compartment` (`services.rs`) no tienen ruta HTTP ni subcomando. La proyección exige permiso `export` del agente de la wiki origen y `receive` del agente CLI, con el mismo propósito. El aporte exige correo asociado a un usuario con `write`, una wiki receptora y que el proyecto sea del cliente.
- **Decision**: `seed-pilot` (ya crea wikis, clientes y proyectos ficticios) más un SQL sintético con identificadores fijos para agentes CLI, permisos y fragmentos. Usuarios con `bootstrap-admin` y `create-user`.
- **Rationale**: solo sirve para la prueba y no agrega superficie al producto.
- **Alternatives**: subcomandos o pantalla de permisos (otra feature).

## R4. HTTPS

- **Decision**: Caddy con `tls internal`; su certificado raíz es el `sipi-ca.crt` que se entrega a Vanessa. Se conserva en un volumen.
- **Alternatives**: certificado generado a mano (más pasos); certificado de la empresa (no disponible).

## R5. Qué se publica

- **Decision**: `9443` en todas las interfaces, solo `/mcp`; `8443` publicado en `127.0.0.1`, pantalla de Brain. Nada más.
- **Rationale**: FR-003 y la aclaración sobre la pantalla.

## R6. Imágenes y datos

- **Decision**: PostgreSQL con la imagen fijada de `scripts/postgres-test.compose.yml` y los roles de `deploy/install.ps1`. Brain se compila en una imagen multietapa (Rust 1.98 + Vue) con Python para la búsqueda por significado; el modelo se descarga y verifica al construir. Volúmenes para PostgreSQL, datos de Nexus y Caddy.
- **Anthropic**: `SIPIBRAIN_SECTOR_MODEL` y `SIPIBRAIN_RELATION_MODEL` sin definir y la imagen sin el binario `claude`. `NEXUS_MAIL_ENABLED=0`.

## Sin comprobar (se verifican primero al implementar)

1. Brain compila y arranca en Linux (hasta ahora se usa en Windows).
2. `scripts/semantic-inference/server.py` se verifica por huella: un cambio de fin de línea en Windows la rompería.
3. Codex acepta el certificado propio en la conexión MCP (`CODEX_CA_CERTIFICATE` y almacén de Windows).
4. La red o VPN deja llegar al equipo de Vanessa.
5. `memory_rules` informa `requires_rfd: true`: Codex podría negarse a guardar la nota de prueba sin un RFD.

## R7. Un aporte nuevo no llega al contexto de nadie

- **Hallazgo**: `save_contribution` (`services.rs`) ya crea un `company_fragments` por aporte, con identificador nuevo. Pero la proyección (`integrations.rs`) entrega solo los `allowed_fragment_ids`, y Nexus los toma uno por uno de la lista blanca (`application/context.py`) y vuelve a filtrar (`infrastructure/sources.py`).
- **Decision**: `fragment_ids: ["*"]` en la lista blanca significa todos los fragmentos del proyecto. Brain lo expande, solo si es el único valor y hay proyecto, a los fragmentos vigentes (`enterprise_llmwiki`, revisión actual, registro activo) de esa wiki, empresa y proyecto, los 100 más recientes, y guarda la lista expandida en la entrega. Nexus acepta lo que Brain devuelva cuando envió `"*"`. Una lista explícita funciona como antes.
- **Rationale**: cumple FR-010 y SC-008 sin aprobación por aporte, como se aclaró; los permisos `export` y `receive` de Brain se siguen exigiendo.
- **Alternatives**: agregar cada aporte a la lista blanca (es la aprobación que se descartó); que Nexus pida primero la lista de identificadores a Brain (otra ruta para lo mismo).
- **Wiki de origen**: Nexus usa `insight` por defecto (`NEXUS_ORIGIN_WIKI_ID`); la prueba debe definirlo como la wiki que recibe los aportes (`pilot-insight`).
