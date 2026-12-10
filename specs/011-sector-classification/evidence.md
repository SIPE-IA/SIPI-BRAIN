# Evidencia

## 2026-12-10 — Historias 1 a 3

| Comprobación | Resultado |
|---|---|
| Pruebas de esquema y de sectores antes de implementar | Fallan |
| Backend: suite completa (`cargo test --locked`) | 124 correctas |
| Backend: `sectors`, `nexus_contributions`, `nexus_exchange` con `spec001-exchange-contract` | 15 correctas |
| Frontend: `typecheck`, pruebas y compilación | 45 correctas |

Las pruebas usan un Ollama simulado.

## Evaluación de modelos (50 textos ficticios)

| Modelo | Aciertos | Tiempo medio por registro | Veredicto |
|---|---|---|---|
| `qwen2.5-coder:1.5b` | 29/50 (58 %) | 1,7 s (peor 9,1 s) | No cumple SC-002 (80 %) |

Fallos principales: sector público clasificado como «Seguridad» (sector inventado) y notas técnicas como «Logística» en vez de «Sin clasificar».

## Pendiente

- T021: elegir un modelo que cumpla el 80 % y anotar la memoria que usa.
- T024: escenarios de `quickstart.md` con SIPI Brain en ejecución y un modelo real.
- No se revisó la vista «Sectors» en un navegador.
- Sin revisión independiente del cambio (migración y permisos).
