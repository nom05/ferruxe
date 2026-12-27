# Línea de órdenes y macros

## Escribir una orden

`:` abre la línea. `<tab>` completa órdenes, opciones y rutas; `<up>` y `<down>`
recorren el historial, que se guarda entre sesiones. Las órdenes se pueden
abreviar (`:ren` es `:rename`) y encadenar con una barra: `:mkdir a | cd a`. Si
una falla, las siguientes no se ejecutan.

## Rangos

Delante de una orden se puede decir sobre qué ficheros actúa:

| Rango | Ficheros |
| --- | --- |
| `:3,7delete` | Del tercero al séptimo |
| `:.,$copy` | Del actual al último |
| `:%rename` | Todos |
| `:.,+2move` | El actual y los dos siguientes |
| `:'a,.select` | De la marca a al actual |
| `:12` | Lleva el cursor al duodécimo |

Desde el modo Visual, `:` escribe el rango de la selección. Sin rango, las órdenes
actúan sobre lo marcado o, si no hay nada, sobre el fichero actual.

## Órdenes de ficheros

| Orden | Qué hace |
| --- | --- |
| `:copy` | Copia al directorio que digas o, sin él, al otro panel |
| `:move` | Lo mismo, moviendo |
| `:delete` | Envía a la papelera. Con `!` borra para siempre, y pregunta |
| `:rename` | Con un nombre, renombra. Sin él, abre el editor |
| `:mkdir` | Crea directorios. Con `-p`, también los que falten por el camino |
| `:touch` | Crea ficheros vacíos |
| `:chmod` | Cambia permisos: `:chmod 755`, `:chmod u+x,go-w` |
| `:edit` | Abre en el editor |
| `:file` | Elige con qué programa abrir |
| `:trash` | Va a la papelera. `:trash empty` la vacía |
| `:empty` | Vacía la papelera |
| `:compare` | [Compara los dos paneles](compare.md) y abre sus diferencias. Con `!` las marca |

## Órdenes de la lista

| Orden | Qué hace |
| --- | --- |
| `:cd` | Cambia de directorio. Sin nada, al personal; con `-`, al anterior |
| `:pwd` | Enseña el directorio |
| `:back`, `:forward` | Atrás y adelante en el historial |
| `:sort` | Ordena por `name`, `iname` (sin distinguir mayúsculas), `ext`, `size` o `mtime` y, en una [lista](lists.md), `original`. Con `-` delante, al revés |
| `:filter` | Oculta lo que coincide con una expresión regular. Con `!`, deja solo eso |
| `:search` | Busca en la lista. `n` y `N` repiten |
| `:select`, `:unselect` | Marca o desmarca lo que coincide |
| `:mark`, `:marks` | Pone una marca, `:mark a ~/tmp`, o las lista |
| `:registers` | Lista los registros |

## Órdenes del programa

