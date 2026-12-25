# Installation

## What you need

- Linux.
- To build it, Rust 1.97 or later, with `cargo`. Get it from
  [rustup.rs](https://rustup.rs).
- A terminal with colors. True color is better.
- A [Nerd Font](https://www.nerdfonts.com) for the icons. Without one, use the
  text icons explained below.

## Binaries

Each [release](https://github.com/nom05/ferruxe/releases) has one for x86_64 and one
for ARM64 (`aarch64`). They are static: they work on any distribution. Download
yours and `SHA256SUMS`, and in that directory:

```sh
sha256sum -c --ignore-missing SHA256SUMS
tar xf ferruxe-*-linux-musl.tar.gz
install -Dm755 ferruxe-*-linux-musl/ferruxe ~/.local/bin/ferruxe
```

`~/.local/bin` must be in your `PATH`. The licenses of what the binary includes
come next to it, in `THIRD-PARTY.txt` and `RUST-LIBRARY.html`.

## From GitHub

```sh
cargo install --git https://github.com/nom05/ferruxe --locked
```

This leaves the program in `~/.cargo/bin/ferruxe`. That directory must be in your
`PATH`. The same command updates it, and `cargo uninstall ferruxe` removes it.

## From a copy of the source

```sh
git clone https://github.com/nom05/ferruxe
cd ferruxe
cargo install --path . --locked
```

## Without a Nerd Font

If the icons look like boxes, create `~/.config/ferruxe/config.toml`:

```toml
[ui]
icons = "ascii"   # or "none"
```

## The `fe` function

A program cannot change the directory of the shell that started it. This function
opens ferruxe and, when you quit, leaves you in the last directory. You can give
it another name.

In bash (`~/.bashrc`) and zsh (`~/.zshrc`):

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

In fish (`~/.config/fish/functions/fe.fish`):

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

## Command-line options

| Option | What it does |
| --- | --- |
| `ferruxe [directory] [directory2]` | Opens one or two directories. With none, it goes back to the previous session |
| `--config` | Uses another `config.toml`. If it cannot be used, ferruxe [does not start](troubleshooting.md#it-does-not-start-with---config) |
| `--cwd-file` | On exit, writes the last directory to that file |
| `--choose-file` | Opening a file writes its path there and quits. Lets another program use ferruxe to pick files |
| `-h`, `--help` | Shows the help |
| `-V`, `--version` | Shows the version |
| `ferruxe import-vifmrc` | [Translates a vifmrc](from-vifm.md). Takes `--write` and `--config` |
| `ferruxe mcp` | Connects [Claude Code](claude.md) with a ferruxe that is listening. Takes `--socket`. To open a directory with that name, `ferruxe ./mcp` |
