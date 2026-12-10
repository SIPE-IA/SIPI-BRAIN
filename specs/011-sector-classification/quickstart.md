# Quickstart de validación

Contratos en [contracts/api.md](contracts/api.md), datos en [data-model.md](data-model.md). Usar datos ficticios.

## Preparación

1. CLI de Claude instalado y con sesión iniciada.
2. `SIPIBRAIN_SECTOR_MODEL=haiku` y arrancar `sipibrain serve`.

## Escenarios

| # | Acción | Resultado esperado |
|---|---|---|
| 1 | Guardar en una empresa médica un registro sobre inventario y en un banco otro sobre conciliación | En menos de un minuto: Salud y Banca y finanzas |
| 2 | Guardar un registro en una empresa de transporte | Aparece un sector nuevo, marcado como tal |
| 3 | Guardar una convención interna de nombres de ramas en la empresa médica | Salud, igual que el resto de la empresa |
| 4 | Arrancar con `SIPIBRAIN_CLAUDE_BIN` apuntando a una ruta inexistente y guardar un registro | Se guarda; queda pendiente; se clasifica al corregir la ruta |
| 5 | Corregir un sector y editar el registro | La corrección se mantiene |
| 6 | Entrar con un usuario sin permiso sobre una empresa | No ve sus registros ni cuentan |
| 7 | Fusionar dos sectores | Los registros pasan al destino |
| 8 | Como administrador, cambiar el sector de una empresa y guardar otro registro suyo | Los registros no corregidos a mano y el nuevo quedan en ese sector |

## Pruebas

```bash
cargo test --locked --manifest-path backend/Cargo.toml --test sectors
npm --prefix frontend test -- sectors
```

La precisión del modelo (SC-002) se mide aparte con 20 empresas ficticias; no forma parte de `cargo test`.
