# ferruxe

Gestor de ficheros para la terminal con la gramática de vifm: moverse, copiar,
mover, renombrar, borrar a la papelera y deshacer, línea de órdenes, buscador
difuso, reglas de apertura y vista previa (también de imágenes), importador de
`vifmrc`, renombrado en bloque, archivos comprimidos como carpetas y comparación
de directorios. Solo Linux.

```sh
cargo build --release      # deja el binario en target/release/ferruxe
ferruxe [dir] [dir2]       # sin directorios recupera la sesión anterior
```

## El comando `fe`

`fe` abre ferruxe y, al salir, deja el shell en el último directorio. Es una
función y no un programa, así que puedes ponerle otro nombre.

bash (`~/.bashrc`) y zsh (`~/.zshrc`):

```sh
fe() {
    local file dir code
    file=$(mktemp) || return
    command ferruxe --cwd-file "$file" "$@"
    code=$?
    dir=$(cat "$file"; printf x)
    dir=${dir%x}
    command rm -f -- "$file"
    if [ -n "$dir" ] && [ "$dir" != "$PWD" ]; then
        cd -- "$dir" || return
    fi
    return "$code"
}
```

fish (`~/.config/fish/functions/fe.fish`):

```fish
function fe
    set -l file (mktemp); or return
    command ferruxe --cwd-file $file $argv
    set -l code $status
    set -l dir (cat $file | string collect --no-trim-newlines)
    command rm -f -- $file
    if test -n "$dir"; and test "$dir" != "$PWD"
        cd -- $dir
    end
    return $code
end
```

## Venir de vifm

```sh
ferruxe import-vifmrc            # enseña el config.toml y el informe
ferruxe import-vifmrc --write    # lo guarda; pregunta si ya hay uno
```

Lee `~/.config/vifm/vifmrc` (o la ruta que le des) y **no ejecuta nada de él**.
El informe dice, con su número de línea, lo que no se ha traducido y por qué.
Léelo: si tenías `fileviewer` para imágenes o para todos los ficheros, tapan la
vista previa propia.

## Órdenes y buscador

`:` abre la línea de órdenes, con historial y `<tab>`: `:mkdir`, `:touch`,
`:sort`, `:set`, `:!orden %f`, `:!!orden` (espera una tecla), `:file`, `:empty`
(vacía la papelera, con confirmación)… `:mkcd` se define así:

```toml
[commands]
mkcd = "mkdir %a | cd %a"
```

`/` busca en el árbol desde el directorio actual. `Intro` va al fichero,
`Ctrl-v` además lo marca, `Ctrl-q` deja los resultados como lista, `Ctrl-h`
enseña ocultos e ignorados por git.

## Renombrar en bloque

Con varios ficheros seleccionados o marcados, `cw` abre el editor con un nombre
por línea; `cW` los enseña sin extensión. `:rename` hace lo mismo (también con
uno solo) y `:%rename` con todos. Se pueden intercambiar nombres. Nunca se pisa
un fichero: si la lista tiene un fallo no se toca nada y se ofrece volver a
editarla. Salir del editor con error (`:cq`) cancela, y `u` deshace.

## Archivos comprimidos

`Intro` o `l` sobre un `zip` (también `jar`, `war`, `ear`) o un `tar` (`gz`,
`bz2`, `xz`, `zst`) entra en él como en una carpeta, de solo lectura. `yy` y `p`,
o `F5`, copian hacia fuera. Abrir un fichero abre una copia temporal: **lo que
cambies en ella no vuelve al archivo**. Para volver a usar tus reglas `[[open]]`
(que siguen en `:file`):

```toml
[behavior]
archives = false
```

## Comparar directorios

`:compare` compara por contenido el directorio de un panel con el del otro y
lista lo que sobra, falta o difiere; `Intro` va al fichero. `:compare!` además
lo marca en los dos paneles (`Esc` quita las marcas).

## Ficheros ocultos

`za` los muestra u oculta en el panel activo, igual que `:set dotfiles`,
`:set nodotfiles` y `:set dotfiles!`. Para fijar cómo se arranca:

```toml
[ui]
dotfiles = true
```

Sin esa línea, cada panel se recupera como se dejó.

## Apertura y vista previa

```toml
[[open]]
name = "Con zathura"          # lo que enseña :file
match = ["*.pdf", "application/pdf"]
run = "zathura %f"
background = true

[[preview]]
match = ["*.pdf", "application/pdf"]
run = "pdftotext -nopgbrk %c -"
```

Se usa la primera regla cuyo programa esté instalado. Sin regla, el texto va al
editor y lo demás a `xdg-open`. `gb` abre en segundo plano.

Las imágenes se dibujan con gráficos de kitty (kitty, Ghostty), iTerm2 o sixel
según el terminal, y con medios bloques en los demás; `[ui] images` lo fuerza.

## Configuración

`~/.config/ferruxe/config.toml`; no hace falta que exista. Se aplica al
guardar. Las opciones están en la sección 9 de `docs/SPEC.md`, y los colores en
`themes/papercolor-dark.toml`, que puedes copiar a
`~/.config/ferruxe/themes/<nombre>.toml`.
