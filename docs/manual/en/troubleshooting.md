# Troubleshooting

## The icons look like boxes

The terminal lacks a Nerd Font. Install one, or set `icons = "ascii"` in
[`[ui]`](configuration.md#appearance).

## The program is in another language

Look at `echo $LC_ALL $LC_MESSAGES $LANG`, or set `language` in the
[configuration](configuration.md#appearance). The French has not been reviewed yet.

## Images look blocky

Those are half blocks: ferruxe did not recognize the terminal, or you are inside
tmux or screen. Try `images = "kitty"` or `images = "sixel"` and restart.

## Enter no longer opens archives with my program

Set [`archives = false`](archives.md#opening-them-with-another-program).

## A macro is refused

The message says why. It is explained in
[Dangerous names](command-line.md#dangerous-names).

## It does not let me go up

The message says “Outside the limit” and which one it is. It is set by `confine` in your
configuration: `,c` opens it, even if it is outside. Change the folder or delete the line,
and save. It is explained in
[Staying in one folder](configuration.md#staying-in-one-folder).

## It does not start because of `confine`

The value is not the absolute path of a folder that exists. ferruxe does not open without
the limit that you asked for: the message gives the file, the line and the reason. Copy
there what `readlink -f` writes for your folder, or delete the line. It also happens if
another error in the file prevents reading `confine`: fix that error first.

## It does not start with `--config`

The file that you gave does not exist, cannot be read or has a syntax error, and ferruxe
does not open with another configuration instead. The message gives the file, the reason
and, for a syntax error, the line. To begin a new one, create it empty first.

## `<c-i>` changes pane

The terminal sends the same for Ctrl-i and for Tab. Use `:forward`.

## Some keys do not arrive inside zellij or tmux

They keep them. With the default ones of zellij, **`<c-q>` closes the whole of it**, and
`<c-o>`, `<a-i>`, `<a-o>`, `<c-n>`, `<c-p>` and `<c-h>` do not arrive either: press `Ctrl-g`
to let them all through, and `Ctrl-g` again to use its own. In tmux, press `<c-b>` twice.
If you came in with [`:multiplexer`](multiplexer.md), zellij already lets them all through.

## The connection was lost with ferruxe in a multiplexer

It is still open. `tuios ls`, `zellij ls` or `tmux ls` give its name, that begins with
`ferruxe-`, and this is [how to come back](multiplexer.md#detaching-and-coming-back). If it
is not there, your system closes your programs when you disconnect: use
`loginctl enable-linger`.

## The window of Claude closes or looks wrong

If it says `Claude (ended)`, read the last thing that it wrote and press a key. To see
whether it is Claude Code that fails, open it outside ferruxe with `claude`. If it only
fails in the window, you can open it in another one with [`open`](claude.md#where-it-opens).

## `yf` does not reach the clipboard

ferruxe uses `wl-copy`, `xclip` or `xsel`, and also asks the terminal to copy it, so
that it works over SSH. Some terminals have that disabled (OSC 52).

## A `.ferruxe-…` file was left behind

It comes from a copy that was cut short. If none is running, you can delete it. If
it is called `.ferruxe-rename-…`, **do not delete it**: it is a file of yours
halfway through a rename, with its name at the end. Rename it.

## I missed a message

`:messages` lists those of this session.

## Reporting a bug

On [GitHub](https://github.com/nom05/ferruxe/issues). Say which keys you pressed,
your terminal and what `ferruxe --version` prints. Remove any file names you would
rather not show first.
