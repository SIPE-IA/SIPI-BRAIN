# Research

## Estado actual de la captura desde CLIs

- **Hallazgo**: SIPI Brain ya recibe aportes (`POST /api/nexus-exchange/v1/contributions`) y guarda en la fuente original el usuario, el identificador de la herramienta y la fecha. En Nexus existe la herramienta `submit_contribution`, en cambios sin confirmar. La captura automática (010, T032, T033 y T039) no existe.
- **Consecuencia**: el contexto por persona no depende de construir la captura automática; basta con que el CLI llame a `submit_contribution`.

## Identificación de la persona

- **Decision**: el CLI envía `person_email` (el de `~/.nexus/user.json`, como ya hace al pedir contexto); Nexus comprueba el dominio permitido y lo reenvía; Brain lo traduce a un usuario.
- **Rationale**: elección del usuario (opción B).
- **Alternatives considered**: usuario fijado en la credencial (`brain_username`, 010 FR-008): descartado por exigir una credencial por persona.

## Dónde vive el contexto de una persona

- **Decision**: no se crea una wiki por persona. El bloque es una consulta sobre los aportes cuyo contribuyente es esa persona, dentro de las empresas que quien mira puede leer.
- **Rationale**: el aporte ya se guarda en la memoria de la empresa, que es compartida (FR-008); copiarlo duplicaría datos y permisos.
- **Alternatives considered**: wiki por persona: obliga a repetir permisos y a mover información.

## Correos desconocidos

- **Decision**: se anota el correo y la herramienta como pendientes y el aporte se rechaza sin guardar su texto.
- **Rationale**: FR-004; el administrador necesita ver qué correos asociar.

## Wikis por herramienta

- **Decision**: dejan de mostrarse como bloques; no se borran.
