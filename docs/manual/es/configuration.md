# Configuración

## El fichero

`~/.config/ferruxe/config.toml`, o donde diga `$XDG_CONFIG_HOME`. No hace falta
que exista: todo tiene un valor de fábrica. `,c` lo abre, y los cambios se aplican
al guardar, salvo `images`, que se lee al arrancar.

Si hay un error, se avisa con el número de línea y se aplica lo demás.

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
| `editor` | sin valor | El editor. Sin ella, `$VISUAL`, `$EDITOR` o `vi` |
| `shell` | `false` | Si se pueden teclear [órdenes de shell](command-line.md#órdenes-de-shell) y abrir una |

```toml
[behavior]
editor = "nvim"
timeoutlen = 300
```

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

## El estado

Las pestañas, las marcas, los registros y los historiales se guardan aparte, en
`~/.local/state/ferruxe/state.toml`, o donde diga `$XDG_STATE_HOME`. Si borras ese
fichero, ferruxe arranca de cero sin perder tu configuración.
