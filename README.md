# ferruxe

Gestor de ficheros para la terminal con la gramática de vifm. En construcción:
la fase 1 permite moverse, ver y editar; copiar, mover y borrar llegan en la 2.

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

## Configuración

`~/.config/ferruxe/config.toml`; no hace falta que exista. Se aplica al
guardar. Las opciones están en la sección 9 de `docs/SPEC.md`, y los colores en
`themes/papercolor-dark.toml`, que puedes copiar a
`~/.config/ferruxe/themes/<nombre>.toml`.
