# Fuentes SQLite sintéticas de la feature 006

Genere una copia desechable para probar el importador. El generador no consulta, abre ni modifica una base de datos de SIPI-brain existente y exige que el directorio de salida todavía no exista.

```powershell
$env:SIPI_FIXTURE_TEST_SCRATCH = [IO.Directory]::CreateTempSubdirectory('sipi-006-fixture-').FullName
python -B backend/tests/fixtures/sqlite-006/generate.py "$env:SIPI_FIXTURE_TEST_SCRATCH/sources"
python -B -m unittest discover -s backend/tests/fixtures/sqlite-006 -p test_fixture.py -v
```

| Archivo generado | Caso |
| --- | --- |
| `representative.db` | Una fila o más en cada tabla de negocio, wikis separadas, cliente/proyecto nulo, revisión cabeza diferida, historial, conflictos, Insight y recibos. |
| `empty.db` | Esquema completo hasta 0013 sin filas de negocio. |
| `crlf-ledger.db` | Esquema vacío completo con los checksums SQLx observados en un checkout CRLF de Windows. |
| `unsupported.db` | Esquema anterior, hasta 0012; no se trata como una instalación 0013. |
| `broken-reference.db` | Esquema completo, con una revisión cabeza inexistente detectable mediante `foreign_key_check`. |
| `legacy-author.db` | Principal histórico creado antes de 0010 cuyo autor queda inactivo y sin marca técnica. Su validez formal en SQLite no concede autoridad en el destino. |
| `corrupt.db` | Contenido sintético que SQLite no reconoce como base. |

No se versiona ninguna base de datos generada. Los usuarios sintéticos de `seed.sql` no tienen hashes de contraseña válidos. Las pruebas HTTP del baseline crean sus propios usuarios de prueba en destinos aislados.

## Procedencia y contratos

- `migrations/` contiene los bytes Git del baseline `0bd7dd28dd5f09ed4356fd8a2df7f0eca8fe363a`. `manifest.json` fija SHA-256 de archivo y los SHA-384 de SQLx para los bytes del blob y la conversión CRLF comprobada en Windows. El generador reproduce el registro `_sqlx_migrations` con fechas y tiempos deterministas.
- `test_fixture.py` comprueba integridad, claves foráneas, cobertura de tablas, orden de identificadores, valores nulos, cobertura de asignaciones y fallos de los orígenes deliberadamente inválidos. Las pruebas de lectura abren las bases generadas en modo solo lectura.
- Para la paridad HTTP, ejecutar en una copia aislada del commit baseline: `cargo test --locked --offline --manifest-path <baseline>/backend/Cargo.toml --test wiki_contract --test rfd_retrieval --test authorization_regressions`. `wiki_contract` fija el error indistinguible 404 y la idempotencia; `rfd_retrieval` fija el orden de registros, la procedencia y el cliente nulo; `authorization_regressions` fija las denegaciones por falta o revocación de asignación.
- Evidencia observada en el baseline aislado: `wiki_contract` 4/4, `rfd_retrieval` 3/3 y `authorization_regressions` 3/3; ejecución offline.
