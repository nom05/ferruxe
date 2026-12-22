# Conflictos

## La pregunta

Si en el destino ya hay algo con ese nombre, ferruxe pregunta qué hacer y sigue
mientras tanto con lo demás. La ventana compara tamaño y fecha de los dos
ficheros y dice cuál es más nuevo.

## Las teclas

Cambian con el idioma del programa. La ventana siempre las enseña.

| Opción | Español | Inglés | Francés | Galego |
| --- | --- | --- | --- | --- |
| Sobrescribir | `s` | `o` | `e` | `s` |
| Saltar | `t` | `s` | `i` | `o` |
| Renombrar el nuevo | `r` | `r` | `r` | `r` |
| Quedarse con el más reciente | `m` | `n` | `p` | `m` |
| Fusionar directorios | `f` | `m` | `f` | `f` |
| Comparar los ficheros | `c` | `c` | `c` | `c` |

En mayúscula, la respuesta vale para todos los conflictos de esa operación.

Cuidado si cambias de idioma: `s` sobrescribe en español y salta en inglés. Lo
sobrescrito va a la papelera, así que `u` lo recupera.

## Decidir más tarde

`<esc>` deja el conflicto pendiente. Vuelve a él con `<c-w>j` y `<cr>`.

## Confirmaciones

Las preguntas de sí o no se aceptan con `s` en español y galego, `y` en inglés y
`o` en francés. `y` vale en todos los idiomas. Cualquier otra tecla es que no.
