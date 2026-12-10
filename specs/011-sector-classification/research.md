# Research

## Cambio del 2026-12-10: el sector es el rubro de la empresa

- **Decisión**: se clasifica la empresa, no cada registro. El rubro se guarda una vez por wiki y empresa y todos sus registros automáticos lo heredan.
- **Motivo**: aclaración del usuario; por registro, una empresa médica quedaba en «Comercio».
- **Qué lee el modelo**: el nombre de la empresa y los títulos y textos de sus registros, hasta 8000 caracteres.
- **Rubro no claro**: no se guarda; sus registros quedan «Sin clasificar» y se vuelve a preguntar cuando llegue un registro nuevo o editado. Al determinarse, se mueven todos los que no sean manuales.
- **Registros ya clasificados**: se reclasifican una vez, añadiendo filas; el historial se conserva.
- **Corrección**: un administrador puede cambiar el rubro de una empresa (FR-018); sin esto un error se heredaba para siempre.
- **Alternativas**: preguntar por cada registro incluyendo el nombre de la empresa (respuestas distintas dentro de una empresa); que una persona declare el rubro (no es automático).

## Cambio del 2026-12-10: CLI de Claude en lugar de modelo local

- **Decisión**: clasificar con `claude -p` y el modelo Haiku. Sustituye las decisiones sobre Ollama y `reqwest` descritas abajo, que quedan como historial.
- **Motivo**: el modelo local probado acertó 29/50 y uno mayor consume varios GB; Haiku acertó 50/50 (3,9 s por registro) sin consumo local. El usuario lo aprobó.
- **Coste**: unos 0,0003 USD por registro según el propio CLI.
- **Consecuencia**: el texto de los registros sale del servidor hacia Anthropic. El servidor necesita el CLI instalado y con sesión iniciada.

## Dónde corre el modelo

- **Decisión**: Ollama en el mismo equipo, por HTTP a loopback. Brain rechaza cualquier otra dirección.
- **Motivo**: FR-014 (decisión del usuario). Ollama ya está instalado en la PC de desarrollo.
- **Alternativas**: Jev (según las fuentes consultadas solo existe como API externa y no genera nombres); API externa (saca datos del servidor); que el agente envíe el sector (no cubre lo creado en la web).

## Qué modelo

- **Decisión**: configurable con `SIPIBRAIN_SECTOR_MODEL`; sin esa variable la clasificación queda desactivada. Se empieza probando un modelo abierto pequeño (clase 4B).
- **Motivo**: no se ha comprobado la memoria del equipo ni medido ningún modelo. Se elige con el conjunto de 50 textos (SC-002: 80 % o más).
- **Alternativas**: fijar un modelo en el código (obliga a recompilar para cambiarlo).

## Cuándo se clasifica

- **Decisión**: una tarea en segundo plano revisa cada 15 segundos los registros de empresa cuya revisión actual no está clasificada, y procesa uno a la vez.
- **Motivo**: cubre registros nuevos, editados, anteriores (FR-010) y reintentos tras un fallo (FR-006) con una sola consulta.
- **Alternativas**: cola de trabajos como la búsqueda semántica (más tablas y estados sin beneficio a esta escala).

## Cómo responde el modelo

- **Decisión**: salida JSON forzada por esquema: `{"sector": "<nombre existente, nombre nuevo o Sin clasificar>"}`. El prompt incluye los sectores existentes con su descripción y pide reutilizarlos.
- **Motivo**: FR-016; una salida cerrada limita el efecto de instrucciones escritas dentro de un registro.
- **Confianza (FR-005)**: se pide responder «Sin clasificar» ante la duda; no se usa una puntuación numérica del modelo porque no es fiable.

## Nombres de sectores nuevos (FR-017)

- **Decisión**: se acepta solo si tiene de 3 a 40 caracteres, solo letras y espacios, y no contiene ningún nombre ni identificador de empresa, cliente, proyecto o usuario registrado. Si no pasa, el registro queda «Sin clasificar».
- **Límite**: no detecta nombres de personas o marcas que no estén registrados; un administrador puede renombrar.

## Cliente HTTP

- **Decisión**: añadir `reqwest` sin TLS.
- **Motivo**: el backend no tiene cliente HTTP.
- **Alternativas**: llamar a un script de Python como la búsqueda semántica (un proceso más para una sola petición).
