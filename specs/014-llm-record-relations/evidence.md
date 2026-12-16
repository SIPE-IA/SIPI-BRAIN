# Evidencia

2026-12-11, datos sintéticos salvo donde se indica.

## Pruebas

- Backend completo (`--features spec001-exchange-contract --no-fail-fast`): 178 pasan, 0 fallan, 2 ignoradas.
- Frontend: typecheck sin errores, 60/60 pruebas, build correcto.
- La primera ejecución completa falló en el límite de 3 s con 100 registros (3,1 s) porque se consultaba cada par pendiente por separado. Con una sola consulta la pantalla baja de 1,6 s a 0,14 s.

## SC-001

40 pares de `evaluation/pairs.json` con `claude-haiku-5-5`: 38 aciertos (mínimo 34), 168 s. Los 2 fallos fueron respuestas ilegibles, que no crean conexión. De las 20 relaciones, 14 recibieron además el mismo tipo que la etiqueta.

## Alternativas locales medidas con los mismos pares

Umbrales ajustados sobre estos 40 pares, por lo que son optimistas.

| Método | Aciertos | Relaciones halladas | Falsas |
|---|---|---|---|
| `multilingual-e5-small` solo (corte 0,909) | 34 | 17 de 20 | 3 |
| `bge-reranker-v2-m3` int8 (corte 0,012) | 37 | 20 de 20 | 3 |

El reranker no está integrado: decisión pendiente del usuario.

## En vivo

Migración 0012 aplicada a la base de desarrollo. Con la revisión apagada, la pantalla Sectors muestra la conexión existente punteada, el aviso y su explicación al elegirla, sin errores de página.

## Pendiente

- T019: los escenarios 1 a 3 de `quickstart.md` con Claude activo no se recorrieron, porque la base de desarrollo tiene registros de Fresenius y enviarlos a Anthropic no está confirmado. SC-002 no se midió.
