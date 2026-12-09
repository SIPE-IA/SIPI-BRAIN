# Plan de implementación: Migración de SQLite a PostgreSQL con pgvector

**Rama**: `codex/006-migrate-postgres-pgvector` | **Fecha**: 2026-11-30 | **Spec**: [006](spec.md)
**Baseline de código**: `0bd7dd2` (incluye 005; conservar al integrar la 006).

## Resumen

Mover toda la persistencia de SIPI-brain a PostgreSQL con pgvector. Importar una instantánea SQLite verificada, probar paridad y reabrir con las capacidades actuales; activar después la búsqueda semántica simultáneamente para web y agentes, solo sobre entradas vigentes autorizadas. Una vez habilitadas las escrituras en PostgreSQL, no volver por defecto al archivo SQLite: conservar el destino como autoridad y recuperar allí.

## Contexto técnico

| Área | Diseño |
| --- | --- |
| Lenguajes y plataforma | Rust 1.98 / edición 2024; Axum, Tokio y SQLx; Vue 3 / TypeScript y Node según `frontend/package.json`. Windows para desarrollo y pruebas locales; servicio PostgreSQL reproducible en contenedor Linux para integración. |
| Persistencia | PostgreSQL 18 + pgvector 0.8.x; versión de parche e imagen fijadas después de verificar compatibilidad. SQLite únicamente en importador y fixtures históricos. DSN privado explícito, sin fallback; cuentas separadas para aprovisionamiento, importación y ejecución. |
| Pruebas | Cargo, Vitest y fixture mTLS local; cada suite con destino PostgreSQL aislado y datos sintéticos. Comparar resultados con el baseline capturado; no usar agentes ni bases reales. |
| Alcance | HTTP, autenticación/sesiones, comandos, seed, stdio, pasarela mTLS, scripts de desarrollo, pruebas y documentación. Mantener certificados, claves y configuración fuera de la base si ya son externos. |
| Rendimiento y escala | Medir volumen, bytes, tiempos de snapshot/importación/validación y restauración; acordar ventana con esos datos antes del corte. Medir latencia p95 y capacidad de preparación semántica por wiki y por canal; aplicar el umbral de relevancia de SC-003. No se declara un SLA nuevo. |

## Verificación constitucional

| Principio | Antes de investigar | Después de diseñar |
| --- | --- | --- |
| Simplicidad y alcance | Un único motor de ejecución, sin reescribir la aplicación. | Cumple en diseño: importador separado y búsqueda exacta; sin motor dual ni ANN en esta entrega. |
| Memoria LLM Wiki y trazabilidad | Conservar fuentes, revisiones, índice lógico, historial y referencias. | Cumple en diseño: [modelo](data-model.md) y conciliación verificable; la representación nunca reemplaza a la fuente. |
| Aislamiento, intercambio y contexto | No modificar roles ni conceder acceso por recuperar contenido. | Cumple en diseño: misma autorización, elegibilidad vigente y [contratos](contracts/semantic-search.md) separados; sin acceso transwiki directo. |
| Datos mínimos y verificación | Sin secretos en artefactos y sin uso de datos reales no autorizado. | Cumple en diseño: inferencia privada, reportes sin contenido, dos ensayos de recuperación. Prueba ejecutable y aprobación operativa pendientes. |

## Estructura del proyecto

- **Diseño 006:** [investigación](research.md), [modelo](data-model.md), [contratos](contracts/), [validación](quickstart.md). `tasks.md` se genera después.
- **Backend:** `backend/src/` conserva los routers y servicios; `backend/migrations/` pasa al esquema PostgreSQL, con fixtures SQLite históricos explícitos; `backend/tests/` cubre paridad, concurrencia y datos. Importador como binario/paquete aislado para que el servidor no compile ni requiera SQLite.
- **Web y operación:** `frontend/src/` añade el modo semántico en la wiki; `scripts/` adapta arranque local, pruebas y transporte del agente. La inferencia reutiliza un único proceso privado; stdio no carga los pesos.

## Fases de implementación

1. **Persistencia base (FR-001/005/006):** portar esquema, roles, sesiones y cada escritor a PostgreSQL; fijar paridad de errores, orden, nulos, filtros y acceso. Probar instalación vacía y concurrencia (alta, conflictos, idempotencia y recibos).
2. **Traslado y reapertura (FR-002/003/004):** importar y conciliar el snapshot final de un origen sin escritores. El operador autorizado impide que HTTP, CLI, seed y agentes escriban en SQLite antes de habilitar el rol escritor de PostgreSQL y registra la transición para el destino conciliado. Ensayar recuperación previa al corte y posterior con almacenamiento PostgreSQL intacto y un registro externo de todas las confirmaciones del ensayo; queda fuera la pérdida total del primario. La preparación semántica no bloquea reabrir tras validar datos, recuperación y flujos existentes.
3. **Búsqueda semántica (FR-007/008):** preparar vectores con inferencia local y ofrecer estado y reintentos mediante una CLI privada de operación. Ejecutar SC-003 con los dos canales activos solo en un candidato aislado. Activar el servicio en ambos canales con un único control al validar cobertura en el destino y hacer coincidir la evidencia con la versión y el perfil desplegados. Una incidencia semántica no afecta lectura ni búsqueda actual.

## Fase final: cierre de implementación

- [ ] Registrar pruebas y evidencia de SC-001–SC-004, medir la ventana de mantenimiento y documentar los prerrequisitos operativos pendientes antes de cualquier corte real.
- [ ] Actualizar `AGENTS.md` con las decisiones y convenciones transversales de la 006, una línea por decisión con referencia a la spec.
