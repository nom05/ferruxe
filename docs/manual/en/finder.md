# Fuzzy finder

## Searching

`/` searches the whole tree from the current directory. There is no need to type
the whole name: `cfgrs` finds `config/reader.rs`. Results show up while the tree is
still being read.

| Keys | Action |
| --- | --- |
| `<down>`, `<c-n>`, `<c-j>` | Next result |
| `<up>`, `<c-p>`, `<c-k>` | Previous result |
| `<cr>` | Go to the file |
| `<c-v>` | Go to the file and leave it marked |
| `<c-q>` | Open the results as a [list](lists.md) that you can work on |
| `<c-h>` | Include hidden files and those that git ignores |
| `<esc>` | Close and go back to where you were |

## Narrowing the search

The syntax is that of fzf:

| Text | Finds |
| --- | --- |
| `photo jpg` | What contains both |
| `'photo` | The exact text |
| `^src` | What begins with it |
| `rs$` | What ends with it |
| `!test` | What does not contain it |

Capitals only matter if you type them.

## Limits

The 1000 best results are shown. Links to directories are not followed, and
`.gitignore` files only count inside a git repository.
