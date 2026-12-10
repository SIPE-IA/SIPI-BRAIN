# Data Model

Migración `0009_sectors.sql`.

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
| `assigned_at` | Fecha |

## Reglas

- **Pendiente de clasificar**: registro con empresa (`records.company_id` no nulo), no retirado, sin asignación para su revisión actual y sin ninguna asignación `manual`.
- **Manual manda** (FR-009): tras una asignación `manual`, la tarea no vuelve a clasificar ese registro.
- **Fallo del modelo**: no se escribe nada; el registro sigue pendiente. Tras 3 respuestas inválidas de la misma revisión se salta hasta reiniciar el servidor, para no bloquear a los demás. Si el CLI no responde (apagado, sin sesión o sin cupo), no cuenta como intento.
- **Fusionar**: las asignaciones vigentes del sector origen reciben una fila nueva con el destino y el mismo `source`; el origen queda con `merged_into`. Si el modelo propone el nombre de un sector fusionado, se usa el destino.
- **Retirado**: no se cuenta ni se muestra.
