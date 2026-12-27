# Coming from vifm

## Translating the vifmrc

```sh
ferruxe import-vifmrc            # shows the result and a report
ferruxe import-vifmrc --write    # saves it
```

It reads `~/.config/vifm/vifmrc`, or the path you give, and **runs nothing in it**.
With `--write`, if you already have a `config.toml`, it asks before replacing it.

## What is translated

- The options that have an equivalent.
- `mark`, `command`, `nnoremap` and `vnoremap`.
- `filetype`, `filextype` and `fileviewer`.
- `set classify`, as icons.

A binding that already does the same in ferruxe is not repeated.

## Read the report

It says, with its line number, what was not translated and why. Look above all at
the `fileviewer` lines: if you had one for images or for every file, it hides the
preview of ferruxe. Delete it from `config.toml` if you prefer the built-in one.

Of the `if` blocks, only what can be known without running anything is evaluated.
The rest goes to the report.

## Differences

| In ferruxe | In vifm |
| --- | --- |
| `/` is the fuzzy finder; `:search` searches the list | `/` searches the list |
| `<c-u>` swaps the panes | Goes up half a page |
| `:!`, `s`, `,t` and `,T` are off by default: [`shell = true`](command-line.md#shell-commands) | On |
| `:!` always uses `/bin/sh` | Uses your shell |
| Macros need no quotes, and some are refused | Pastes them into the command |
| `<cr>` enters archives | Depends on your rules |
| `%m` shows a window | A menu |
| You can go back to a [list](lists.md) (`%u`) with `<c-o>` | It is lost when you leave it |
| There is no `:mount`, plugins or `vifmrc` | Yes |
