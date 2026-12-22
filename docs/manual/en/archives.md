# Archives

## Entering and extracting

`l` or `<cr>` enter an archive as if it were a folder. To extract, pick what you
want with `yy` and paste it outside with `p`, or use `<f5>` towards the other pane.
To extract everything, enter and press `ggyG`.

It reads `zip` (also `jar`, `war` and `ear`) and `tar`, plain or compressed with
gzip, bzip2, xz or zstd.

## Read-only

Inside an archive you cannot move, delete, rename or create. Opening a file opens a
temporary copy: **what you change in it does not go back to the archive**.

## Safety

Members with absolute paths or with `..` are not shown, nor are devices. Links are
only followed inside the archive, and extracting removes the special permissions
(setuid, setgid and sticky).

## Limits

- `7z`, `rar` and `iso` are not supported.
- `zip` files that are encrypted, or compressed with anything but deflate, are
  listed but not extracted.
- An archive can have up to 500,000 members.

## Opening them with another program

Your [`[[open]]` rules](configuration.md#opening-rules) are still in `:file`. For
`<cr>` to use them instead of entering the archive:

```toml
[behavior]
archives = false
```
