# Data Model

Migraciones `0009_sectors.sql` y `0010_company_sectors.sql`.

## sectors

| Campo | Regla |
|---|---|
| `id` | Clave |
| `name` | 3–40 caracteres; único sin distinguir mayúsculas |
| `description` | Qué incluye; puede estar vacía |
| `created_by_system` | Verdadero si lo creó el modelo (se muestra como «nuevo») |
| `created_at` | Fecha |
| `merged_into` | Sector que lo absorbió; nulo si está activo |

Datos iniciales: Salud, Banca y finanzas, Comercio, Manufactura, Sector público. «Sin clasificar» no es una fila: es una asignación con `sector_id` nulo.

## company_sectors

Rubro de cada empresa. Nueva en `0010`.

| Campo | Regla |
|---|---|
| `wiki_id`, `company_id` | Clave conjunta |
| `sector_id` | Obligatorio; si el rubro no es claro no hay fila |
| `assigned_by` | Nombre del modelo, o la persona administradora que lo cambió |
| `assigned_at` | Fecha |

## record_sector_assignments

Solo se añaden filas (FR-015). La vigente es la más reciente de cada registro.

| Campo | Regla |
|---|---|
| `id` | Secuencia; ordena el historial |
| `record_id` | Registro |
| `revision_id` | Revisión clasificada |
| `sector_id` | Nulo = «Sin clasificar» |
| `source` | `auto` o `manual` |
| `assigned_by` | Nombre del modelo o usuario |
| `by_company` | Nuevo en `0010`, falso por defecto. Verdadero si el sector viene del rubro de la empresa |
| `assigned_at` | Fecha |

## Reglas

- **Pendiente de clasificar**: registro con empresa (`records.company_id` no nulo), no retirado, sin ninguna asignación `manual` y sin una asignación `by_company` para su revisión actual. Así las asignaciones anteriores a `0010` se rehacen una vez.
- **Rubro conocido**: si la empresa tiene fila en `company_sectors`, el registro la hereda sin consultar al modelo.
- **Rubro desconocido**: se consulta al modelo. Con respuesta clara se guarda la fila y se asigna a todos los registros no manuales de la empresa; si no, el registro queda «Sin clasificar».
- **Manual manda** (FR-009): tras una asignación `manual`, la tarea no vuelve a clasificar ese registro.
- **Fallo del modelo**: no se escribe nada; el registro sigue pendiente. Tras 3 respuestas inválidas de la misma revisión se salta hasta reiniciar el servidor, para no bloquear a los demás. Si el CLI no responde (apagado, sin sesión o sin cupo), no cuenta como intento.
- **Fusionar**: las asignaciones vigentes del sector origen reciben una fila nueva con el destino y el mismo `source`; las filas de `company_sectors` pasan al destino; el origen queda con `merged_into`. Si el modelo propone el nombre de un sector fusionado, se usa el destino.
- **Cambio por administrador** (FR-018): reemplaza la fila de `company_sectors` y añade a cada registro no manual de la empresa una fila `auto` con `by_company` verdadero y `assigned_by` la persona. Como la fila ya existe, el modelo no vuelve a decidir.
- **Retirado**: no se cuenta ni se muestra.
