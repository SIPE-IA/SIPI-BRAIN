# T036 — Contratos y autorizaciones para el intercambio real

**Estado al 2026-11-26: T036 abierta.** El creador de SIPI Insight confirmó el diseño v1 y autorizó, por el lado de Insight, que LLMwiki entregue **solo RFD-001, RFD-002 y RFD-003 sintéticos de Alfa a SIPI Estimador**, para preparar una estimación y únicamente con permiso válido del mediador. Esta autorización no incluye Beta, datos reales, otros destinatarios ni la reutilización de las credenciales del piloto anterior. No autoriza por sí sola a conectar servicios ni a ejecutar SC-002.

## Contrato de intercambio v1

**Insight es el origen, el mediador decide y LLMwiki entrega.** LLMwiki lee de la wiki de origen; no se añade una API de exportación en Insight ni se reutiliza su API de memoria propia como vía de intercambio. La ruta a continuación es parte del diseño aprobado, no un servicio desplegado. El [contrato interno de intercambio](agent-exchange.md) describe las fronteras de implementación.

```mermaid
sequenceDiagram
    participant E as SIPI Estimador
    participant L as LLMwiki
    participant M as Mediador
    participant I as Wiki de SIPI Insight

    E->>L: Solicita RFD-001, 002 y 003 de Alfa
    L->>L: Verifica identidad, propósito y ámbito
    L->>M: Solicita una decisión para el ámbito exacto
    M-->>L: Permite con vencimiento o deniega

    alt Permiso válido y vigente
        L->>I: Lee solo los RFD autorizados de Alfa
        I-->>L: RFD con fuente y revisión
        Note over L,I: RFD-004 de Beta queda fuera
        L->>L: Guarda el recibo sin copiar el contenido
        alt Recibo guardado
            L-->>E: Devuelve los RFD autorizados
        else Falla el guardado
            L-->>E: Error, sin entregar RFD
        end
    else Permiso denegado, vencido, revocado o ausente
        L-->>E: No entrega contenido
    end
```

1. **Solicitud.** Estimador envía `POST /api/exchange/v1/requests` con `request_id`, `origin_wiki_id`, `client_id`, `project_id`, `purpose` y una lista explícita de referencias. LLMwiki obtiene el solicitante del canal autenticado, no del cuerpo. En este piloto Estimador solo puede solicitar para sí mismo.
2. **Decisión.** El mediador devuelve por un canal autenticado una decisión verificable de permiso o denegación, con `decision_id`, referencias permitidas y vencimiento. La decisión se vincula al solicitante, la wiki de origen, el destinatario, el propósito, el cliente, el proyecto y las referencias exactas de la solicitud. LLMwiki comprueba la vigencia y la revocación antes de liberar datos. Una decisión no verificable o de otro ámbito tampoco permite entrega.
3. **Respuesta y recibo.** LLMwiki devuelve solo los RFD permitidos, con texto, origen, fuente y revisión. Antes de responder, guarda un recibo con las identidades, el ámbito, el propósito, la decisión, el resultado y las referencias solicitadas, autorizadas y devueltas. No guarda cuerpos de RFD ni secretos en el recibo. Si falla su escritura, no devuelve registros. Un recibo del servidor no confirma la recepción por Estimador: si se pierde la respuesta, el resultado para el destinatario es indeterminado y no se reintenta automáticamente.

## Evidencia disponible y faltantes

| Servicio o rol | Disponible | Falta para SC-002 |
| --- | --- | --- |
| SIPI Insight — wiki origen | El creador aprobó el diseño y el alcance limitado indicado arriba. La [003 verificó su identidad](../../003-admin-agent-onboarding/quickstart.md#piloto-local-mtls-2026-11-23) en un piloto local con mTLS y la [005 probó la memoria de su propia wiki](../../005-wiki-rfd-insight/quickstart.md#repetición-en-los-repositorios-originales). Esas pruebas no habilitan el intercambio. | **Pendientes:** IDs de la wiki de Insight, del cliente y del proyecto Alfa en el entorno de prueba. No inferirlos del piloto previo. |
| SIPI Estimador — solicitante y destinatario | La 001 define el escenario de una conversación nueva; no hay contrato, destino ni identidad de servicio verificados para este recorrido. | Responsable, entorno, destino y puerto aprobados, protocolo y prueba verificable de identidad. Contrato para iniciar una conversación sin historial, emitir la solicitud con ámbito explícito y consumir contenido y procedencia autorizados. Canal y referencia no secreta de la credencial o sesión; permiso explícito para pedir Alfa, recibir solo lo autorizado y observar la denegación. |
| Mediador — emisor de la decisión | La constitución exige mediación verificable; el [contrato interno](agent-exchange.md) propone su frontera, no acredita un mediador desplegado. | Responsable e instancia disponible; destino, puerto, protocolo, identidad y prueba aprobados. Contrato y mecanismo de verificación de decisiones permitidas/denegadas, vigencia y revocación, y vinculación exacta con solicitante, origen, destinatario, propósito, cliente/proyecto y referencias. Autorización para resolver ambos casos y registrar recibos sanitizados. No tratar una decisión ausente, alterada o vencida como permiso. |

## Condiciones para levantar el bloqueo

- [ ] Confirmar los IDs del entorno de prueba: wiki de origen, cliente y proyecto Alfa, e identidades verificables de Estimador y del mediador.
- [ ] Obtener la confirmación de Estimador para solicitar y recibir solo los tres RFD sintéticos de Alfa y ejecutar los casos permitido y denegado.
- [ ] Obtener la confirmación del mediador, su disponibilidad y la autorización para emitir decisiones verificables de permiso y denegación en ese ámbito.

- Por cada servicio, el responsable debe confirmar por un canal aprobado **entorno y destino**, **operación autorizada**, **identidad esperada**, **contrato verificable** y **referencia no secreta del mecanismo de autenticación**. No copiar contraseñas, cookies, tokens ni claves privadas.
- Para la sesión de prueba, delimitar datos sintéticos, wikis, cliente/proyecto y referencias. Caso permitido: Estimador recibe únicamente RFD-001/002/003 de Alfa con procedencia. Caso denegado o sin mediador: no sale contenido ajeno o de Beta y se conserva el estado de negocio. Registrar la decisión, el ámbito y el recibo sin secretos. La conversación nueva se demuestra por separado en T052.
- Hasta tener estas confirmaciones y el prerrequisito T035 cumplido, no cerrar T036 ni iniciar T037–T038. No escanear destinos, reutilizar sesiones ni usar el piloto actual como autorización implícita.

El resultado de esta revisión es documental. No se contactó a los servicios y no se modificaron sus configuraciones.
