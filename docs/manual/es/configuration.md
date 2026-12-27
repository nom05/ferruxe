# Configuración

## El fichero

`~/.config/ferruxe/config.toml`, o donde diga `$XDG_CONFIG_HOME`. No hace falta
que exista: todo tiene un valor de fábrica. `,c` lo abre, y los cambios se aplican
al guardar, salvo `images`, que se lee al arrancar.

Si hay un error, se avisa con el número de línea y se aplica lo demás. Si no se puede
leer el fichero, ferruxe se abre con los valores de fábrica y lo avisa.

Con el fichero de `--config` es más estricto: si no existe, no se puede leer o tiene un
error de sintaxis, ferruxe [no arranca](troubleshooting.md#no-arranca-con---config).

## Aspecto

| Clave de `[ui]` | De fábrica | Valores |
| --- | --- | --- |
| `language` | `"auto"` | `"auto"`, `"es"`, `"en"`, `"fr"`, `"gl"` |
| `view` | `"miller"` | `"miller"`, `"dual"` |
| `miller` | `[2, 6, 4]` | Proporción de las tres columnas |
| `number` | `"relative"` | `"relative"`, `"absolute"`, `"none"` |
| `scrolloff` | `4` | Filas que se dejan ver por encima y por debajo del cursor |
| `theme` | `"papercolor-dark"` | El nombre de un [tema](themes.md) |
| `icons` | `"nerd"` | `"nerd"`, `"ascii"`, `"none"` |
| `columns` | todas | `"name"`, `"size"`, `"perms"`, `"mtime"` |
| `time_format` | `"%Y/%m/%d %H:%M"` | Formato de fecha de `strftime` |
| `images` | `"auto"` | `"auto"`, `"kitty"`, `"iterm2"`, `"sixel"`, `"blocks"`, `"none"` |
| `dotfiles` | sin valor | `true` o `false`. Sin ella, cada panel se recupera como se dejó |

Con `"auto"`, el idioma es el de `LC_ALL`, `LC_MESSAGES` o `LANG`, por ese orden.
Si no es uno de los cuatro, se usa el inglés.

```toml
[ui]
language = "es"
view = "dual"
columns = ["name", "size"]
dotfiles = true
```

## Comportamiento

| Clave de `[behavior]` | De fábrica | Qué es |
| --- | --- | --- |
| `trash` | `true` | Si `d` usa la papelera. Con `false`, pregunta y borra |
| `archives` | `true` | Entrar en los archivos comprimidos como si fueran carpetas |
| `undo_levels` | `100` | Cuántas operaciones se pueden deshacer |
| `timeoutlen` | `500` | Milisegundos de espera si una orden puede seguir |
| `nvim` | sin valor | Neovim, o un programa que lo lance. Si está instalado, va antes que `editor` |
| `editor` | sin valor | El editor. Sin ella, `$VISUAL`, `$EDITOR` o `vi` |
| `shell` | `false` | Si se pueden teclear [órdenes de shell](command-line.md#órdenes-de-shell) y abrir una |
| `confine` | sin valor | La carpeta de la que [no se sale](#no-salir-de-una-carpeta) |

```toml
[behavior]
nvim = "lvim"
editor = "vim"
timeoutlen = 300
```

### El editor

Con el ejemplo de arriba se abre LunarVim donde esté instalado y Vim donde no: así vale el
mismo fichero en todas tus máquinas. Lo que pongas en `nvim` debe acabar siendo Neovim y
pasarle sus argumentos, porque [`o`](multiplexer.md#el-nvim-de-al-lado) reutiliza el que ya
está abierto. Admite opciones:

```toml
[behavior]
nvim = "env NVIM_APPNAME=otro nvim"
```

- `nvim` y `lvim` se reconocen también si vienen de `editor`, `$VISUAL` o `$EDITOR`.
- Solo se pasa a `editor` si el programa no está instalado. Que termine con error no abre
  otro. Con `env`, el programa que se busca es `env`.

### No salir de una carpeta

Con `confine`, ferruxe no sale de una carpeta, el **límite**: ni para entrar, ni para
copiar, mover, renombrar, crear o borrar. Sirve contra despistes y para hacer pruebas.
**No es una medida de seguridad:** no frena a quien quiera saltárselo.

Solo vale la **ruta absoluta** de una carpeta que exista, sin `~`, variables ni `..`.
Es una protección, y conviene saber exactamente qué carpeta se ha puesto: `~` depende
de `HOME`, que cambia con `sudo`. En tu terminal, `readlink -f` escribe la ruta que hay
que copiar, con los enlaces ya seguidos:

```sh
readlink -f ~/Documentos
```

Si escribe `/home/ana/Documentos`, la línea es `confine = "/home/ana/Documentos"`, en
`[behavior]`. Se aplica al guardar y no hay `:set confine`. Con un valor incorrecto,
ferruxe [no arranca](troubleshooting.md#no-arranca-por-confine).

- **Moverse:** en el límite, `h` avisa y no se mueve. Los paneles que estaban fuera pasan
  al límite, y las pestañas se guardan ya cambiadas. Las marcas de fuera se conservan.
- **Operar:** si un solo fichero, o el destino, está fuera, no se toca ninguno.
- **Enlaces:** cuenta adónde llevan de verdad. Uno que lleva fuera se puede cortar, copiar
  y renombrar como enlace, pero no entrar en él ni abrirlo.
- **Papelera:** `d`, `p` y `u` funcionan aunque esté fuera. `:trash empty` solo vacía las
  que están dentro.

No se limita lo que hacen otros programas: `:!`, `s`, `,t`, `,T`, tus órdenes, las reglas de
apertura y de vista previa, y el editor una vez abierto. Tampoco los ficheros propios de
ferruxe, como la configuración (`,c`), ni la vista previa de un enlace, que solo lee.

Con `sudo` se puede leer otro `config.toml`, el de `root`, sin ese límite.

## Marcas

En `[marks]`, una letra y un directorio. `'h` va al de este ejemplo. Una marca
puesta con `m` tapa a la de la configuración que tenga la misma letra.

```toml
[marks]
h = "~/"
D = "~/Documentos/"
```

## Atajos

Van en `[keys.normal]` y `[keys.visual]`. Si lo de la derecha empieza por dos
puntos, es una orden. Si no, son teclas, con el significado que tienen de fábrica.

```toml
[keys.normal]
",d" = ":cd ~/Descargas"
",n" = ":mkdir<space>"
"<c-n>" = "5j"
s = "<nop>"

[keys.visual]
x = "d"
```

- `:mkdir<space>` deja la línea abierta para que sigas escribiendo.
- `<nop>` quita la tecla.
- Un atajo no puede empezar por una cifra del 1 al 9, porque sería un contador.

Los nombres de teclas son los de Vim: `<c-x>`, `<a-x>`, `<f5>`, `<cr>`, `<esc>`,
`<tab>`, `<space>`, `<up>`.

## Órdenes propias

Van en `[commands]`. Se explican en
[Línea de órdenes y macros](command-line.md#órdenes-propias).

```toml
[commands]
mkcd = "mkdir %a | cd %a"
```

## Reglas de apertura

Cada `[[open]]` dice con qué abrir unos ficheros. Se usa la primera cuyo programa
esté instalado, y `:file` enseña todas.

| Clave | Qué es |
| --- | --- |
| `match` | A qué ficheros se aplica |
| `run` | La orden, con [macros](command-line.md#macros) |
| `name` | Cómo se llama en el menú de `:file`. Es opcional |
| `background` | Con `true`, no ocupa la terminal |

```toml
[[open]]
name = "Con zathura"
match = ["*.pdf", "application/pdf"]
run = "zathura %f"
background = true

[[open]]
match = ["video/*"]
run = "mpv %f"
background = true
```

En `match`, lo que lleva una barra es un tipo MIME, como `image/*`. Lo que acaba
en barra, como `fotos/`, son directorios. Lo demás son nombres, sin distinguir
mayúsculas.

Sin regla, el texto se abre con el editor y lo demás con `xdg-open`.

## Reglas de vista previa

`[[preview]]` funciona igual: enseña lo que escriba el programa, con sus colores.
Si tarda más de tres segundos, se corta.

```toml
[[preview]]
match = ["*.pdf", "application/pdf"]
run = "pdftotext -nopgbrk %c -"

[[preview]]
match = ["*.md"]
run = "glow -s dark %c"
```

Una regla tiene preferencia sobre la vista previa propia, también en las imágenes.

## Iconos

`[[icon]]` cambia el icono de unos nombres o de un tipo de fichero. Gana la
primera regla que coincida.

| Clave | Qué es |
| --- | --- |
| `match` | Nombres. Con una barra al final, de directorios |
| `type` | En lugar de `match`: `dir`, `exe`, `reg` o `link` |
| `icon` | Un solo carácter, de una columna de ancho |

```toml
[[icon]]
match = ["Makefile", "*.mk"]
icon = "M"

[[icon]]
type = "dir"
icon = "/"
```

## Claude

| Clave de `[claude]` | De fábrica | Qué es |
| --- | --- | --- |
| `open` | sin valor | Con qué se abre [Claude Code](claude.md#dónde-se-abre) en otra ventana. Sin ella, en un recuadro de ferruxe |
| `model` | sin valor | El modelo que usa: `"haiku"`, `"sonnet"`, `"opus"` o cualquier otro que entienda Claude Code. Sin ella, ferruxe [pregunta](claude.md#el-modelo) |
| `effort` | sin valor | Cuánto piensa: `"low"`, `"medium"`, `"high"`, `"xhigh"` o `"max"`. Sin ella, se elige junto con el modelo; si hay `model`, decide Claude Code |
| `window` | `"auto"` | Dónde va el recuadro de Claude: `"auto"`, a la derecha si hay sitio de sobra; `"panel"`, a la derecha si cabe; `"float"`, flotando encima de los paneles |
| `toggle` | `"<a-c>"` | La tecla que enseña y esconde ese recuadro, desde los ficheros y desde Claude. Una sola, con `Ctrl` o `Alt`, o de función. Gana a los atajos de `[keys]` |

`open` es una orden de shell. En ella, `%s` es Claude Code con todas sus opciones, y va
suelto, una sola vez y sin comillas:

```toml
[claude]
open = "kitty %s"
```

## El estado

Las pestañas, las marcas, los registros y los historiales se guardan aparte, en
`~/.local/state/ferruxe/state.toml`, o donde diga `$XDG_STATE_HOME`. Si borras ese
fichero, ferruxe arranca de cero sin perder tu configuración.
