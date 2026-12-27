# Configuration

## The file

`~/.config/ferruxe/config.toml`, or wherever `$XDG_CONFIG_HOME` says. It does not
have to exist: everything has a default. `,c` opens it, and changes apply when you
save, except `images`, which is read at startup.

If there is a mistake, you are told the line number and the rest still applies. If the
file cannot be read, ferruxe opens with the defaults and warns you.

It is stricter with the file of `--config`: if it does not exist, cannot be read or has a
syntax error, ferruxe [does not start](troubleshooting.md#it-does-not-start-with---config).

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
| `nvim` | not set | Neovim, or a program that launches it. If it is installed, it goes before `editor` |
| `editor` | not set | The editor. Without it, `$VISUAL`, `$EDITOR` or `vi` |
| `shell` | `false` | Whether [shell commands](command-line.md#shell-commands) can be typed and a shell opened |
| `confine` | not set | The folder that ferruxe [does not leave](#staying-in-one-folder) |

```toml
[behavior]
nvim = "lvim"
editor = "vim"
timeoutlen = 300
```

### The editor

With the example above, LunarVim opens where it is installed and Vim where it is not: the
same file is good for all your machines. What you put in `nvim` has to end up being Neovim
and give it its arguments, because [`o`](multiplexer.md#the-nvim-at-the-side) uses again the
one that is already open. It takes options:

```toml
[behavior]
nvim = "env NVIM_APPNAME=other nvim"
```

- `nvim` and `lvim` are also recognised if they come from `editor`, `$VISUAL` or `$EDITOR`.
- `editor` is only used if the program is not installed. Ending with an error does not open
  another one. With `env`, the program that is looked for is `env`.

### Staying in one folder

With `confine`, ferruxe does not leave a folder, the **limit**: not to enter, and not to
copy, move, rename, create or delete. It is there against slips and for trying things out.
**It is not a security measure:** it does not stop anyone who wants to get around it.

Only the **absolute path** of a folder that exists is valid, without `~`, variables or
`..`. It is a protection, and it is worth knowing exactly which folder was set: `~`
depends on `HOME`, which changes with `sudo`. In your terminal, `readlink -f` writes the
path to copy, with its links already followed:

```sh
readlink -f ~/Documents
```

If it writes `/home/ana/Documents`, the line is `confine = "/home/ana/Documents"`, in
`[behavior]`. It applies when you save, and there is no `:set confine`. With a wrong
value, ferruxe [does not start](troubleshooting.md#it-does-not-start-because-of-confine).

- **Moving:** at the limit, `h` warns and does not move. Panes that were outside go to the
  limit, and the tabs are saved that way. Marks that lead outside are kept.
- **Operating:** if a single file, or the destination, is outside, none is touched.
- **Links:** what counts is where they really lead. One that leads out can be cut, copied
  and renamed as a link, but not entered or opened.
- **Trash:** `d`, `p` and `u` work even if it is outside. `:trash empty` only empties the
  ones inside.

What other programs do is not limited: `:!`, `s`, `,t`, `,T`, your commands, the opening and
preview rules, and the editor once it is open. Nor are the files of ferruxe itself, such
as the configuration (`,c`), or the preview of a link, which only reads.

With `sudo` another `config.toml` may be read, that of `root`, without that limit.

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

## Claude

| Key of `[claude]` | Default | What it is |
| --- | --- | --- |
| `open` | no value | What opens [Claude Code](claude.md#where-it-opens) in another window. Without it, it opens in a window of ferruxe |
| `model` | no value | The model it uses: `"haiku"`, `"sonnet"`, `"opus"` or any other that Claude Code understands. Without it, ferruxe [asks](claude.md#the-model) |
| `effort` | no value | How hard it thinks: `"low"`, `"medium"`, `"high"`, `"xhigh"` or `"max"`. Without it, you choose it with the model; if there is a `model`, Claude Code decides |
| `window` | `"auto"` | Where the window of Claude goes: `"auto"`, on the right if there is room to spare; `"panel"`, on the right if it fits; `"float"`, floating over the panes |
| `toggle` | `"<a-c>"` | The key that shows and hides that window, from the files and from Claude. A single one, with `Ctrl` or `Alt`, or a function key. It wins over the bindings of `[keys]` |

`open` is a shell command. In it, `%s` is Claude Code with all its options, and it goes on
its own, only once and without quotes:

```toml
[claude]
open = "kitty %s"
```

## The state

Tabs, marks, registers and histories are kept apart, in
`~/.local/state/ferruxe/state.toml`, or wherever `$XDG_STATE_HOME` says. If you
delete that file, ferruxe starts afresh without losing your configuration.
