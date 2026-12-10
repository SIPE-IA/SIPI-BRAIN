# Evidencia

## 2026-12-10 — Historias 1 a 3

| Comprobación | Resultado |
|---|---|
| Pruebas de esquema y de sectores antes de implementar | Fallan |
| Backend: suite completa (`cargo test --locked`) | 124 correctas |
| Backend: `sectors`, `nexus_contributions`, `nexus_exchange` con `spec001-exchange-contract` | 15 correctas |
| Frontend: `typecheck`, pruebas y compilación | 45 correctas |

Las pruebas de esta tabla usaban un Ollama simulado.

## 2026-12-10 — Cambio al CLI de Claude

`cargo test --test sectors` con un CLI simulado: 9 correctas.

## Evaluación de modelos (50 textos ficticios, uno por llamada)

| Modelo | Aciertos | Tiempo medio por registro | Veredicto |
|---|---|---|---|
| `qwen2.5-coder:1.5b` (local) | 29/50 (58 %) | 1,7 s (peor 9,1 s) | No cumple SC-002 (80 %) |
| `haiku` (CLI de Claude) | 50/50 (100 %) | 3,9 s (peor 5,4 s) | Elegido |

## Pendiente

- Los textos de evaluación son cortos y claros; con documentos reales el acierto puede bajar.
- T024: escenarios de `quickstart.md` con SIPI Brain en ejecución y un modelo real.
- No se revisó la vista «Sectors» en un navegador.
- Sin revisión independiente del cambio (migración y permisos).
