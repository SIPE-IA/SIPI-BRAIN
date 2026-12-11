# Data Model

## record_relations (nueva)

| Campo | Tipo | Regla |
|---|---|---|
| wiki_id | TEXT | referencia a `wikis` |
| record_a, record_b | TEXT | referencia a `records`; `record_a < record_b` (`COLLATE "C"`) |
| revision_a, revision_b | TEXT | referencia a `revisions`; texto que se revisó |
| related | BOOLEAN | veredicto |
| kind | TEXT | `same_topic`, `depends_on` o `contradicts`; obligatorio si `related`, nulo si no |
| reason | TEXT | 1 a 300 caracteres; obligatorio si `related`, nulo si no |
| model | TEXT | modelo que respondió |
| created_at | TEXT | fecha |

Clave primaria: `(revision_a, revision_b)`.

Si un registro cambia, su revisión principal cambia y el par vuelve a ser candidato; la fila anterior deja de usarse. Los registros retirados se excluyen al leer. No se guardan candidatos: se calculan.
