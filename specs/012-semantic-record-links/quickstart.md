# Quickstart de validación

Contrato: [contracts/sector-links.md](contracts/sector-links.md). Datos: [data-model.md](data-model.md).

## Preparar

1. Crear el entorno virtual e instalar `scripts/semantic-inference/requirements.txt`.
2. Ejecutar `python scripts/semantic-inference/download_model.py <carpeta>` (unos 490 MB, una sola vez). Debe terminar verificando los SHA-256.
3. Definir `SIPIBRAIN_SEMANTIC_MODEL_DIR` y `SIPIBRAIN_PYTHON`, y arrancar SIPI Brain.

## Pruebas automatizadas

```bash
cargo test --locked --manifest-path backend/Cargo.toml --features spec001-exchange-contract
npm --prefix frontend test
```

## Escenarios

| # | Acción | Resultado esperado |
|---|---|---|
| 1 | Abrir Sectors sin activar | Red y lista visibles, aviso de función desactivada, sin líneas |
| 2 | Esperar la indexación | Todos los registros quedan preparados |
| 3 | Ejecutar la evaluación de la 006 y activar | `activate` termina en habilitado |
| 4 | Abrir Sectors | Secciones por sector y empresa; líneas entre registros del mismo tema |
| 5 | Guardar un registro parecido a otro | Aparece unido en menos de un minuto |
| 6 | Dos empresas con el mismo texto | Ninguna línea entre ellas |
| 7 | Usuario sin permiso sobre un registro | No ve el registro, ni sus líneas, ni se cuenta como pendiente |
| 8 | `deactivate` | Vuelve al escenario 1 |
