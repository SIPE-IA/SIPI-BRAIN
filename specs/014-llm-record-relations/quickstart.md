# Quickstart

## Preparación

- Búsqueda semántica activa (spec 012).
- CLI de Claude con sesión iniciada.
- `SIPIBRAIN_RELATION_MODEL=claude-haiku-5-5`.
- `sipibrain init-db` para aplicar la migración 0012.
- Solo datos sintéticos.

## Pruebas automáticas

```sh
cargo test --locked --manifest-path backend/Cargo.toml --features spec001-exchange-contract --test record_relations --test sector_links --test sectors
npm --prefix frontend run typecheck
npm --prefix frontend test
```

## Escenarios en vivo

1. Guardar dos registros sintéticos de una empresa sobre el mismo fallo: aparece una línea punteada y, en menos de 5 minutos, continua; al tocarla se lee el motivo.
2. Guardar dos con vocabulario parecido y asuntos distintos: la línea punteada desaparece.
3. Reiniciar Brain: no hay consultas nuevas.
4. Quitar `SIPIBRAIN_RELATION_MODEL` y reiniciar: las confirmadas siguen; las no revisadas se ven punteadas con aviso.

## SC-001

Pasar los 40 pares de `evaluation/pairs.json` por el CLI real; deben coincidir al menos 34.

```sh
SIPIBRAIN_RELATION_MODEL=claude-haiku-5-5 cargo test --manifest-path backend/Cargo.toml --lib evaluate_pairs -- --ignored --nocapture
```
