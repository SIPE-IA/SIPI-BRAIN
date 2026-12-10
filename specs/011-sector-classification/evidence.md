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

## 2026-12-10 — En ejecución con Haiku

Suite completa: 124 del backend y 45 del frontend correctas. Con SIPI Brain en ejecución se clasificaron los 6 registros existentes sin quedar pendientes (consultado por la API web): 1 en «Banca y finanzas», 3 en «Comercio» y 2 sin clasificar.

Observación: los registros de Fresenius, empresa médica, quedan en «Comercio» porque se clasifica la lógica de cada registro (pedidos, inventario), no el rubro de la empresa.

## 2026-12-10 — Sector por rubro de empresa

| Comprobación | Resultado |
|---|---|
| Pruebas nuevas antes de implementar | Fallan |
| Backend: suite completa | 128 correctas |
| Backend: `nexus_contributions`, `nexus_exchange` | 6 correctas |
| Frontend: `typecheck`, pruebas y compilación | 46 correctas |
| `haiku` con 20 empresas ficticias | 18/20 (90 %); los dos fallos son sinónimos («Hotelería», «Transporte y logística»); 3,8 s por empresa |

En ejecución, consultado por la API web: los 5 registros de Fresenius quedaron en «Salud» y el registro de `company-a` quedó sin clasificar.

## Pendiente

- Los textos de evaluación son cortos y claros; con documentos reales el acierto puede bajar.
- T024: escenarios de `quickstart.md` con SIPI Brain en ejecución y un modelo real.
- No se revisó la vista «Sectors» en un navegador.
- Sin revisión independiente del cambio (migración y permisos).
