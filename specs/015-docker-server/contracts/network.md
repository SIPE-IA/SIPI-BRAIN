# Contrato de red y configuración

## Puertos publicados

| Puerto | Escucha en | Sirve | Quién |
|---|---|---|---|
| 9443 (HTTPS) | todas las interfaces | solo `/mcp`; cualquier otra ruta, 404 | Codex de Kevin y Vanessa |
| 8443 (HTTPS) | `127.0.0.1` | pantalla de Brain, sin `/api/nexus-exchange` ni `/api/agent-memory` | Kevin |

PostgreSQL (5432), Brain (8080) y Nexus (41242) no se publican.

## Respuestas de la entrada 9443

| Caso | Resultado |
|---|---|
| Sin credencial, errónea o revocada | 401 |
| HTTP sin cifrar | la conexión falla |
| Certificado no instalado | el cliente corta la conexión |

## Variables

| Servicio | Variables |
|---|---|
| proxy | `SIPI_LAN_IP` |
| brain | `SIPIBRAIN_DATABASE_URL`, `SIPIBRAIN_ORIGIN=https://localhost:8443`, `SIPIBRAIN_NEXUS_EXCHANGE_CONFIG`, `SIPIBRAIN_SEMANTIC_MODEL_DIR` |
| nexus | `DATA_DIR=/data` (el volumen), `NEXUS_PUBLIC_URL`, `NEXUS_TLS_PROXY=1`, `NEXUS_TRUSTED_PROXIES=127.0.0.1`, `NEXUS_AUTHORITY_FILE`, `NEXUS_WHITELIST_FILE`, `NEXUS_ALLOWED_EMAIL_DOMAINS`, `BRAIN_BASE_URL` y `NEXUS_BRAIN_VAULT_URL` (`http://127.0.0.1:8080`), `NEXUS_BRAIN_CONNECTOR_TOKEN`, `NEXUS_ORIGIN_WIKI_ID`, `NEXUS_MAIL_ENABLED=0` |

El API de proyección y aportes entre Nexus y Brain no cambia.

## Lectura de todo un proyecto

Entrada de la lista blanca con `"access": "read"` y `"fragment_ids": ["*"]`: Nexus envía `allowed_fragment_ids: ["*"]` a `POST /api/nexus-exchange/v1/projections` y Brain responde con los fragmentos vigentes del proyecto, cada uno con su identificador real. `"*"` junto a otros valores, o sin proyecto, se rechaza.

Nexus necesita además `NEXUS_ORIGIN_WIKI_ID=pilot-insight`.
