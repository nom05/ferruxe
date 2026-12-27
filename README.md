# ferruxe

English · [Español](README.es.md) · [Français](README.fr.md) · [Galego](README.gl.md)

A terminal file manager with the grammar of [vifm](https://vifm.info): counts,
operators, motions and registers, as in Vim. It copies fast without risking your
files, and almost everything can be undone.

![ferruxe showing a directory, its parent and the preview of a file](docs/images/miller-en.svg)

- **Vim grammar:** `3dd`, `d4j`, `"ayy`, `V`, `.`, and a window with what can follow.
- **Careful copies:** no half-written files, a queue with progress, and `u` to undo.
- **Trash** shared with the desktop, on every disk.
- **Fuzzy finder**, built in, and previews with colors and images.
- **Archives as folders**, bulk renaming in your editor and directory comparison.
- **Claude at the side,** if you ask for it: it finds files and shows them as a list. It only
  looks and points.
- **Works with tuios, zellij and tmux:** the editor opens at the side, and `:multiplexer` keeps
  ferruxe alive if the connection is lost.
- **Imports your `vifmrc`** without running it.
- In English, Spanish, French and Galician.

## Installation

You need Linux. Download the [binary](https://github.com/nom05/ferruxe/releases) for
x86_64 or ARM64, or build it with [Rust](https://rustup.rs) 1.97 or later:

```sh
cargo install --git https://github.com/nom05/ferruxe --locked
```

The icons need a [Nerd Font](https://www.nerdfonts.com). Without one, put this in
`~/.config/ferruxe/config.toml`:

```toml
[ui]
icons = "ascii"
```

## First steps

| Keys | Action |
| --- | --- |
| `j` `k` `h` `l` | Move, go to the parent directory, enter or open |
| `yy` `dd` `p` | Copy, cut, paste |
| `V` `t` | Select several, mark one |
| `u` | Undo |
| `/` | Find in the whole tree |
| `<tab>` `M` | Change pane, two-pane view |
| `:help` | List of commands |
| `ZZ` | Quit |

If you come from vifm, `ferruxe import-vifmrc` translates your configuration.

## The `fe` function

It opens ferruxe and, when you quit, leaves your shell in the last directory. For
bash and zsh; the [manual](docs/manual/en/install.md#the-fe-function) has the one for
fish.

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

## Documentation

- [Manual in English](docs/manual/en/README.md)
- [Manual in Spanish](docs/manual/es/README.md)

The French translation has not been reviewed by a native speaker yet. Corrections to
[`locales/fr.ftl`](locales/fr.ftl) are welcome.

## License

[MIT](LICENSE).
