# Release notes

To paste at the top of the draft release, above the notes that GitHub generates.

## 0.2.1

**The right conversation after `:multiplexer`.** With Claude open, ferruxe now goes on with
the conversation that you see, also after `/clear` or `/resume`. Before, the one of before
`/clear` came back. If nothing has been said yet, a new one begins, instead of “No
conversation found with session ID”. For this, ferruxe adds a `SessionStart` hook to the
Claude Code that it opens, and yours go on working. If you have hooks turned off, the
conversation that Claude was opened with comes back, as before.

## 0.2.0

**Claude inside ferruxe.** `:claude` opens Claude Code in a window of ferruxe, next to your
files, and it sees your pane. Ask it for “the videos over 1 GB that I have not touched since
January” and it opens them as a list, where you decide. `Alt-c` shows and hides the window,
`Ctrl-w l` goes into it, `Ctrl-w h` goes back to the files, and `Ctrl-w f` fixes it on the
right or lets it float. Hidden, Claude goes on working, and the top line says when it is
waiting for you. `:claude course` teaches you ferruxe in eight short lessons. Its tools only
look and point: they cannot create, change, move, delete or open your files, nor read them.
The names, sizes and dates that it looks at go to Anthropic, and ferruxe asks you before the
first time. Nothing runs until you type the command, and it ends with ferruxe. In
`[claude]`, `window` and `toggle` change the place and the key, and `open` opens it in
another window instead. ferruxe asks which model to use and how much effort each time, only
for that session, unless `model` and `effort` say it. It needs Claude Code, that is not included.

**An editor at the side, and a session that outlives the connection.** Inside tuios,
zellij or tmux, `o` opens the files in an nvim at the side, and the next `o` goes to
that same one. `O` opens them in a tab, and `,t` and `,T` do the same with a shell. The
new key `nvim` is for a program that launches Neovim, such as LunarVim, and `editor` is
used where it is not installed. Outside, `:multiplexer` moves ferruxe into one of the
three with everything: tabs, registers, lists, what can be undone and the conversation
with Claude. If the connection is lost, ferruxe goes on there, and it tells you how to
come back. Over SSH, it warns you when a long copy would be cut short. **`,t` changes:**
inside a multiplexer it opens a shell at the side and no longer uses `$TERMINAL`.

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
