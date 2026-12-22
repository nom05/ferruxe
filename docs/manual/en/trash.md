# Trash and undo

## The trash

`dd` and `<f8>` do not delete: they send files to the trash of the desktop, the one
that other programs use. Each disk has its own, so it is instant.

- `p` brings back what you last cut, into the directory where you are.
- `:trash` opens the trash. To take something out, pick it with `yy`, go where you
  want it and press `P`.
- `D` deletes forever, inside the trash too. It asks first.
- `:trash empty`, or `:empty`, empties it. It asks first and cannot be undone.

If the trash cannot be created on some disk, ferruxe asks before deleting.

## Doing without the trash

```toml
[behavior]
trash = false
```

Then `d` asks and deletes forever. What is overwritten by a copy goes to the trash
in any case.

## Undo

`u` undoes and `<c-r>` redoes, up to 100 steps. `:undolist` shows what can be
undone.

| Operation | Can it be undone? |
| --- | --- |
| Copying | Yes: what was copied goes to the trash |
| Moving and renaming | Yes |
| Sending to the trash | Yes |
| Creating files, directories and links | Yes |
| Overwriting | Yes: what was there comes back |
| Changing permissions | No |
| Deleting with `D` and emptying the trash | No |

Before undoing, ferruxe checks that everything is as it was left. If something has
changed, it tells you and touches nothing. The list of steps is not saved on exit.
