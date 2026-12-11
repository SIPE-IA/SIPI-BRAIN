# Implementation Plan: Relaciones entre registros por significado

**Branch**: `012-semantic-record-links` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)

## Summary

Ejecutar `multilingual-e5-small` en el equipo (ONNX), generar los embeddings en segundo plano, calcular las relaciones al consultar la pantalla de sectores y dibujarlas en una red organizada por sector y, dentro, por empresa. Se reutilizan las tablas, la cola de indexación y el control de activación de la especificación 006.

## Technical Context

**Language/Version**: Rust (backend), TypeScript + Vue 3 (frontend), Python 3.13 (proceso de inferencia)

**Primary Dependencies**: existentes, más `onnxruntime`, `tokenizers` y `numpy` en un entorno virtual de Python propio

**Storage**: PostgreSQL 18 + pgvector; sin migraciones nuevas

**Testing**: `cargo test`, `vitest`; una evaluación opcional con el modelo real

**Target Platform**: entorno local en Windows

**Project Type**: aplicación web

**Performance Goals**: registro nuevo relacionado en menos de 1 minuto; red con 100 registros en menos de 3 segundos

**Constraints**: sin red en ejecución; modelo fijado por SHA-256; sin líneas entre empresas

**Scale/Scope**: cientos de registros

## Constitution Check

| Principio | Cumplimiento |
|---|---|
| 1. Simplicidad | Sin tablas nuevas ni motor de grafos; las relaciones se calculan al consultar. |
| 2. LLM Wiki | Solo se compara conocimiento vigente; las fuentes originales no se tocan ni se indexan. |
| 3. Aislamiento | Un par exige misma wiki y misma empresa, y permiso de lectura sobre ambos registros. |
| 4. Trazabilidad | La activación registra el operador, como en la 006. No hay intercambios nuevos. |
| 5. Contexto, no autoridad | La línea es una sugerencia calculada; no crea enlaces ni dependencias. Los registros en conflicto quedan fuera. |
| 6. Datos mínimos | El texto no sale del equipo. |

Resultado antes y después del diseño: sin violaciones.

## Estado actual comprobado

- `scripts/semantic-inference/server.py` menciona `SIPIBRAIN_SEMANTIC_MODEL_DIR`, pero siempre usa el método determinista. El modelo real no está implementado.
- `index_all_pending` no se llama desde el servidor: nadie genera embeddings.
- `set_activation_state` no se llama desde ningún comando: no hay forma de activar la función.
- La base local tiene 6 registros y 0 embeddings.

## Project Structure

```text
scripts/semantic-inference/
├── server.py              # añadir el modelo ONNX cuando hay directorio de modelo
├── download_model.py      # nuevo: descarga única con verificación SHA-256
├── requirements.txt       # nuevo: versiones fijadas
└── manifest.json
backend/src/
├── semantic_index.rs      # perfil del modelo real y bucle de indexación
├── semantic_search.rs     # runtime según el perfil configurado
├── sectors.rs             # relaciones en la respuesta de /api/sectors
└── main.rs                # arrancar el indexador; comando semantic-index activate
backend/tests/sector_links.rs                  # nuevo
frontend/src/components/SectorNetwork.vue      # secciones por sector y empresa, líneas
frontend/src/views/SectorsView.vue             # relacionados en la ventana y avisos
frontend/src/tests/sectors.spec.ts
```

**Structure Decision**: se amplían los módulos existentes; solo son nuevos el script de descarga, las dependencias fijadas y una prueba.

## Orden de entrega

1. Modelo real en el proceso de inferencia y su descarga verificada.
2. Indexación en segundo plano y comando de activación.
3. Relaciones en la API, con pruebas de aislamiento.
4. Red por sector y empresa en la pantalla.
5. Medición del umbral y evaluación de la 006 antes de activar.

## Riesgos

- Activar la búsqueda semántica habilita también la búsqueda web, la de agentes y la recuperación 70/30, no solo las líneas.
- El control de la 006 exige cobertura total: al guardar un registro, la función queda unos segundos en «preparando».
- Si la evaluación de la 006 (90 % de aciertos) no se cumple con este modelo, no se activa y hay que revisarlo con el usuario.
