# Lists

## What they are

A list is a pane with files from different directories. Everything you do in a
directory works in it: `3dd`, `yy`, `cw`, `t`, `.`, `u` or `=`. For example, `/`,
typing `.log`, `<c-q>` and `5dd` sends five logs from five directories to the
trash, and `u` puts them back where they were.

## Where they come from

| Source | What it has |
| --- | --- |
| `<c-q>` in the [finder](finder.md) | The results, best ones first |
| [`%u`](command-line.md#macros) | The files that a command prints, one per line |
| [`:compare`](compare.md) | In each pane, what is extra or different there |

The title says what it is, how many files it has and which directory it was made
from. Each row shows the path from that directory, or the whole one if it is
elsewhere. Hidden files show up too.

## Moving around

| Keys | Action |
| --- | --- |
| `gf` | Go to the directory of the file |
| `h`, `gh` | Leave for the directory that the list was made from |
| `<c-o>` | Come back to the list, with its order, filter, marks and cursor |
| `zd` | Take out of the list without touching the file. `3zd` takes three |

`=`, `:search` and `:select` look at the path you see; `f` and `F`, only at the
name. `S` adds “original order”. Lists are forgotten when you quit ferruxe.

## Working on files

- **A directory and something inside it:** if you choose both, there is one action,
  on the directory.
- **Repeated names:** when you take to a directory two files with the same name,
  you are asked before anything starts. If you accept, the second one is called
  `report (2).pdf`.
- **Pasting:** a list is not a directory, so `p`, `<f7>` and `:mkdir` do not work
  in it, and nothing can be copied or moved to it.
- **Renaming several:** the editor shows the paths, but only the name can be
  changed.
- **Commands:** `%d` is the directory that the list was made from, and `%f` gives
  the paths from it.

## When something changes elsewhere

The list shows what exists: what you cut goes away and comes back with `u`. If
another program deletes a file that is on the screen, its row goes away by itself.
If it renames the file within its directory, the row changes with it and keeps its
place, its mark and the cursor. If it takes the file to another directory, the row
goes away. And if one of those you chose is missing, none is touched and you are
told.
