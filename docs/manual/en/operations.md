# Copying, moving and renaming

## Registers

`yy` and `dd` store files in a register, and `p` pastes them in the directory
where you are. `p` copies what was copied and moves what was cut. `P` always moves.

There is a register for each letter, besides the usual one: `"ayy` stores in `a`
and `"ap` pastes it. `:registers` shows what they hold. They survive between
sessions.

## The operations panel

Operations run in the background, so you can go on working. Those for the same
disk wait in a queue. The panel at the bottom shows the progress, and `<c-w>j`
enters it:

| Keys | Action |
| --- | --- |
| `j`, `k` | Choose an operation |
| `p` | Pause or go on |
| `dd` | Cancel it or, if it has ended, take it off the list |
| `J`, `K` | Move it down or up in the queue |
| `<cr>` | See its errors or resolve its conflicts |
| `<esc>` | Back to the files |

The panel hides three seconds after everything ends, unless there are errors.

## What a copy guarantees

- A power cut never leaves half a file under its final name: it is written under a
  temporary name, `.ferruxe-…`, and renamed at the end.
- When moving to another disk, the original is only deleted once the copy is
  written to the disk.
- If the original changes while being copied, you are told and it is not deleted.
- Permissions, dates, extended attributes, ACLs, links and the holes of sparse
  files are kept. Whatever cannot be kept is reported as a warning.
- After copying to a removable disk, a message says when you can unmount it.

On btrfs and XFS, copying within the same disk is almost instant: the data is
shared.

## Renaming in place

`cw` edits the name where it is. `<cr>` accepts it and `<esc>` cancels. A file that
already exists is never overwritten.

## Bulk renaming

With several files selected or marked, `cw` opens your editor with one name per
line. `cW` shows them without their extension. `:rename` works too, and `:%rename`
takes them all.

- An empty line leaves the name as it was.
- There must be as many lines as files.
- Names can be swapped.
- If something is wrong nothing is touched, and you can edit the list again.
- Leaving the editor with an error (`:cq` in Vim) cancels.
- `u` undoes the whole change at once.

## Creating, and changing permissions

`<f7>` or `:mkdir` create directories, and `:touch`, empty files. `:chmod 755` or
`:chmod u+x` change permissions. Changes of permissions are not undone with `u`.
