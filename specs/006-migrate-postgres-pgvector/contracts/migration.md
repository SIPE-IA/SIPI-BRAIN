# Contrato propuesto — Operación y corte

| Operación futura | Resultado observable |
| --- | --- |
| `sipibrain-migrate preflight --source <snapshot> --report <path>` | Solo lectura sobre origen/destino. Verifica esquema, integridad, versión, vector disponible y que el destino esté dedicado. Informe sin contenido ni secretos. |
| `sipibrain-migrate import --source <snapshot> --report <path>` | Importa una instantánea validada al destino dedicado. Se aplica como unidad; no abre tráfico ni promueve el destino. |
| `sipibrain-migrate verify --source <snapshot> --report <path>` | Verifica identidad del traslado, contenido tipado, claves y relaciones de los datos de negocio antes del corte. No cambia esos datos. |

El destino se obtiene de `SIPIBRAIN_DATABASE_URL` por configuración privada, no como argumento visible. Éxito: código 0 y estado explícito (`validated`, `imported` o `verified` según operación); fallo: código distinto de cero y diagnóstico sin datos de filas. Un reintento permitido devuelve el estado ya confirmado tras comprobar identidad e integridad, nunca una segunda importación silenciosa. Un informe exitoso, por sí solo, no habilita escrituras.

## Corte: el operador habilita un único destino

1. **Bloquear SQLite.** Un operador autorizado detiene y drena HTTP, CLI, seed y agentes, y retira el acceso de escritura al archivo SQLite activo a sus identidades de ejecución. No modifica el respaldo. PostgreSQL permanece sin permisos de escritura para el rol de ejecución; solo el rol separado de importación escribe el traslado en el destino aislado.
2. **Validar sin promover.** Capturar y verificar la instantánea, comprobar su restauración, importar y conciliar. Las pruebas que escriben se ejecutan en una copia desechable. Ni un informe exitoso ni los comandos del importador habilitan el rol de ejecución.
3. **Transferir autoridad.** Verificar de nuevo el bloqueo de SQLite y la evidencia de conciliación del destino exacto. En un paso operativo explícito, registrar `writes_enabled` y habilitar los permisos de escritura del rol de ejecución en ese destino como un único cambio confirmado en PostgreSQL. Registrar el identificador del traslado y del destino, el operador y la fecha, sin credenciales. Solo después se admite tráfico de escritura.
4. **Interrupción.** Si no se confirma el resultado, mantener cerrados los escritores de ambos lados hasta comprobar el estado y los permisos del destino; no elegir por inferencia ni habilitar ambos. El origen solo puede volver a admitir escrituras si se demuestra que el destino nunca se habilitó.

## Recuperación

Antes de habilitar escrituras en PostgreSQL, se puede restablecer el origen verificado con sesiones regeneradas. Desde la habilitación, detener escritores y recuperar sobre el almacenamiento intacto de PostgreSQL. En el ensayo, usar un registro independiente de las operaciones confirmadas y verificar sus efectos antes de reabrir. Si no se demuestran, no reabrir ni volver a SQLite. Este contrato no cubre la pérdida total del primario ni define una reversión automática a SQLite.
