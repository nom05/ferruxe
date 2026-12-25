# Configuration

## The file

`~/.config/ferruxe/config.toml`, or wherever `$XDG_CONFIG_HOME` says. It does not
have to exist: everything has a default. `,c` opens it, and changes apply when you
save, except `images`, which is read at startup.

If there is a mistake, you are told the line number and the rest still applies.

## Appearance

| Key of `[ui]` | Default | Values |
| --- | --- | --- |
| `language` | `"auto"` | `"auto"`, `"es"`, `"en"`, `"fr"`, `"gl"` |
| `view` | `"miller"` | `"miller"`, `"dual"` |
| `miller` | `[2, 6, 4]` | Proportions of the three columns |
| `number` | `"relative"` | `"relative"`, `"absolute"`, `"none"` |
| `scrolloff` | `4` | Rows kept visible above and below the cursor |
| `theme` | `"papercolor-dark"` | The name of a [theme](themes.md) |
| `icons` | `"nerd"` | `"nerd"`, `"ascii"`, `"none"` |
| `columns` | all | `"name"`, `"size"`, `"perms"`, `"mtime"` |
| `time_format` | `"%Y/%m/%d %H:%M"` | Date format of `strftime` |
| `images` | `"auto"` | `"auto"`, `"kitty"`, `"iterm2"`, `"sixel"`, `"blocks"`, `"none"` |
| `dotfiles` | not set | `true` or `false`. Without it, each pane comes back as you left it |

With `"auto"`, the language is that of `LC_ALL`, `LC_MESSAGES` or `LANG`, in that
order. If it is not one of the four, English is used.

```toml
[ui]
language = "en"
view = "dual"
columns = ["name", "size"]
dotfiles = true
```

## Behavior

| Key of `[behavior]` | Default | What it is |
| --- | --- | --- |
| `trash` | `true` | Whether `d` uses the trash. With `false`, it asks and deletes |
| `archives` | `true` | Enter archives as if they were folders |
| `undo_levels` | `100` | How many operations can be undone |
| `timeoutlen` | `500` | Milliseconds to wait if a command can go on |
| `editor` | not set | The editor. Without it, `$VISUAL`, `$EDITOR` or `vi` |
| `shell` | `false` | Whether [shell commands](command-line.md#shell-commands) can be typed and a shell opened |

```toml
[behavior]
editor = "nvim"
timeoutlen = 300
```

## Marks

In `[marks]`, a letter and a directory. `'h` goes to the one in this example. A
mark set with `m` hides the one in the configuration with the same letter.

```toml
[marks]
h = "~/"
D = "~/Documents/"
```

## Key bindings

They go in `[keys.normal]` and `[keys.visual]`. If the right side begins with a
colon, it is a command. If not, it is keys, with their default meaning.

```toml
[keys.normal]
",d" = ":cd ~/Downloads"
",n" = ":mkdir<space>"
"<c-n>" = "5j"
s = "<nop>"

[keys.visual]
x = "d"
```

- `:mkdir<space>` leaves the line open for you to go on typing.
- `<nop>` disables the key.
- A binding cannot begin with a digit from 1 to 9, because it would be a count.

Key names are those of Vim: `<c-x>`, `<a-x>`, `<f5>`, `<cr>`, `<esc>`, `<tab>`,
`<space>`, `<up>`.

## Your own commands

They go in `[commands]`. They are explained in
[Command line and macros](command-line.md#your-own-commands).

```toml
[commands]
mkcd = "mkdir %a | cd %a"
```

## Opening rules

Each `[[open]]` says what to open some files with. The first one whose program is
installed is used, and `:file` shows them all.

| Key | What it is |
| --- | --- |
| `match` | Which files it applies to |
| `run` | The command, with [macros](command-line.md#macros) |
| `name` | What it is called in the menu of `:file`. Optional |
| `background` | With `true`, it does not take the terminal |

```toml
[[open]]
name = "With zathura"
match = ["*.pdf", "application/pdf"]
run = "zathura %f"
background = true

[[open]]
match = ["video/*"]
run = "mpv %f"
background = true
```

In `match`, anything with a slash is a MIME type, such as `image/*`. Anything that
ends in a slash, such as `photos/`, is a directory. The rest are names, ignoring
case.

Without a rule, text opens in the editor and the rest with `xdg-open`.

## Preview rules

`[[preview]]` works the same way: it shows what the program prints, with its
colors. If it takes more than three seconds, it is stopped.

```toml
[[preview]]
match = ["*.pdf", "application/pdf"]
run = "pdftotext -nopgbrk %c -"

[[preview]]
match = ["*.md"]
run = "glow -s dark %c"
```

A rule comes before the built-in preview, for images too.

## Icons

`[[icon]]` changes the icon of some names or of a kind of file. The first rule that
matches wins.

| Key | What it is |
| --- | --- |
| `match` | Names. With a slash at the end, of directories |
| `type` | Instead of `match`: `dir`, `exe`, `reg` or `link` |
| `icon` | A single character, one column wide |

```toml
[[icon]]
match = ["Makefile", "*.mk"]
icon = "M"

[[icon]]
type = "dir"
icon = "/"
```

## The state

Tabs, marks, registers and histories are kept apart, in
`~/.local/state/ferruxe/state.toml`, or wherever `$XDG_STATE_HOME` says. If you
delete that file, ferruxe starts afresh without losing your configuration.
