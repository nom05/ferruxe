# First steps

## The screen

When it starts you see three columns: the parent directory, the current one, and a
preview of what is under the cursor. Below them is the status bar, with the mode,
the permissions, the owner and the size. The last line is for messages and, on the
right, for the command you are halfway through.

In terminals under 100 columns the first column goes away, and under 70 the
preview does too.

## Moving around

- `j` and `k` go down and up. `5j` goes down five.
- `l` enters a directory or opens a file. `h` goes to the parent directory.
- `gg` goes to the start and `G` to the end.
- `fx` jumps to the next file that begins with x, and `;` repeats the jump.
- `/` searches the whole tree.

## Copying a file

1. Put the cursor on it and press `yy`.
2. Go to the target directory.
3. Press `p`.

With `dd` instead of `yy`, it is moved. To act on several, `3yy` takes three; `V`
starts a selection that grows with `j` and `k`; and `t` marks individual files.

If you make a mistake, `u` undoes it.

## If you forget a key

Press the first one and wait: after 300 ms a window shows what can follow. `:help`
lists the commands.

## Quitting

`ZZ` quits and saves the session: tabs, marks, registers and histories. `ZQ` quits
without saving it.
