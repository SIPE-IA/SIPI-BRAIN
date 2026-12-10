# Quickstart de validación

Contratos en [contracts/api.md](contracts/api.md), datos en [data-model.md](data-model.md). Usar datos ficticios.

## Preparación

1. CLI de Claude instalado y con sesión iniciada.
2. `SIPIBRAIN_SECTOR_MODEL=haiku` y arrancar `sipibrain serve`.

## Escenarios

| # | Acción | Resultado esperado |
|---|---|---|
| 1 | Guardar un registro sobre pedidos de equipos médicos y otro sobre conciliación bancaria | En menos de un minuto: Salud y Banca y finanzas |
| 2 | Guardar un registro sobre rutas de reparto de camiones | Aparece un sector nuevo, marcado como tal |
| 3 | Guardar una convención interna de nombres de ramas | Sin clasificar |
| 4 | Arrancar con `SIPIBRAIN_CLAUDE_BIN` apuntando a una ruta inexistente y guardar un registro | Se guarda; queda pendiente; se clasifica al corregir la ruta |
| 5 | Corregir un sector y editar el registro | La corrección se mantiene |
| 6 | Entrar con un usuario sin permiso sobre una empresa | No ve sus registros ni cuentan |
| 7 | Fusionar dos sectores | Los registros pasan al destino |

## Pruebas

```bash
cargo test --locked --manifest-path backend/Cargo.toml --test sectors
npm --prefix frontend test -- sectors
```

La precisión del modelo (SC-002) se mide aparte con 50 textos ficticios; no forma parte de `cargo test`.
