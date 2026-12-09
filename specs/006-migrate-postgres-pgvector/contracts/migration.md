# Contrato — Operación y corte (`sipibrain-migrate`)

| Operación | Resultado observable |
| --- | --- |
| `sipibrain-migrate preflight --source <snapshot> --report <path>` | Solo lectura sobre origen y destino. Captura instantánea consistente mediante SQLite Backup API, valida integridad física y de claves foráneas, esquema admitido (`0013` o `0021`), clasificación exhaustiva de tablas/columnas, extensión `vector` (`0.8.x`), ausencia de autores técnicos sin marca y destino dedicado. Informe sin contenido de filas ni secretos. |
| `sipibrain-migrate import --source <snapshot> --report <path> [--manifest <private-path>]` | Importa una instantánea validada al destino dedicado en una única transacción (`SET CONSTRAINTS ALL DEFERRED`, ancestros primero, sincronización de secuencias, conciliación 100 % antes del commit). Registra `migration_cutover_state` en `validated`; no habilita tráfico ni promueve a `writes_enabled`. |
| `sipibrain-migrate verify --source <snapshot> --report <path> [--manifest <private-path>]` | Solo lectura sobre origen y destino. Verifica identidad del traslado, conteos, claves primarias, digests tipados y relaciones de negocio antes del corte. No modifica datos ni estado de corte. |

El destino se obtiene exclusivamente de `SIPIBRAIN_DATABASE_URL` por configuración privada, nunca como argumento CLI. Códigos de salida: `0` con estado explícito (`validated`, `imported` o `verified`); `2` si falta o es inválida `SIPIBRAIN_DATABASE_URL`; `1` ante cualquier fallo de validación, importación o conciliación con diagnóstico sin secretos ni valores de filas. Un reintento de `import` con la misma huella y destino no promovido revalida identidad e integridad devolviendo `idempotent_replay: true`, sin volver a insertar filas. Huella distinta, tablas ajenas o estado `writes_enabled` se rechazan. Un informe exitoso, por sí solo, nunca habilita escrituras.

## Corte: el operador habilita un único destino

1. **Bloquear SQLite.** Un operador autorizado detiene y drena HTTP, CLI, seed y agentes, y retira el acceso de escritura al archivo SQLite activo a sus identidades de ejecución. No modifica el respaldo. PostgreSQL permanece sin permisos de escritura para el rol de ejecución; solo el rol separado de importación escribe el traslado en el destino aislado.
2. **Validar sin promover.** Ejecutar `preflight`, `import` y `verify` contra el destino aislado; comprobar `status = "verified"`, `cutover_state = "validated"` y la coincidencia de `transfer_id` y `source_fingerprint`. Las pruebas que escriben se ejecutan en una copia desechable. Ni un informe exitoso ni los comandos de `sipibrain-migrate` habilitan el rol de ejecución ni promueven a `writes_enabled`.
3. **Transferir autoridad.** Verificar de nuevo el bloqueo de SQLite y la evidencia de conciliación del destino exacto. En un paso operativo explícito fuera del importador (ejecutado con el rol propietario/migrador en una sola transacción PostgreSQL), confirmar juntos el cambio de estado a `writes_enabled` y la concesión de permisos de escritura al rol de ejecución (manteniendo revocado el acceso del rol de ejecución sobre `migration_cutover_state` y `_sqlx_migrations`):

```sql
BEGIN;
UPDATE migration_cutover_state
SET state = 'writes_enabled',
    writes_enabled_at = '<RFC3339-UTC>',
    operator_id = '<identificador-operador>'
WHERE id = 1
  AND state = 'validated'
  AND transfer_id = '<transfer_id>'
  AND source_fingerprint = '<sha256-origen>';
-- Exigir exactamente 1 fila afectada antes de continuar.

GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO <runtime_role>;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO <runtime_role>;
REVOKE ALL ON TABLE migration_cutover_state FROM <runtime_role>;
REVOKE ALL ON TABLE _sqlx_migrations FROM <runtime_role>;
COMMIT;
```

Registrar el identificador del traslado (`transfer_id`), la base de destino, el operador y la fecha sin credenciales. Solo después se admite tráfico de escritura.
4. **Interrupción.** Si no se confirma el resultado de la transacción de corte, mantener cerrados los escritores de ambos lados hasta comprobar `migration_cutover_state.state` y los privilegios del rol de ejecución en PostgreSQL; no elegir por inferencia ni habilitar ambos. El origen SQLite solo puede volver a admitir escrituras si se demuestra que `state <> 'writes_enabled'` y el rol de ejecución nunca recibió permisos de escritura.

## Recuperación

Antes de habilitar escrituras en PostgreSQL, se puede restablecer el origen verificado con sesiones regeneradas. Desde la habilitación, detener escritores y recuperar sobre el almacenamiento intacto de PostgreSQL. En el ensayo, usar un registro independiente de las operaciones confirmadas y verificar sus efectos antes de reabrir. Si no se demuestran, no reabrir ni volver a SQLite. Este contrato no cubre la pérdida total del primario ni define una reversión automática a SQLite.
