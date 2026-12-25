# Comparing directories

## How to use it

1. Put a directory in each pane.
2. Type `:compare`.

Each pane becomes a [list](lists.md) with its differences: `+` is what is only
there, `≠` what differs and `?` what could not be read. `dd` on one side does not
touch the other. `gh` leaves the list. A pane without differences stays as it was.

`:compare!` opens no lists: it marks the differences in both directories. Remember
that `dd` acts on whatever is marked. `<esc>` removes the marks.

## What is compared

- The contents are read, not just the size and date. With a lot to read, it takes
  a while.
- For links, where they point is compared.
- A directory that is only on one side appears once, without what it contains.
- Hidden files count if they are visible in the active pane.
- It does not enter archives.
- It goes up to 10,000 differences. If there are more, the title says “cut short”.
