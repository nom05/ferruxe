# Gramática y teclas

## Cómo se forma una orden

Como en Vim, una orden se compone de piezas:

```
["registro] [contador] operador [contador] movimiento
["registro] [contador] operador repetido
[contador] movimiento
```

- `d4j` corta el fichero actual y los cuatro de debajo.
- `3dd` corta tres. `dG` corta hasta el final.
- `2d3j` multiplica los contadores: es `d6j`.
- `"ayy` copia al registro `a`. `"Ayy` añade a él. `"ap` pega lo que tenga.
- `<esc>` cancela lo que lleves escrito.

Un movimiento que se pasa del límite se queda en el primero o el último.

Si lo que has escrito es una orden completa y también el principio de otra, se
espera medio segundo a que sigas. Ese tiempo es [`timeoutlen`](configuration.md).

## Movimientos

Admiten contador y sirven tras un operador, salvo `f`, `F` y `'`.

| Teclas | Acción |
| --- | --- |
| `j`, `<down>` | Bajar |
| `k`, `<up>` | Subir |
| `gg`, `<home>` | Principio. `12gg` va al duodécimo |
| `G`, `<end>` | Final. `12G` va al duodécimo |
| `<c-d>` | Media página abajo |
| `<c-f>`, `<pagedown>` | Página abajo |
| `<c-b>`, `<pageup>` | Página arriba |
| `f`, `F` | Siguiente o anterior que empieza por la letra que escribas |
| `;`, `,` | Repetir el último `f` o `F`, en su sentido o en el contrario |
| `n`, `N` | Siguiente o anterior coincidencia de `:search` |
| `'` | Ir a la marca que escribas |

## Directorios e historial

| Teclas | Acción |
| --- | --- |
| `h`, `<left>` | Subir de directorio. `3h` sube tres |
| `gh` | Subir de directorio o, en una [lista](lists.md), salir de ella |
| `gf` | En una lista, ir al directorio del fichero |
| `l`, `<right>`, `<cr>` | Entrar en el directorio o abrir el fichero |
| `m` | Poner una marca con la letra que escribas |
| `<c-o>`, `<c-i>` | Atrás y adelante en el historial, que incluye las listas |
| `gb` | Abrir en segundo plano |
| `ga` | Medir lo que ocupa el directorio |
| `zt`, `zz`, `zb` | Dejar el cursor arriba, en medio o abajo de la pantalla |

Muchas terminales no distinguen `<c-i>` de `<tab>`. En ellas usa `:forward`.

## Ficheros

| Teclas | Acción |
| --- | --- |
| `d` | Cortar: a la papelera y al registro |
| `y` | Copiar al registro |
| `D` | Borrar para siempre. Pide confirmación |
| `p` | Pegar: copia lo copiado y devuelve lo cortado |
| `P` | Mover aquí lo que haya en el registro |
| `al`, `rl` | Pegar como enlace absoluto o relativo |
| `u`, `<c-r>` | Deshacer y rehacer |
| `.` | Repetir la última operación |
| `yf`, `yd` | Copiar al portapapeles la ruta del fichero o la del directorio |

## Selección y modo Visual

| Teclas | Acción |
| --- | --- |
| `v`, `V` | Empezar o acabar una selección |
| `gv` | Repetir la última selección |
| `t` | Marcar o desmarcar el fichero |

En modo Visual los movimientos amplían la selección, y `d`, `y`, `D` y `cw`
actúan sobre ella. Si hay ficheros marcados con `t`, `dd`, `yy`, `DD` y las
órdenes de `:` actúan sobre ellos.

## Renombrar

| Teclas | Acción |
| --- | --- |
| `cw`, `A` | Renombrar con el cursor al final |
| `I` | Renombrar con el cursor al principio |
| `cc` | Renombrar empezando de cero |
| `cW` | Renombrar sin tocar la extensión |

Con varios ficheros seleccionados o marcados se abre tu editor. Se explica en
[Copiar, mover y renombrar](operations.md#renombrar-en-bloque).

## Lista y búsqueda

| Teclas | Acción |
| --- | --- |
| `/` | [Buscador difuso](finder.md) |
| `=` | Filtrar la lista mientras escribes. `<cr>` conserva el filtro y `<esc>` lo quita |
| `za` | Mostrar u ocultar los ficheros ocultos |
| `zd` | Quitar ficheros de una [lista](lists.md) sin tocarlos |
| `S` | Menú de orden |
| `:` | [Línea de órdenes](command-line.md) |

## Paneles y pestañas

| Teclas | Acción |
| --- | --- |
| `<tab>`, `<space>`, `<c-w>w` | Cambiar de panel |
| `<c-w>h`, `<c-w>l` | Ir al panel izquierdo o al derecho |
| `<c-w>j` | Ir al panel de operaciones |
| `<c-w>b`, `<c-w>f` | Ir al [recuadro de Claude](claude.md); ponerlo fijo o flotante |
| `<c-w>x`, `<c-u>` | Intercambiar los paneles |
| `<c-w>o`, `<c-w>v` | Un solo panel o dos |
| `-`, `_` | Mover el separador a la izquierda o a la derecha |
| `M`, `,M` | Vista de dos paneles o vista Miller |
| `w` | Mostrar u ocultar la vista previa |
| `,w` | Ajustar o no las líneas largas de la vista previa |
| `<a-i>` | Llevar este directorio al otro panel |
| `<a-o>` | Abrir lo que hay bajo el cursor en el otro panel |
| `,o` | Lo mismo, y pasar a él |
| `T`, `Q` | Abrir y cerrar pestaña |
| `H`, `L` | Pestaña anterior y siguiente |

## Programas y sesión

| Teclas | Acción |
| --- | --- |
| `<f3>`, `<f4>` | Ver y editar |
| `o`, `O` | Editar [al lado](multiplexer.md) o en una pestaña de tu multiplexor los mismos ficheros que copiaría `yy`. Fuera de un multiplexor, a pantalla completa |
| `<f5>`, `<f6>` | Copiar o mover al otro panel |
| `<f7>` | Crear un directorio |
| `<f8>` | Enviar a la papelera |
| `s` | Shell en este directorio. Solo con [`shell = true`](command-line.md#órdenes-de-shell) |
| `,t` | Shell al lado, en este directorio. Fuera de un multiplexor, terminal nueva: usa la variable `$TERMINAL`. Solo con [`shell = true`](command-line.md#órdenes-de-shell) |
| `,T` | Lo mismo en una pestaña del multiplexor |
| `,c` | Editar la configuración |
| `<c-z>` | Suspender |
| `ZZ`, `ZQ` | Salir guardando la sesión o sin guardarla |
