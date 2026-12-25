# Panes, views and tabs

## The views

- **Miller**, the initial one: parent directory, current one and preview. Choose
  it with `,M`.
- **Two panes**, with `M`: two independent directories, handy for copying.
- **One pane**, with `<c-w>o`. `<c-w>v` goes back to two.

Change the initial view with [`view`](configuration.md).

## Working with two panes

`<tab>` changes pane. `<f5>` copies to the other one and `<f6>` moves. `<a-i>`
shows the current directory in the other pane (in a [list](lists.md), that of the
file), and `<c-u>` swaps them. Move the
separator with `-` and `_`: each press is five columns, and they take a count.

## The preview

`w` shows or hides it. It shows:

- text with colors, only what fits on the screen;
- the tree of a directory, two levels deep;
- the contents of an archive;
- PNG, JPEG, GIF, WebP and BMP images;
- the type, size and dates of anything else.

Add programs to it with [`[[preview]]` rules](configuration.md#preview-rules).

## Images

They are drawn with the protocol of the terminal: that of kitty in kitty and
Ghostty, that of iTerm2 in iTerm2 and WezTerm, and sixel in foot and mlterm. In
the rest, and inside tmux or screen, colored half blocks are used. If your terminal
can do more than ferruxe assumes, say so with [`images`](configuration.md) and
restart.

Images over 32 MiB are not drawn.

## Tabs

`T` opens a tab, `Q` closes it, and `H` and `L` go from one to another. Each has
its own panes and view. Closing the last one quits the program.

## Sorting, filtering and hidden files

- `S` opens the sort menu. `r` reverses it. In a [list](lists.md) there is also the
  original order.
- `=` leaves only what matches what you type. It is a regular expression, it is
  case-sensitive only if you use capitals, and it goes away when you change
  directory.
- `za` shows or hides the hidden files of the active pane. To set how it starts,
  use [`dotfiles`](configuration.md).

## Marks

`ma` remembers where you are and `'a` goes back there. Letters from a to z work,
capitals too. `:marks` lists them. Permanent marks go in the
[configuration](configuration.md#marks).
