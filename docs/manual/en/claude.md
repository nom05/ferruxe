# Claude at the side

## What it is

`:claude` opens [Claude Code](https://code.claude.com/docs) next to ferruxe, and from
there it sees your pane. Ask it “show me the videos over 1 GB that I have not touched since
January”: it finds them and opens them as a [list](lists.md). You look, take one out with
`zd` and delete three with `3dd`.

**Claude looks and points; you act.** Its ferruxe tools do not create, change, move,
delete or open your files, nor read what is in them.

You need Claude Code installed, with your account. ferruxe does not include it.

## Starting

| Command | What it does |
| --- | --- |
| `:claude` | Opens Claude Code at the side |
| `:claude course` | The same, and it gives you a short course on ferruxe. Also `:claude curso` |
| `:claude on` | Only listens, to [connect another Claude Code](#connecting-a-claude-code-you-already-have) |
| `:claude off` | Disconnects Claude and stops listening |

Without one of these commands nothing is running. It ends when you leave ferruxe, and
the next time you have to ask for it again. While it is connected, the status bar says
`Claude`.

## What leaves your machine

The first time, ferruxe asks you. The **names, sizes and dates** that Claude looks at go
to Anthropic, as does what you write to it. The **contents** of the files do not. If you
say yes, it does not ask again.

Claude does not see what you type. The exception is the practice directory of the course,
where it sees your last command to know whether you got it right, but never what you write
after `:` or when renaming.

With [`confine`](configuration.md#staying-in-one-folder), Claude does not leave that
directory either.

## Staying out of your way

- Claude only moves something if you have not typed for a second and nothing is half done.
- After one of its changes, ferruxe ignores your keys for half a second, and says so. That
  way a `dd` does not land on another file.
- `<c-o>` takes you back to where you were.
- If you have already marked files, Claude does not mark others.

## The course

`:claude course` teaches you ferruxe in eight short lessons: Claude explains, you press the
keys and it checks how it went. It asks what you already know and skips that.

You practise in a new directory, in `~/.local/state/ferruxe/claude/`, that ferruxe removes
on exit. If you have saved something of yours in it, it stays and ferruxe tells you.

## Where it opens

The first thing it finds in this list:

1. What `open` says in the [configuration](configuration.md#claude).
2. A zellij pane, if you are inside it.
3. A tmux pane, if you are inside it.
4. A region of GNU screen, if you are inside it.
5. If you are not inside any, ferruxe opens the first one you have installed, in that same
   order, and goes on inside it.
6. If you have none, a window of the terminal that `$TERMINAL` names.
7. If there is none of that, it shows you a command, already copied, for another terminal.

If you use one inside another, or want a certain one to be opened, choose with `multiplexer`:

```toml
[claude]
multiplexer = "tmux"
```

With `open` you open it wherever you like. `%s` is what has to be run:

```toml
[claude]
open = "foot %s"
```

When ferruxe moves into a multiplexer, the window flickers and you go on where you were,
with your tabs, lists, filters and marked files, and `u` undoes what you did before. Keep
in mind that:

- Leaving ferruxe also closes that multiplexer, and Claude Code with it.
- If operations are under way, ferruxe asks you to wait until they finish.
- The images of the preview may look worse than outside.
- A zellij opened like this starts with its keys locked: press `Ctrl-g` to use them.
- If you prefer a separate window, set it in `open`.

In screen, closing Claude Code leaves the region empty: `Ctrl-a X` removes it.

### The model

The one you have in Claude Code is used. To have another here, without changing yours:

```toml
[claude]
model = "sonnet"
```

### The keys of zellij

zellij takes some keys before they reach ferruxe. With its default ones, **`<c-q>` closes
the whole of zellij**, and `<c-o>`, `<a-i>`, `<a-o>`, `<c-n>`, `<c-p>` and `<c-h>` do not
arrive either. Press `Ctrl-g` for zellij to let them all through, and `Ctrl-g` again when
you want to use its own, for example to change panes.

## What that Claude Code can do

ferruxe opens it without its tools for running commands and for reading or editing files,
and without your other MCP servers. It opens it in an empty directory, so that it does not
follow instructions in the one of the pane. Keep in mind that:

- Your personal `CLAUDE.md`, your plugins and your *hooks* stay active: they are yours.
- **A line that starts with `!` in Claude Code runs a shell command.** You write it, not
  Claude, but `shell = false` does not prevent it: it only counts inside ferruxe.

## Connecting a Claude Code you already have

Only once:

```sh
claude mcp add ferruxe -- ferruxe mcp
```

Then `:claude on` in ferruxe, and open Claude Code wherever you like. **That Claude keeps
all its tools**: with them it can read, change and delete files, depending on the
permissions you give it. What this page says is only true of those of ferruxe.

If several ferruxe are listening, the error lists them, and you choose one with
`ferruxe mcp --socket`. Only one Claude at a time connects to each.
