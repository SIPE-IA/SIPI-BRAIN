# Evidencia de la especificación 012

Fecha: 2026-12-10. Modelo: `multilingual-e5-small` (ONNX), SHA-256 `ca456c06…8665`.

## SC-003 de la especificación 006, con el modelo real

Pruebas `semantic_web_contract` y `semantic_agent_contract` ejecutadas con `SIPIBRAIN_SEMANTIC_MODEL_DIR` y `SIPIBRAIN_PYTHON`, corpus `semantic-006-synthetic-multilingual-v1`.

| Canal | Aciertos en los 5 primeros | Latencia p95 | Aislamiento |
|---|---|---|---|
| Web | 12/12 (100 %) | 224 ms | pruebas en verde |
| Agentes | 12/12 (100 %) | 153 ms | pruebas en verde |

Resultado: **pasa** (mínimo 90 %).

## SC-001: precisión de las líneas

20 registros sintéticos en español ([evaluation/records.json](evaluation/records.json)), medidos con [evaluation/measure.py](evaluation/measure.py). Una línea es correcta si une dos registros del mismo tema.

| Umbral | Líneas | Correctas | Precisión |
|---|---|---|---|
| 0,88 | 24 | 14 | 58 % |
| 0,89 | 19 | 12 | 63 % |
| 0,90 (aplicado) | 14 | 9 | 64 % |
| 0,91 | 8 | 5 | 62 % |
| 0,92 | 5 | 3 | 60 % |

Con esa regla (hasta 3 líneas por registro) no se alcanzaba el 80 %: las puntuaciones de este modelo se concentran entre 0,84 y 0,92.

### Regla aplicada desde el 2026-12-11

Decisión del usuario: unir solo cuando cada registro es el más parecido al otro.

| Umbral | Líneas | Correctas | Precisión |
|---|---|---|---|
| 0,84 a 0,90 (aplicado: 0,88) | 5 | 4 | 80 % |
| 0,91 a 0,92 | 3 | 2 | 67 % |

Resultado: **pasa**, con poco margen: son solo 5 líneas y la regla se eligió sobre este mismo conjunto, así que con datos reales puede variar.

## SC-004: tiempo con 100 registros

Prueba `a_hundred_records_open_in_under_three_seconds` (base de datos de prueba, perfil determinista): 146 líneas calculadas en 135 ms. **Pasa** (límite 3 s).

## Activación local

Los 6 registros activos quedaron indexados y `semantic-index activate` terminó habilitado. La pantalla Sectors muestra las secciones por sector y empresa y la ventana de registro, sin errores en el navegador. Con el umbral inicial de 0,90 no dibujaba líneas (la pareja más parecida puntúa 0,896).

## Suites

Backend: 167 pruebas, sin fallos. Frontend: 50 pruebas, comprobación de tipos y compilación correctas.

## Pendiente

- Escenario 5 del quickstart en vivo (un registro nuevo aparece unido en menos de un minuto). Las pruebas automatizadas lo cubren tras una pasada del indexador, que se ejecuta cada 10 segundos.
- Escenarios 1 y 8 en vivo (pantalla desactivada); cubiertos por pruebas automatizadas.
