# At the side and in a multiplexer

A multiplexer splits the terminal into panes and stays open even if you close it. ferruxe
gets along with three: **tuios, zellij and tmux**. Inside one, it opens the editor or a
shell at the side without leaving the files. From outside, `:multiplexer` puts it into one
with all that you have.

## The keys

| Keys | Inside a multiplexer | Outside |
| --- | --- | --- |
| `o` | The files, in the nvim at the side | In the editor, in the whole screen |
| `O` | The files, in a new editor in a tab | Same as `o` |
| `,t` | A shell at the side, in this directory | `$TERMINAL` |
| `,T` | A shell in a tab, in this directory | Same as `,t` |

- `o` and `O` open the same files that `yy` would copy: `3o` opens three, and with marked
  files or in Visual, those. Directories are left out. Inside an
  [archive](archives.md), only the one under the cursor.
- They always use your editor, as `<f4>`, whatever the [opening rules](configuration.md) say.
- “Tab” is the one of the multiplexer: a window in tmux and a workspace in tuios.
- `,t` and `,T` need [`shell = true`](command-line.md#shell-commands).
- Moving among panes, resizing them and closing them is for the keys of your
  multiplexer.

## The nvim at the side

There is one for each ferruxe: the next `o` opens the files in that same nvim and takes you
to it. If you close it, another one opens. If it is waiting for an answer from you, ferruxe
says so and opens nothing. When you leave ferruxe it stays open, with your changes.

LunarVim (`lvim`) does the same, and so does any other program that launches Neovim if you
put it in the key [`nvim`](configuration.md#the-editor). With the other editors, each `o`
opens a new pane.

## Moving to a multiplexer

| Command | What it does |
| --- | --- |
| `:multiplexer` | Moves to the first that you have of tuios, zellij and tmux |
| `:multiplexer tmux` | Moves to that one |

Tabs, cursors, history, registers, lists, filters, marked files and what can be undone
travel with it. What `.` repeats does not.

- **With operations under way it does not move,** because they would be cut short. Wait for
  them to end or cancel them.
- **With [Claude](claude.md) open,** it is closed and opened again with the same
  conversation, after `/clear` or `/resume` too. What you had half written is lost. If it is
  working, ferruxe does not move. With your *hooks* off (`disableAllHooks`), the
  conversation that comes back is the one it was opened with.
- If something fails, ferruxe stays as it was and says why.

## Detaching and coming back

You can detach with the key of your multiplexer or lose the connection: ferruxe stays open,
also with a copy under way. When it arrives it tells you how to come back, and when you
detach it leaves that written in the terminal. The number changes each time:

| Inside | How you detach | How you come back |
| --- | --- | --- |
| tuios | With its key, or `tuios detach-client` | `tuios attach ferruxe-4242 --terminal-mode` |
| zellij | `Ctrl-g`, `Ctrl-o` and `d` | `zellij attach ferruxe-4242` |
| tmux | `Ctrl-b` and `d` | `tmux attach -t ferruxe-4242` |

If you do not remember the name, `tuios ls`, `zellij ls` and `tmux ls` say it.

Leaving ferruxe closes its pane, and the session with it if there was no other. If an nvim
or a shell is left, the session goes on.

## Over SSH

If the connection is lost, whatever a ferruxe outside a multiplexer is copying is cut
short. When a copy has more than a minute to go, ferruxe warns you once. Cancel it, type
`:multiplexer` and repeat it.

Some systems close all your programs when your last session ends, and the multiplexer with
them (`KillUserProcesses` of systemd). This avoids it, only once:

```sh
loginctl enable-linger
```

## Good to know

- **tuios and tmux keep `Ctrl-b`:** to go up a page, press it twice. tuios also keeps
  `Ctrl-p`.
- **zellij starts locked,** and all the keys are for ferruxe. `Ctrl-g` unlocks it.
- **[`confine`](configuration.md#staying-in-one-folder) does not limit a multiplexer,** as
  it does not limit `:!`: a shell can be opened there in any folder.
- **GNU screen is not supported:** inside it, everything is as outside.
- **One inside another** works: the inner one counts.
- With `--choose-file`, ferruxe cannot move to a multiplexer.
