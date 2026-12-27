# Grammar and keys

## How a command is built

As in Vim, a command is made of parts:

```
["register] [count] operator [count] motion
["register] [count] operator repeated
[count] motion
```

- `d4j` cuts the current file and the four below it.
- `3dd` cuts three. `dG` cuts to the end.
- `2d3j` multiplies the counts: it is `d6j`.
- `"ayy` copies to register `a`. `"Ayy` adds to it. `"ap` pastes what it holds.
- `<esc>` cancels what you have typed.

A motion that goes past the limit stays on the first or the last file.

If what you have typed is a whole command and also the beginning of another, it
waits half a second for you to go on. That time is [`timeoutlen`](configuration.md).

## Motions

They take a count and work after an operator, except `f`, `F` and `'`.

| Keys | Action |
| --- | --- |
| `j`, `<down>` | Down |
| `k`, `<up>` | Up |
| `gg`, `<home>` | Start. `12gg` goes to the twelfth |
| `G`, `<end>` | End. `12G` goes to the twelfth |
| `<c-d>` | Half a page down |
| `<c-f>`, `<pagedown>` | Page down |
| `<c-b>`, `<pageup>` | Page up |
| `f`, `F` | Next or previous that begins with the letter you type |
| `;`, `,` | Repeat the last `f` or `F`, in its direction or the opposite one |
| `n`, `N` | Next or previous match of `:search` |
| `'` | Go to the mark you type |

## Directories and history

| Keys | Action |
| --- | --- |
| `h`, `<left>` | Parent directory. `3h` goes up three |
| `gh` | Go up a directory or, in a [list](lists.md), leave it |
| `gf` | In a list, go to the directory of the file |
| `l`, `<right>`, `<cr>` | Enter the directory or open the file |
| `m` | Set a mark with the letter you type |
| `<c-o>`, `<c-i>` | Back and forward in the history, which includes lists |
| `gb` | Open in the background |
| `ga` | Measure the size of the directory |
| `zt`, `zz`, `zb` | Put the cursor at the top, middle or bottom of the screen |

Many terminals cannot tell `<c-i>` from `<tab>`. In those, use `:forward`.

## Files

| Keys | Action |
| --- | --- |
| `d` | Cut: to the trash and to the register |
| `y` | Copy to the register |
| `D` | Delete forever. Asks first |
| `p` | Paste: copies what was copied and brings back what was cut |
| `P` | Move here what the register holds |
| `al`, `rl` | Paste as an absolute or relative link |
| `u`, `<c-r>` | Undo and redo |
| `.` | Repeat the last operation |
| `yf`, `yd` | Copy the path of the file, or of the directory, to the clipboard |

## Selection and Visual mode

| Keys | Action |
| --- | --- |
| `v`, `V` | Start or end a selection |
| `gv` | Repeat the last selection |
| `t` | Mark or unmark the file |

In Visual mode motions extend the selection, and `d`, `y`, `D` and `cw` act on it.
If there are files marked with `t`, then `dd`, `yy`, `DD` and the `:` commands act
on them.

## Renaming

| Keys | Action |
| --- | --- |
| `cw`, `A` | Rename with the cursor at the end |
| `I` | Rename with the cursor at the start |
| `cc` | Rename from scratch |
| `cW` | Rename without touching the extension |

With several files selected or marked, your editor opens. This is explained in
[Copying, moving and renaming](operations.md#bulk-renaming).

## List and search

| Keys | Action |
| --- | --- |
| `/` | [Fuzzy finder](finder.md) |
| `=` | Filter the list as you type. `<cr>` keeps the filter and `<esc>` removes it |
| `za` | Show or hide hidden files |
| `zd` | Take files out of a [list](lists.md) without touching them |
| `S` | Sort menu |
| `:` | [Command line](command-line.md) |

## Panes and tabs

| Keys | Action |
| --- | --- |
| `<tab>`, `<space>`, `<c-w>w` | Change pane |
| `<c-w>h`, `<c-w>l` | Go to the left or right pane |
| `<c-w>j` | Go to the operations panel |
| `<c-w>b`, `<c-w>f` | Go to the [window of Claude](claude.md); fix it or let it float |
| `<c-w>x`, `<c-u>` | Swap the panes |
| `<c-w>o`, `<c-w>v` | A single pane or two |
| `-`, `_` | Move the separator left or right |
| `M`, `,M` | Two-pane view or Miller view |
| `w` | Show or hide the preview |
| `,w` | Wrap long lines in the preview, or not |
| `<a-i>` | Show this directory in the other pane |
| `<a-o>` | Open what is under the cursor in the other pane |
| `,o` | The same, and go there |
| `T`, `Q` | Open and close a tab |
| `H`, `L` | Previous and next tab |

## Programs and session

| Keys | Action |
| --- | --- |
| `<f3>`, `<f4>` | View and edit |
| `o`, `O` | Edit [at the side](multiplexer.md) or in a tab of your multiplexer the same files that `yy` would copy. Outside a multiplexer, in the whole screen |
| `<f5>`, `<f6>` | Copy or move to the other pane |
| `<f7>` | Create a directory |
| `<f8>` | Send to the trash |
| `s` | Shell in this directory. Only with [`shell = true`](command-line.md#shell-commands) |
| `,t` | Shell at the side, in this directory. Outside a multiplexer, new terminal: uses the `$TERMINAL` variable. Only with [`shell = true`](command-line.md#shell-commands) |
| `,T` | The same in a tab of the multiplexer |
| `,c` | Edit the configuration |
| `<c-z>` | Suspend |
| `ZZ`, `ZQ` | Quit saving the session or without saving it |
