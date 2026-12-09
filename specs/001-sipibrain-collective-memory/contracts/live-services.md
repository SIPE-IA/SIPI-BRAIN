# Contratos de Servicios Reales — Piloto SIPI-brain (`T036`)

> Este formulario corresponde a las pruebas reales del piloto anterior (SC-002). No define ni excluye la integración objetivo con SIPI Nexus de [la 001](../spec.md#arquitectura-de-memoria), cuyo contrato sigue pendiente.

**Estado**: `PENDIENTE` — borrador para recolección de entradas de responsables.

> Nota de referencia en `main` (2026-11-26): en la rama `main`, `contracts/live-services.md` registró que el creador de SIPI Insight aprobó el diseño v1 de intercambio (con LLMwiki leyendo la wiki de origen) y autorizó el alcance sintético `RFD-001`–`RFD-003` de Alfa hacia Estimador únicamente con permiso válido del mediador, manteniendo pendientes los IDs del entorno de prueba y las confirmaciones de Estimador y del mediador. Esta plantilla conserva los campos `PENDIENTE` mientras no se completen esas entradas, la cuenta designada y el mecanismo de entrega diferida definidos el 2026-12-04.

**Alcance**: Piloto local (`loopback`) con datos ficticios (Proyectos Alfa y Beta).

**Restricciones**:
- Este documento **no** contiene valores secretos, tokens ni credenciales reales.
- No descubre puertos por escaneo ni reutiliza sesiones ambientales.
- **SIPI Nexus** queda fuera de alcance del recorrido `SC-002` del piloto anterior y no actúa como mediador en esta prueba; la frontera objetivo con SIPI Nexus y el acuerdo aprobado `T084` (2026-12-09, responsable designado `KEVIN / AI SIPECOM`, modalidad solo empresarial A2A, firmas Ed25519 de manifiesto y recibo, consulta de recibo sin reenvío de cuerpo y ensayo sintético `SC-008` en loopback) se documentan aparte en [nexus-context-exchange.md](nexus-context-exchange.md#5-acuerdo-interoperable-aprobado-t084--2026-12-09).
- Mientras los apartados obligatorios permanezcan `PENDIENTE`, los adaptadores reales en `backend/src/integrations.rs` siguen deshabilitados y `T036`–`T038`, `T052` y `SC-002` continúan bloqueados.

---

## 1. Registro de servicios autorizados (completar por responsables)

### 1.1 SIPI Insight (origen de RFDs)

| Campo | Valor acordado | Estado |
|---|---|---|
| Responsable | `<nombre / equipo>` | Pendiente |
| Identidad esperada (`peer_id`) | `<id-canonico-insight>` | Pendiente |
| Destino y puerto (`loopback`) | `http://127.0.0.1:<puerto>` | Pendiente |
| Protocolo y TLS | `<HTTP loopback / mTLS / otro>` | Pendiente |
| Canal de autenticación (referencia, sin secreto) | `<mecanismo y referencia de credencial local>` | Pendiente |
| Operación de identidad/salud (`check_connection`) | `<método, ruta y esquema de respuesta autenticada>` | Pendiente |
| Operación de recuperación (`retrieve_authorized`) | `<método, ruta y esquema de RFDs por project_id/client_id>` | Pendiente |
| Límites y semántica de reintento | `connect <= 3s, total <= 10s` (ajustable según servicio) | Pendiente |
| Autorización expresa de prueba | `<sí/no, fecha, alcance Alfa/Beta sintético>` | Pendiente |

### 1.2 SIPI Estimador (solicitante / consumidor en nueva conversación)

| Campo | Valor acordado | Estado |
|---|---|---|
| Responsable | `<nombre / equipo>` | Pendiente |
| Identidad esperada (`peer_id`) | `<id-canonico-estimador>` | Pendiente |
| Destino y puerto (`loopback`) | `http://127.0.0.1:<puerto>` | Pendiente |
| Protocolo y TLS | `<HTTP loopback / mTLS / otro>` | Pendiente |
| Canal de autenticación (referencia, sin secreto) | `<mecanismo y referencia de credencial local>` | Pendiente |
| Operación de identidad/salud (`check_connection`) | `<método, ruta y esquema de respuesta autenticada>` | Pendiente |
| Conversación y entrega diferida (`T052`) | `<cómo iniciar una conversación sin historial, verificar su identidad y entregar el resultado en esa misma conversación sin una nueva petición>` | Pendiente |
| Límites y semántica de reintento | `connect <= 3s, total <= 10s` (ajustable según servicio) | Pendiente |
| Autorización expresa de prueba | `<sí/no, fecha, alcance Alfa/Beta sintético>` | Pendiente |

### 1.3 Mediador de intercambio (SIPECOM — sin SIPI NEXUS)

| Campo | Valor acordado | Estado |
|---|---|---|
| Responsable | `<nombre / equipo SIPECOM>` | Pendiente |
| Identidad esperada (`expected_mediator`) | `<id-canonico-mediador>` | Pendiente |
| Destino y puerto (`loopback`) | `http://127.0.0.1:<puerto>` | Pendiente |
| Protocolo y TLS | `<HTTP loopback / mTLS / otro>` | Pendiente |
| Canal de autenticación (referencia, sin secreto) | `<mecanismo y referencia de credencial local>` | Pendiente |
| Operación de decisión (`authorize_exchange`) | `<método, ruta, entrada y salida>` | Pendiente |
| Mecanismo de verificación de decisión | `<firma Ed25519 / HMAC / verificación directa en servidor>` | Pendiente |
| Vinculación de ámbito y vigencia | `requester`, `origin_wiki`, `destination`, `purpose`, `project_id`, `client_id`, `allowed_references`, `decided_at`, `expires_at` | Pendiente |
| Decisión humana desde SIPI-brain | `<referencia no secreta a la única cuenta designada y cómo el mediador verifica y vincula su decisión con la solicitud y conversación originales>` | Pendiente |
| Caso de denegación comprobable | `<criterio o regla para reproducir rechazo en T038/T052>` | Pendiente |
| Autorización expresa de prueba | `<sí/no, fecha, alcance Alfa/Beta sintético>` | Pendiente |

---

## 2. Propuesta de contrato mínimo de referencia (opcional)

Si alguno de los servicios aún no cuenta con un contrato HTTP/JSON formal para el piloto local, puede aprobar y adoptar este esquema mínimo, alineado directamente con el trait `ExchangeTransport` de `backend/src/integrations.rs`:

### 2.1 Comprobación de identidad (`check_connection`)
- **Solicitud**: `GET /identity` (autenticada por el canal acordado; no anónima).
- **Respuesta `200 OK`**:
```json
{
  "peer_id": "sipi-insight"
}
```
> Un socket abierto o un healthcheck anónimo no acredita identidad ni sustituye la mediación.

### 2.2 Decisión del mediador (`authorize_exchange`)
- **Solicitud**: `POST /decisions`
```json
{
  "requester": "sipi-estimador",
  "origin_wiki": "wiki-insight",
  "destination": "sipi-estimador",
  "purpose": "Preparar estimacion Proyecto Alfa",
  "project_id": "project-alfa",
  "client_id": "client-alfa",
  "references": ["rfd-001", "rfd-002", "rfd-003"]
}
```
- **Respuesta `200 OK`** (firmada o verificable contra el mediador):
```json
{
  "mediator": "sipecom-mediator",
  "decision_ref": "dec-2026-0001",
  "allowed": true,
  "allowed_references": ["rfd-001", "rfd-002", "rfd-003"],
  "decided_at": 1796160000,
  "expires_at": 1796160060,
  "signature": "<firma-verificable-sin-secretos-en-repo>"
}
```

### 2.3 Recuperación autorizada (`retrieve_authorized`)
- **Solicitud**: `POST /rfds/retrieve` enviando el ámbito solicitado y la decisión verificable del mediador.
- **Respuesta `200 OK`**: lista de `RetrievedRfd` limitada estrictamente al `project_id` y a `allowed_references` (sin incluir RFD-004 de Beta ni sintetizar contenido ausente):
```json
{
  "items": [
    {
      "reference": "rfd-001",
      "origin_wiki": "wiki-insight",
      "project_id": "project-alfa",
      "client_id": "client-alfa",
      "revision_id": "rev-001",
      "source_id": "src-001",
      "body": "<contenido-del-rfd>",
      "epistemic_kind": "verified_fact",
      "state": "active",
      "review": null
    }
  ]
}
```

---

## 3. Criterios para cerrar `T036` y habilitar `T037`

`T036` solo se marca completada cuando:
1. Las tres tablas de la sección 1 tienen responsable, contrato real, destino `loopback` y autorización expresa (sin ningún valor secreto escrito en este archivo).
2. Se confirma que el mediador no depende de SIPI NEXUS, cómo verifica la decisión de la única cuenta designada y cómo probar aprobación, denegación y rechazo de otra cuenta. Se confirma el mecanismo de entrega en la conversación original de Estimador sin repetir la consulta.
3. Los responsables aprueban ejecutar la prueba real `SC-002` con el conjunto sintético Alfa/Beta (`RFD-001`, `RFD-002`, `RFD-003` de Alfa + nota propia de Estimador, excluyendo `RFD-004` de Beta).

Una vez cerrado `T036`:
- **`T037`**: implementar los adaptadores concretos de `ExchangeTransport` en `backend/src/integrations.rs`.
- **`T038`**: implementar y ejecutar `backend/tests/live_agents.rs` (puertos + intercambio permitido/denegado).
- **`T052`**: completar `SC-002` con nueva conversación de Estimador en `backend/tests/live_agents.rs`.
