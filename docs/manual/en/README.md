# ferruxe manual

ferruxe is a terminal file manager with the grammar of vifm. This manual is also
available [in Spanish](../es/README.md).

Keys are written as in Vim: `<c-w>` is Ctrl and w, `<a-i>` is Alt and i, and
`<cr>` is Enter.

## Getting started

- [Installation](install.md)
- [First steps](first-steps.md)
- [Coming from vifm](from-vifm.md)

## Everyday use

- [Grammar and keys](grammar.md)
- [Panes, views and tabs](panes.md)
- [Copying, moving and renaming](operations.md)
- [Trash and undo](trash.md)
- [Conflicts](conflicts.md)
- [Fuzzy finder](finder.md)
- [Lists](lists.md)

## Going further

- [Command line and macros](command-line.md)
- [Archives](archives.md)
- [Comparing directories](compare.md)
- [Claude at the side](claude.md)
- [At the side and in a multiplexer](multiplexer.md)

## Reference

- [Configuration](configuration.md)
- [Themes](themes.md)
- [Troubleshooting](troubleshooting.md)

## What ferruxe does not do

- It does not run on Windows or macOS: only on Linux.
- It does not connect to servers (SFTP, FTP). It does enter whatever is mounted.
- It does not write inside archives, nor open `7z`, `rar` or `iso`.
- It does not use the mouse.
- It has no plugins: you extend it with commands, key bindings and rules.
- It does not run your `vifmrc`: it translates it once.
