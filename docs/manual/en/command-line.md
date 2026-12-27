# Command line and macros

## Typing a command

`:` opens the line. `<tab>` completes commands, options and paths; `<up>` and
`<down>` go through the history, which is kept between sessions. Commands can be
shortened (`:ren` is `:rename`) and chained with a bar: `:mkdir a | cd a`. If one
fails, those after it do not run.

## Ranges

Before a command you can say which files it acts on:

| Range | Files |
| --- | --- |
| `:3,7delete` | From the third to the seventh |
| `:.,$copy` | From the current one to the last |
| `:%rename` | All |
| `:.,+2move` | The current one and the next two |
| `:'a,.select` | From mark a to the current one |
| `:12` | Moves the cursor to the twelfth |

From Visual mode, `:` types the range of the selection. Without a range, commands
act on what is marked or, if nothing is, on the current file.

## File commands

| Command | What it does |
| --- | --- |
| `:copy` | Copies to the directory you give or, without one, to the other pane |
| `:move` | The same, moving |
| `:delete` | Sends to the trash. With `!` it deletes forever, and asks |
| `:rename` | With a name, renames. Without one, opens the editor |
| `:mkdir` | Creates directories. With `-p`, also the missing ones on the way |
| `:touch` | Creates empty files |
| `:chmod` | Changes permissions: `:chmod 755`, `:chmod u+x,go-w` |
| `:edit` | Opens in the editor |
| `:file` | Choose which program to open it with |
| `:trash` | Goes to the trash. `:trash empty` empties it |
| `:empty` | Empties the trash |
| `:compare` | [Compares the two panes](compare.md) and opens their differences. With `!` it marks them |

## List commands

| Command | What it does |
| --- | --- |
| `:cd` | Changes directory. With nothing, to your home; with `-`, to the previous one |
| `:pwd` | Shows the directory |
| `:back`, `:forward` | Back and forward in the history |
| `:sort` | Sorts by `name`, `iname` (ignoring case), `ext`, `size` or `mtime` and, in a [list](lists.md), `original`. With `-` in front, reversed |
| `:filter` | Hides what matches a regular expression. With `!`, keeps only that |
| `:search` | Searches the list. `n` and `N` repeat it |
| `:select`, `:unselect` | Marks or unmarks what matches |
| `:mark`, `:marks` | Sets a mark, `:mark a ~/tmp`, or lists them |
| `:registers` | Lists the registers |

## Program commands

| Command | What it does |
| --- | --- |
| `:claude` | [Opens Claude Code at the side](claude.md), where it sees the pane. Takes `course`, `on` and `off` |
| `:multiplexer` | [Moves to tuios, zellij or tmux](multiplexer.md) with all that you have. Takes the name of one |
| `:sync` | Shows in the other pane this directory, or the one you give |
| `:focus` | Changes pane: `other`, `left` or `right` |
| `:view` | Shows or hides the preview |
| `:tabnew`, `:tabclose` | Opens or closes a tab |
| `:shell` | Opens a shell. Only with [`shell = true`](#shell-commands) |
| `:jobs` | Goes to the operations panel |
| `:undolist` | Lists what can be undone |
| `:messages` | Lists the messages of this session |
| `:set` | Changes an option until you quit |
| `:reload` | Reads the list and the configuration again |
| `:help` | Lists the commands, yours included |
| `:q` | Closes the tab or, if it is the last one, quits |
| `:qa` | Quits. With `!`, without saving the session |
| `:wq`, `:x` | Quits saving the session |

`:set` takes `wrap`, `dotfiles` and `millerview`, with `no` in front to turn them
off; and `scrolloff=4`, `timeoutlen=500` and `undolevels=100`. `:set wrap!` and
`:set dotfiles!` toggle.

## Shell commands

They are off by default, so that a typing mistake runs nothing. To use them, set
it in the [configuration](configuration.md#behavior) (`,c` opens it). It applies
when you save, and there is no `:set shell`:

```toml
[behavior]
shell = true
```

With `shell = true`:

- `:!command` runs it in the terminal. If it fails, it waits for a key.
- `:!!command` always waits for a key at the end.
- `:!command &` starts it in the background.

They run in `/bin/sh`, so your aliases are not available.

While they are off, what you type never reaches a shell as code: `:!` is refused,
also from the history or after a binding that leaves the line open, and so are
`s`, `:shell`, `,t` and `,T`. What you wrote in the configuration still works (your
commands, bindings with the whole command, and opening and preview rules), as do
the editor, the pager and bulk renaming.

This keeps you from running something by accident, but it does not protect you
from whoever already sits at your session: an editor such as `nvim` has its own
`:!`, and the commands written in the configuration do run.

## Macros

They are replaced by file names:

| Macro | Meaning |
| --- | --- |
| `%c`, `%C` | File under the cursor, in this pane and in the other |
| `%f`, `%F` | Selected files, in this pane and in the other |
| `%d`, `%D` | Directory of this pane and of the other |
| `%a` | What is typed after a command of your own |
| `%m` | Shows the output in a window |
| `%u` | Opens the files of the output as a [list](lists.md) |
| `%i` | Ignores the output |
| `%%` | A percent sign |

After the macros for files you can write modifiers:

| Modifier | With `photos/a.tar.gz` |
| --- | --- |
| `:p` | The full path |
| `:h` | `photos` |
| `:t` | `a.tar.gz` |
| `:r` | `photos/a.tar` |
| `:e` | `gz` |

For example, `:!tar -cf %c:t.tar %f` packs what is selected.

## Dangerous names

A file can be called `; rm -rf ~`. To ferruxe it is only a name: it does not write
it in the command, but passes it apart, in a variable. Do not put quotes around
macros: they are not needed.

Where a name could end up being run, the macro is refused and you are told why:
next to `eval`, with `ssh`, `su`, `watch`, `parallel`, `tmux` or `trap`, as the
program of `sh -c`, or in a pipe into an interpreter. `sh $x %c` is also refused,
because `$x` could be `-c`: write `sh "$x" %c`.

This does not protect you from a program that treats its arguments as code, such as
`awk`, `sed 's/x/%c/'`, `make` or a script of yours. This also goes for what you
type while `shell = false`.

## Your own commands

They are defined in the [configuration](configuration.md#your-own-commands):

```toml
[commands]
mkcd = "mkdir %a | cd %a"
pack = "tar -caf %a %f"
```

If the definition begins with a ferruxe command, such as `mkdir`, it is one of
ferruxe. If not, it is a shell command.

Without [`shell = true`](#shell-commands), what you type after one of your
commands is data: `:pack x.tar y; other` does not run `other`. It is split into
words, with quotes around one that has spaces, and none can be an option: like
the names of `%f`, `-v` arrives as `./-v`, so options go in the definition. Nor
is `%a` accepted where it would end up as code, and the message says so: as the
program (`"!%a"`, `"!sudo %a"`) or glued to `-` or `+` in a shell or an editor,
as in `vim "+grep %a"`. Those commands need `shell = true`.
