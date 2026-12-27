# Claude at the side

## What it is

`:claude` opens [Claude Code](https://code.claude.com/docs) in a window inside ferruxe,
and from there it sees your pane. Ask it “show me the videos over 1 GB that I have not touched since
January”: it finds them and opens them as a [list](lists.md). You look, take one out with
`zd` and delete three with `3dd`.

**Claude looks and points; you act.** Its ferruxe tools do not create, change, move,
delete or open your files, nor read what is in them.

You need Claude Code installed, with your account. ferruxe does not include it.

## Starting

| Command | What it does |
| --- | --- |
| `:claude` | Opens Claude Code in its window. If it is already open, it shows it |
| `:claude course` | The same, and it gives you a short course on ferruxe. Also `:claude curso` and `:claude cours` |
| `:claude on` | Only listens, to [connect another Claude Code](#connecting-a-claude-code-you-already-have) |
| `:claude off` | Closes the window and Claude Code, and stops listening |

Without one of these commands nothing is running. Leaving ferruxe closes Claude Code too,
without asking: it keeps your conversations. The next time you have to ask for it again.
While it is connected, the status bar says `Claude`. With [`:multiplexer`](multiplexer.md)
the conversation goes on in the multiplexer.

If you leave Claude Code with `/exit`, the window goes away. If it ends with an error, it
stays with the last thing it said, and the first key takes it away.

## The keys

The keys are for the files or for Claude, and the active frame says which. When they are for
Claude, the status bar says `CLAUDE` and everything you press goes to it, `<esc>`, `<tab>`
and `<c-c>` too. The lower side of the window reminds you how to leave.

| From the files | What it does |
| --- | --- |
| `<a-c>` | Shows the window and goes into it, or hides it |
| `<c-w>l` | To the pane on the right and, if there are no more, to Claude |
| `<c-w>b` | To Claude, from any pane |
| `<c-w>f` | Fixes it on the right or lets it float |

| From Claude | What it does |
| --- | --- |
| `<a-c>` | Hides it and goes back to the files |
| `<c-w>h` | To the left pane; in the three-column view, to the list |
| `<c-w>k` | To the pane above; in the three-column view, to the list |
| `<c-w>w` | To the last pane you were in |
| `<c-w>f` | Fixes it or lets it float, without leaving it |
| `<c-w>.` | Sends it `Ctrl-w`, that deletes a word |

- `toggle` in the [configuration](configuration.md#claude) changes `<a-c>`.
- `Shift-Enter` and `Alt-Enter` add a line, if your terminal tells the first one apart.
- `Ctrl-z` is not sent: Claude Code would be suspended and its window would freeze.
- What you paste arrives as text. A line break does not send it.
- `/copy` copies to your clipboard, if the keys are for Claude at that moment.
- If ferruxe asks something while you write to Claude, the last line tells you. Nothing that
  you write there answers it.

### Hidden

Claude goes on working. At the top, on the right, ferruxe says how to see it again, whether
it is working and, highlighted, `● Claude is waiting` when it has finished.

### Reading the conversation

These keys are of Claude Code, and not of ferruxe. If you do not remember them, ask Claude.

| Keys | What they do |
| --- | --- |
| `PgUp`, `PgDn` | Half a screen |
| `Ctrl-Home`, `Ctrl-End` | To the start, to the last message |
| `Ctrl-o` | Opens the conversation to read it, with the keys below |

| After `Ctrl-o` | What they do |
| --- | --- |
| `j`, `k` | One line |
| `Ctrl-d`, `Ctrl-u` | Half a screen |
| `Ctrl-f`, `Ctrl-b` | One screen |
| `g`, `G` | To the start, to the end |
| `{`, `}` | To the last thing that you said, to the next one |
| `/`, and then `n` and `N` | Searches, and goes to the next one and to the one before |
| `q`, `Esc` or `Ctrl-o` | Goes back to where you write |

- The wheel of the mouse does not reach Claude: ferruxe does not use the mouse.
- Inside tuios or tmux, `Ctrl-b` [is pressed twice](multiplexer.md#good-to-know).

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
keys and it checks how it went. It asks what you already know and skips that. With Claude
already open, write `/ferruxe:course` to it: it reminds you when it starts.

You practise in a new directory, in `~/.local/state/ferruxe/claude/`, that ferruxe removes
on exit. If you have saved something of yours in it, it stays and ferruxe tells you.

## Where it opens

In a window of ferruxe, to the right of your files: under the preview or, with two panes, in
the lower half of the right one. If there is no room, or if you have a single pane, it floats
over the files, and leaving it hides it.

`<c-w>f` changes it until you close ferruxe. To have it always like that:

```toml
[claude]
window = "float"
```

With `open` you open it in another window, and then there is none in ferruxe. `%s` is what
has to be run:

```toml
[claude]
open = "foot %s"
```

### The model

Before opening Claude Code, ferruxe asks you which model to use and how much effort:

| Model | What for |
| --- | --- |
| Haiku | Fast and light: questions and simple searches |
| Sonnet | Balanced: the course and everyday use |
| Opus | Complicated searches and questions |
| The one you already use | The model and the effort that you have set in Claude Code |

`j` and `k` choose the model, `h` and `l` the effort, `<cr>` opens it and `<esc>` leaves it.
With more effort it thinks more, takes longer and uses more. ferruxe remembers what you chose
last, so `<cr>` is nearly always enough. It only counts for that Claude Code: the one you use
elsewhere does not change.

To not be asked, set it in the configuration. Any model of Claude Code will do there:

```toml
[claude]
model = "sonnet"
effort = "medium"
```

## What that Claude Code can do

ferruxe opens it without its tools for running commands and for reading or editing files,
and without your other MCP servers. It opens it in an empty directory, so that it does not
follow instructions in the one of the pane. Keep in mind that:

- Your personal `CLAUDE.md`, your plugins and your *hooks* stay active: they are yours.
  ferruxe adds one, that notes which conversation you have, to
  [move to a multiplexer](multiplexer.md) with it.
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