| Orden | Qué hace |
| --- | --- |
| `:claude` | [Abre Claude Code al lado](claude.md), que ve el panel. Admite `curso`, `on` y `off` |
| `:multiplexer` | [Pasa a tuios, zellij o tmux](multiplexer.md) con todo lo que tienes. Admite el nombre de uno |
| `:sync` | Lleva al otro panel este directorio, o el que digas |
| `:focus` | Cambia de panel: `other`, `left` o `right` |
| `:view` | Muestra u oculta la vista previa |
| `:tabnew`, `:tabclose` | Abre o cierra una pestaña |
| `:shell` | Abre un shell. Solo con [`shell = true`](#órdenes-de-shell) |
| `:jobs` | Va al panel de operaciones |
| `:undolist` | Lista lo que se puede deshacer |
| `:messages` | Lista los avisos de esta sesión |
| `:set` | Cambia una opción hasta salir |
| `:reload` | Relee la lista y la configuración |
| `:help` | Lista las órdenes, también las tuyas |
| `:q` | Cierra la pestaña o, si es la última, sale |
| `:qa` | Sale. Con `!`, sin guardar la sesión |
| `:wq`, `:x` | Sale guardando la sesión |

`:set` admite `wrap`, `dotfiles` y `millerview`, con `no` delante para quitarlos;
y `scrolloff=4`, `timeoutlen=500` y `undolevels=100`. `:set wrap!` y
`:set dotfiles!` alternan.

## Órdenes de shell

Vienen desactivadas, para que no se ejecute nada por un error al teclear. Para
usarlas, ponlo en la [configuración](configuration.md#comportamiento) (`,c` la
abre). Se aplica al guardar y no hay `:set shell`:

```toml
[behavior]
shell = true
```

Con `shell = true`:

- `:!orden` la ejecuta en la terminal. Si falla, espera una tecla.
- `:!!orden` espera siempre una tecla al acabar.
- `:!orden &` la lanza en segundo plano.

Se usa `/bin/sh`, así que tus alias no están disponibles.

Sin activarlas, lo que tecleas nunca llega a un shell como código: se rechazan
`:!`, también desde el historial o tras un atajo que deja la línea abierta, y
`s`, `:shell`, `,t` y `,T`. Siguen funcionando lo que dejaste escrito en la
configuración (tus órdenes, los atajos con la orden completa y las reglas de
apertura y de vista previa), el editor, el paginador y el renombrado en bloque.

Esto evita ejecutar algo por accidente, pero no protege de quien ya esté sentado
en tu sesión: un editor como `nvim` tiene su propio `:!`, y las órdenes escritas
en la configuración se ejecutan.

## Macros

Se cambian por nombres de ficheros:

| Macro | Significado |
| --- | --- |
| `%c`, `%C` | Fichero bajo el cursor, en este panel y en el otro |
| `%f`, `%F` | Ficheros seleccionados, en este panel y en el otro |
| `%d`, `%D` | Directorio de este panel y del otro |
| `%a` | Lo que se escriba tras una orden propia |
| `%m` | Enseña la salida en una ventana |
| `%u` | Abre los ficheros de la salida como una [lista](lists.md) |
| `%i` | Ignora la salida |
| `%%` | Un signo de porcentaje |

Detrás de las macros de ficheros se pueden poner modificadores:

| Modificador | Con `fotos/a.tar.gz` |
| --- | --- |
| `:p` | La ruta completa |
| `:h` | `fotos` |
| `:t` | `a.tar.gz` |
| `:r` | `fotos/a.tar` |
| `:e` | `gz` |

Por ejemplo, `:!tar -cf %c:t.tar %f` empaqueta lo seleccionado.

## Nombres peligrosos

Un fichero puede llamarse `; rm -rf ~`. Para ferruxe es solo un nombre: no lo
escribe en la orden, sino que lo pasa aparte, en una variable. No pongas comillas
alrededor de las macros: no hacen falta.

Donde un nombre podría acabar ejecutándose, la macro se rechaza y se dice por qué:
junto a `eval`, con `ssh`, `su`, `watch`, `parallel`, `tmux` o `trap`, como
programa de `sh -c`, o en una tubería hacia un intérprete. También se rechaza
`sh $x %c`, porque `$x` podría ser `-c`: escribe `sh "$x" %c`.

Queda fuera de esta protección el programa que trate sus argumentos como código,
como `awk`, `sed 's/x/%c/'`, `make` o un guion tuyo. Vale también para lo que
teclees con `shell = false`.

## Órdenes propias

Se definen en la [configuración](configuration.md#órdenes-propias):

```toml
[commands]
mkcd = "mkdir %a | cd %a"
paquete = "tar -caf %a %f"
```

Si la definición empieza por una orden de ferruxe, como `mkdir`, es de ferruxe. Si
no, es de shell.

Sin [`shell = true`](#órdenes-de-shell), lo que teclees tras una orden propia son
datos: `:paquete x.tar y; otra` no ejecuta `otra`. Se separa en palabras, con
comillas si una lleva espacios, y ninguna puede ser una opción: como los nombres
de `%f`, `-v` llega como `./-v`, así que las opciones van en la definición.
Tampoco se admite `%a` donde acabaría siendo código, y el aviso lo dice: como
programa (`"!%a"`, `"!sudo %a"`) o pegado a `-` o `+` en un shell o un editor,
como en `vim "+grep %a"`. Esas órdenes necesitan `shell = true`.
