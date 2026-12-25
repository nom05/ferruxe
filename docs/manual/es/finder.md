# Buscador difuso

## Buscar

`/` busca en todo el árbol desde el directorio actual. No hace falta escribir el
nombre entero: `cfgrs` encuentra `config/reader.rs`. Los resultados aparecen
mientras se recorre el árbol.

| Teclas | Acción |
| --- | --- |
| `<down>`, `<c-n>`, `<c-j>` | Resultado siguiente |
| `<up>`, `<c-p>`, `<c-k>` | Resultado anterior |
| `<cr>` | Ir al fichero |
| `<c-v>` | Ir al fichero y dejarlo marcado |
| `<c-q>` | Abrir los resultados como una [lista](lists.md) sobre la que operar |
| `<c-h>` | Incluir los ocultos y los que ignora git |
| `<esc>` | Cerrar y volver a donde estabas |

## Afinar la búsqueda

La sintaxis es la de fzf:

| Texto | Encuentra |
| --- | --- |
| `foto jpg` | Lo que contiene las dos cosas |
| `'foto` | El texto exacto |
| `^src` | Lo que empieza por él |
| `rs$` | Lo que acaba en él |
| `!test` | Lo que no lo contiene |

Las mayúsculas solo cuentan si las escribes.

## Límites

Se enseñan los 1000 mejores resultados. Los enlaces a directorios no se siguen, y
los `.gitignore` solo cuentan dentro de un repositorio de git.
