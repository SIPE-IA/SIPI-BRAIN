# Research

## 1. Cómo llamar a la IA

- **Decision**: reutilizar la invocación de `sectors.rs` (`claude -p --output-format json --tools "" --strict-mcp-config --setting-sources "" --no-session-persistence`), extraída para que devuelva el JSON de la respuesta.
- **Rationale**: ya trata el texto como no confiable y no entrega al CLI la configuración del servidor (cumple FR-009).
- **Alternatives**: API con SDK (exige clave y dependencia nueva).

## 2. Modelo

- **Decision**: variable `SIPIBRAIN_RELATION_MODEL`, recomendado `claude-haiku-5-5`. Sin ella, la revisión está apagada.
- **Rationale**: mismo patrón que `SIPIBRAIN_SECTOR_MODEL`.
- **Alternatives**: compartir la variable de sectores (no permite subir de modelo solo aquí).

## 3. Candidatos

- **Decision**: un par es candidato si uno está entre los 5 más parecidos del otro, en la misma wiki y empresa, con similitud mínima 0,84 (modelo local) o 0,45 (perfil de pruebas).
- **Rationale**: más amplio que la regla de la spec 012, porque ahora Claude descarta los falsos.
- **Alternatives**: todos contra todos (coste cuadrático).
- **Pendiente**: calibrar 0,84 con `specs/012-semantic-record-links/evaluation/records.json`.

## 4. Qué se dibuja

- Confirmadas: siempre.
- Descartadas por Claude: nunca.
- Sin revisar, con IA disponible: todos los candidatos, punteados (FR-011).
- Sin revisar, sin IA: solo los que cumplen la regla actual de la spec 012, punteados (FR-008).

## 5. Orden y fallos

- Primero los pares con la revisión más reciente, para cumplir SC-002 aunque haya atraso.
- CLI sin respuesta: reintento tras 60 s.
- Respuesta ilegible o error del CLI para un par: hasta 3 intentos y se pasa al siguiente; el contador vive en memoria, así que un reinicio los reintenta.
- CLI que no arranca: no cuenta contra ningún par.
- Pares con posible secreto: se saltan sin llamar al CLI.
