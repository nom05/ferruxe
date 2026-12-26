# Release notes

To paste at the top of the draft release, above the notes that GitHub generates.

## Next version

**Claude at the side.** `:claude` opens Claude Code next to ferruxe, in zellij, tmux,
GNU screen or a new window, and it sees your pane. If you forgot to start one of those
three, ferruxe opens it and goes on inside, with your tabs, lists, marks and undo. Ask it for “the videos over 1 GB that I have not
touched since January” and it opens them as a list, where you decide. `:claude course`
teaches you ferruxe in eight short lessons. Its tools only look and point: they cannot
create, change, move, delete or open your files, nor read them. The names, sizes and dates
that it looks at go to Anthropic, and ferruxe asks you before the first time. Nothing runs
until you type the command. `model` in `[claude]` picks the model, such as `haiku`. It
needs Claude Code, that is not included.

**Lists you can work on.** `Ctrl-q` in the finder, `%u` and `:compare` now open a
pane with files from any directories, instead of a window. Everything works there:
`3dd`, `V`, `cw`, `.`, `u`, `=`… New keys: `gf` goes to the directory of a file,
`gh` leaves the list and `zd` takes files out of it without touching them.
`:compare` opens one list in each pane, with its own differences. If another
program renames a file on the screen, its row follows it.

**Shell commands are now off by default.** If you use `:!`, `:!!`, `s`, `:shell`
or `,t`, add this to your `config.toml` (`,c` opens it) to keep them:

```toml
[behavior]
shell = true
```

With the default, `shell = false`, nothing you type reaches a shell as code. Your
own commands, key bindings and opening and preview rules keep working, with one
change: what you type after one of your commands (`%a`) is passed as words, so it
cannot add a command or an option, and a command such as `vim "+grep %a"` needs
`shell = true`.

**ferruxe can stay in one folder.** With the absolute path of a folder in `confine`, it
does not leave it to move, copy, rename or delete. What other programs do is not
limited, and it is not a security measure. It is off by default:

```toml
[behavior]
confine = "/home/ana"
```

**A file given with `--config` has to work.** If it does not exist, cannot be read or
has a syntax error, ferruxe says so and does not open; it used to open with the
defaults. If it is your usual `config.toml` that cannot be read, it opens and warns you.

**Errors are in your language.** Those of the system, of a damaged archive and of the
syntax of `config.toml` used to come in English.
