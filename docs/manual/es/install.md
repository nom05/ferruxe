# Instalación

## Qué necesitas

- Linux.
- Para compilarlo, Rust 1.97 o posterior, con `cargo`. Se instala desde
  [rustup.rs](https://rustup.rs).
- Una terminal con colores. Mejor con color verdadero.
- Una fuente [Nerd Font](https://www.nerdfonts.com) para los iconos. Sin ella,
  usa los iconos de texto que se explican abajo.

## Binarios

Cada [release](https://github.com/nom05/ferruxe/releases) tiene uno para x86_64 y otro
para ARM64 (`aarch64`). Son estáticos: funcionan en cualquier distribución.
Descarga el tuyo y `SHA256SUMS`, y en ese directorio:

```sh
sha256sum -c --ignore-missing SHA256SUMS
tar xf ferruxe-*-linux-musl.tar.gz
install -Dm755 ferruxe-*-linux-musl/ferruxe ~/.local/bin/ferruxe
```

`~/.local/bin` tiene que estar en tu `PATH`. Las licencias de lo que incluye el
binario van a su lado, en `THIRD-PARTY.txt` y `RUST-LIBRARY.html`.

## Desde GitHub

```sh
cargo install --git https://github.com/nom05/ferruxe --locked
```

Deja el programa en `~/.cargo/bin/ferruxe`. Ese directorio tiene que estar en tu
`PATH`. La misma orden lo actualiza, y `cargo uninstall ferruxe` lo quita.

## Desde una copia del código

```sh
git clone https://github.com/nom05/ferruxe
cd ferruxe
cargo install --path . --locked
```

## Sin Nerd Font

Si los iconos se ven como cuadrados, crea `~/.config/ferruxe/config.toml`:

```toml
[ui]
icons = "ascii"   # o "none"
```

## La función `fe`

Un programa no puede cambiar el directorio del shell que lo lanzó. Esta función
abre ferruxe y, al salir, te deja en el último directorio. Puedes darle otro
nombre.

En bash (`~/.bashrc`) y zsh (`~/.zshrc`):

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

En fish (`~/.config/fish/functions/fe.fish`):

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

## Opciones de arranque

| Opción | Qué hace |
| --- | --- |
| `ferruxe [directorio] [directorio2]` | Abre uno o dos directorios. Sin ninguno, recupera la sesión anterior |
| `--config` | Usa otro `config.toml`. Si no se puede usar, ferruxe [no arranca](troubleshooting.md#no-arranca-con---config) |
| `--cwd-file` | Al salir, escribe en ese fichero el directorio final |
| `--choose-file` | Abrir un fichero escribe ahí su ruta y sale. Sirve para elegir ficheros desde otro programa |
| `-h`, `--help` | Enseña la ayuda |
| `-V`, `--version` | Enseña la versión |
| `ferruxe import-vifmrc` | [Traduce un vifmrc](from-vifm.md). Admite `--write` y `--config` |
| `ferruxe mcp` | Conecta [Claude Code](claude.md) con un ferruxe que escuche. Admite `--socket`. Para abrir un directorio que se llame así, `ferruxe ./mcp` |
