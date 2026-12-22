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

## `<c-i>` changes pane

The terminal sends the same for Ctrl-i and for Tab. Use `:forward`.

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
