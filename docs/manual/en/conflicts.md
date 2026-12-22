# Conflicts

## The question

If there is already something with that name at the target, ferruxe asks what to do
and meanwhile goes on with the rest. The window compares the size and date of both
files and says which is newer.

## The keys

They change with the language of the program. The window always shows them.

| Option | Spanish | English | French | Galician |
| --- | --- | --- | --- | --- |
| Overwrite | `s` | `o` | `e` | `s` |
| Skip | `t` | `s` | `i` | `o` |
| Rename the new one | `r` | `r` | `r` | `r` |
| Keep the newest | `m` | `n` | `p` | `m` |
| Merge directories | `f` | `m` | `f` | `f` |
| Compare the files | `c` | `c` | `c` | `c` |

In upper case, the answer applies to every conflict of that operation.

Take care if you change language: `s` skips in English and overwrites in Spanish.
What is overwritten goes to the trash, so `u` brings it back.

## Deciding later

`<esc>` leaves the conflict pending. Go back to it with `<c-w>j` and `<cr>`.

## Confirmations

Yes-or-no questions are accepted with `y` in English, `s` in Spanish and Galician,
and `o` in French. `y` works in every language. Any other key means no.
