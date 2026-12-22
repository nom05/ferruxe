# Comparing directories

## How to use it

1. Put a directory in each pane.
2. Type `:compare`.

You get a list of what is extra, missing or different. `<cr>` goes to the file and
`<esc>` closes the list.

`:compare!` also marks the differences in both panes, so that you can act on them.
Remember that `dd` acts on whatever is marked. `<esc>` removes the marks.

## What is compared

- The contents are read, not just the size and date. With a lot to read, it takes
  a while.
- For links, where they point is compared.
- A directory that is only on one side appears once, without what it contains.
- Hidden files count if they are visible in the active pane.
- It does not enter archives.
- The list holds up to 10,000 differences.
