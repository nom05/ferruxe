# Installation

## What you need

- Linux.
- Rust 1.97 or later, with `cargo`. Get it from [rustup.rs](https://rustup.rs).
- A terminal with colors. True color is better.
- A [Nerd Font](https://www.nerdfonts.com) for the icons. Without one, use the
  text icons explained below.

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
| `--config` | Uses another `config.toml` |
| `--cwd-file` | On exit, writes the last directory to that file |
| `--choose-file` | Opening a file writes its path there and quits. Lets another program use ferruxe to pick files |
| `-h`, `--help` | Shows the help |
| `-V`, `--version` | Shows the version |
| `ferruxe import-vifmrc` | [Translates a vifmrc](from-vifm.md). Takes `--write` and `--config` |
