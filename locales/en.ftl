### English

## ops

error-no-space = no space left on the disk
error-quota = disk quota exceeded
error-access = permission denied
error-not-permitted = operation not permitted
error-not-found = does not exist
error-not-text = it is not UTF-8 text
error-loop = symbolic links in a circle
error-bad-data = its content is not valid or is incomplete
error-unknown = unknown error
error-system = system error { $n }
error-damaged-fs = the file system is damaged
error-running = it is a program that is running
error-bad-name = the file system does not take that name
error-too-many-links = it has too many links
error-too-many-arguments = too many files for a single command
error-no-exec = the system cannot run it
error-no-memory = out of memory
error-try-again = the system is busy: try again
error-interrupted = interrupted
error-pipe = the other program stopped reading
error-no-device = the device is not available
error-no-key = it is encrypted and the key is missing
error-network = the network drive does not answer
error-exists = already exists
error-read-only = the file system is read-only
error-io = disk read or write error
error-not-empty = the directory is not empty
error-busy = is in use
error-name-too-long = the name is too long
error-not-dir = is not a directory
error-is-dir = is a directory
error-too-big = too big for that file system
error-other-fs = is on another file system
error-too-many-open = too many open files
error-unsupported = the file system does not support it
error-internal = internal error
error-at = { $path }: { $why }
ops-nothing-touched = { $why }: nothing was touched
ops-not-regular = is no longer a regular file
ops-socket = sockets are not copied
ops-unknown-type = unknown file type
ops-inside-itself = cannot be put inside itself
ops-holds-source = holds the original: not overwritten
ops-cannot-trash-old = what was there cannot be put in the trash: { $why }
ops-not-synced = could not be secured on the disk: the original is kept
ops-changed-kept = changed while being copied: the original is kept
ops-changed = changed while being copied
ops-incomplete-kept = not copied whole: the original is kept
ops-undeletable-kept = you may not delete it: the whole original is kept
ops-changed-partly-kept = changed while being copied: what was not copied is kept
ops-already-in-trash = already in the trash: D deletes it forever
ops-renamed-partly = renamed only in part: u goes back
ops-undone-partly = undone only in part
ops-cancelled = cancelled
ops-not-moved = could not be moved
ops-gone = { $path } is no longer there
ops-has-changed = { $path } has changed
ops-exists-again = { $path } exists again
ops-listed-twice = is twice in the list
ops-same-target = is the target of two files
ops-archive-read-only = an archive is read-only: copy it, do not move it
ops-lost-xattrs =
    { $n ->
        [one] not kept: extended attributes in { $n } file
       *[other] not kept: extended attributes in { $n } files
    }
ops-lost-acl =
    { $n ->
        [one] not kept: the access list (ACL) in { $n } file
       *[other] not kept: the access list (ACL) in { $n } files
    }
ops-lost-owner =
    { $n ->
        [one] not kept: the owner in { $n } file
       *[other] not kept: the owner in { $n } files
    }
ops-lost-mode =
    { $n ->
        [one] not kept: the permissions in { $n } file
       *[other] not kept: the permissions in { $n } files
    }
ops-lost-date =
    { $n ->
        [one] not kept: the date in { $n } file
       *[other] not kept: the date in { $n } files
    }

## jobs

job-copy =
    { $n ->
        [one] Copy { $n } file to { $place }
       *[other] Copy { $n } files to { $place }
    }
    .doing = Copying
    .rest =
        { $n ->
            [one] { $n } file to { $place }
           *[other] { $n } files to { $place }
        }
job-move =
    { $n ->
        [one] Move { $n } file to { $place }
       *[other] Move { $n } files to { $place }
    }
    .doing = Moving
    .rest =
        { $n ->
            [one] { $n } file to { $place }
           *[other] { $n } files to { $place }
        }
job-trash =
    { $n ->
        [one] Send { $n } file to the trash
       *[other] Send { $n } files to the trash
    }
    .doing = Sending
    .rest =
        { $n ->
            [one] { $n } file to the trash
           *[other] { $n } files to the trash
        }
job-delete =
    { $n ->
        [one] Delete { $n } file forever
       *[other] Delete { $n } files forever
    }
    .doing = Deleting
    .rest =
        { $n ->
            [one] { $n } file forever
           *[other] { $n } files forever
        }
job-link =
    { $n ->
        [one] Link { $n } file in { $place }
       *[other] Link { $n } files in { $place }
    }
job-rename = Rename { $path }
job-rename-to = Rename { $path } to { $name }
job-rename-many =
    { $n ->
        [one] Rename { $n } file in { $place }
       *[other] Rename { $n } files in { $place }
    }
job-create = Create { $path }
job-create-many =
    { $n ->
        [one] Create { $n } item
       *[other] Create { $n } items
    }
job-chmod =
    { $n ->
        [one] Permissions of { $n } file changed
       *[other] Permissions of { $n } files changed
    }
job-empty-trash = Empty the trash
done-copy =
    { $n ->
        [one] { $n } file copied
       *[other] { $n } files copied
    }
done-move =
    { $n ->
        [one] { $n } file moved
       *[other] { $n } files moved
    }
done-link =
    { $n ->
        [one] { $n } file linked
       *[other] { $n } files linked
    }
done-rename =
    { $n ->
        [one] { $n } file renamed
       *[other] { $n } files renamed
    }
done-trash =
    { $n ->
        [one] { $n } file sent to the trash
       *[other] { $n } files sent to the trash
    }
done-delete =
    { $n ->
        [one] { $n } file deleted forever
       *[other] { $n } files deleted forever
    }
done-and-skipped = { $what }, { $n } untouched
done-only-skipped =
    { $n ->
        [one] { $n } file untouched
       *[other] { $n } files untouched
    }
done-cut = { $what } · p pastes, u undoes
done-undoable = { $what } · u undoes
done-undone = undone: { $what }
done-redone = redone: { $what }
done-cancelled = cancelled: { $what }
more-errors =
    { $n ->
        [one] { $what } (and { $n } more error)
       *[other] { $what } (and { $n } more errors)
    }
more-warnings =
    { $n ->
        [one] { $what } (and { $n } more warning)
       *[other] { $what } (and { $n } more warnings)
    }
synced = { $path }: all written to the disk, it can be unmounted now
sync-failed = { $path }: not everything could be written: { $why }
no-trash-there =
    { $n ->
        [one] no trash there: { $n } file not deleted · D deletes forever
       *[other] no trash there: { $n } files not deleted · D deletes forever
    }

## questions

ask-delete-one = Delete “{ $name }” forever? This cannot be undone
ask-delete-many =
    { $n ->
        [one] Delete { $n } file forever? This cannot be undone
       *[other] Delete { $n } files forever? This cannot be undone
    }
ask-empty-trash = Empty the trash? Everything in { $path } and in the trash of this disk is deleted forever. This cannot be undone
ask-empty-trash-inside = Empty the trashes that are inside { $limit }? Everything in them is deleted forever. Those outside are not touched. This cannot be undone
ask-same-names = { $n } files share a name, such as “{ $name }”. Number them?
ask-edit-again = { $why }. Edit the list again?
ask-quit =
    { $n ->
        [one] An operation is running. Cancel it and quit?
       *[other] { $n } operations are running. Cancel them and quit?
    }
confirm = Confirm
confirm-yes = { $key } yes · any other key, no
    .key = y
choice-overwrite = overwrite
    .key = o
choice-skip = skip
    .key = s
choice-rename = rename
    .key = r
choice-newest = newest
    .key = n
choice-merge = merge
    .key = m
choice-compare = compare
    .key = c

## notices

nothing-done = nothing was done
name-empty = the name is empty
name-reserved = that name is reserved
name-slash = a name cannot contain “/”
name-nul = a name cannot contain a null byte
marked-hidden = the filter hides some marked files: Esc unmarks them
no-file = there is no file
yanked =
    { $n ->
        [one] { $n } file yanked · p copies, P moves
       *[other] { $n } files yanked · p copies, P moves
    }
still-cutting = still cutting: wait for it to finish
nothing-to-put = nothing to paste
register-empty = register { $name } is empty
no-link-to-trash = it is in the trash: not linked
already-there = already in that directory
nothing-to-repeat = no operation to repeat
clipboard-path = to the clipboard: { $path }
clipboard-paths =
    { $n ->
        [one] { $n } path to the clipboard
       *[other] { $n } paths to the clipboard
    }
undo-busy = an operation is running: wait, or cancel it with Ctrl-w j
nothing-to-redo = nothing to redo
nothing-to-undo = nothing to undo
conflicts-waiting = there are conflicts to resolve: Ctrl-w j and Enter
no-jobs = no operations running
only-queued-move = only what is queued can be reordered
no-errors = no errors or conflicts
conflict-left = conflict not resolved: Ctrl-w j and Enter to come back
choice-refused = that option does not apply to this conflict
bulk-missing = lines missing: there are { $have } and there must be { $want }
bulk-extra = too many lines: there are { $have } and there must be { $want }
bulk-return = “{ $name }”: it has a carriage return
bulk-bad-name = “{ $name }”: { $why }
bulk-repeated = “{ $name }” is repeated
bulk-exists = “{ $name }” already exists
bulk-other-dir = “{ $name }”: only the name can be changed here, not the directory
bulk-newline = “{ $name }” has a line break: rename it on its own with cw
bulk-nested = a directory and something inside it are chosen: rename them apart
bulk-cancelled = rename cancelled: nothing was touched
bulk-nothing = nothing to rename
compare-in-archive = what is inside an archive is not compared
compare-same = both panes are in the same directory
compare-in-list = to compare, leave the list first with gh
compare-cancelled = comparison cancelled
compare-failed = compare: { $why }
compare-equal = both directories are equal
compare-done = { $here } in this pane and { $there } in the other
compare-marked =
    { $n ->
        [one] { $n } difference marked
       *[other] { $n } differences marked
    }
compare-marked-cut = { $n } differences marked: there are more
editor-needs-terminal = the editor needs the terminal: open it with Enter
not-a-command = “{ $text }” is not a command
mark-set = mark { $name } set
no-last-find = no f or F to repeat
mark-missing = mark { $name } does not exist
mark-elsewhere = mark { $name } is in another directory
mark-not-listed = mark { $name } is not in the list
mark-file-gone = the file of mark { $name } is not there
no-name-starts = no name begins with “{ $c }” in that direction
link-broken = the link is broken
not-openable = not a regular file: it is not opened
not-regular = not a regular file
no-more-history = no more history
outside-limit = Outside the limit, { $limit }. It is set by confine in the configuration (,c)
outside-limit-file = { $why }. Nothing was touched: { $path }
outside-limit-moved = The pane goes to the limit, { $limit }: it was outside. It is set by confine in the configuration (,c)
trash-outside = There is no trash inside the limit, { $limit }: nothing was emptied. It is set by confine in the configuration (,c)
no-finder-in-archive = the finder does not go into archives
open-inside-with-enter = inside an archive, open it with Enter
measuring = measuring the size of { $path }…
wrap-on = line wrapping on
wrap-off = line wrapping off
no-last-selection = no previous selection
read-only-copy = read-only copy: your changes do not go back to the archive
config-reloaded = configuration reloaded
and-more = { $what } (and { $n } more)
file-gone = the file is no longer there
archives-read-only = archives are read-only
archives-no-commands = archives are read-only: no commands inside
prompt-mkdir = create directory:
prompt-find = find:
bad-regex = “{ $text }” is not a regular expression
command-loops = “{ $name }” calls itself without end
command-gone = “{ $name }” no longer exists
mark-not-here = mark { $name } is not here
list-empty = { $title }: nothing
list-find = find “{ $text }”
list-compare = differences with { $path }
list-count =
    { $n ->
        [one] { $n } file
       *[other] { $n } files
    }
list-count-of = { $n } of { $total }
list-count-unfinished = { $n } of { $total }, unfinished
list-count-cut = { $n }, cut short
list-no-files = { $what }: no files in the output
list-not-files =
    { $n ->
        [one] { $n } line of the output leads to no file
       *[other] { $n } lines of the output lead to no file
    }
list-outside =
    { $n ->
        [one] { $n } file left out: it is outside the limit, { $limit }. It is set by confine in the configuration (,c)
       *[other] { $n } files left out: they are outside the limit, { $limit }. It is set by confine in the configuration (,c)
    }
list-outside-too = { $what }. Also, { $also }
list-only = that only works in a list
list-shows-hidden = a list always shows hidden files
list-not-a-dir = a list is not a directory: nothing can be put in it
list-dropped =
    { $n ->
        [one] { $n } file out of the list, and left untouched
       *[other] { $n } files out of the list, and left untouched
    }
list-missing =
    { $n ->
        [one] { $path } is gone: nothing was touched
       *[other] { $n } are gone, such as { $path }: nothing was touched
    }
no-previous-dir = no previous directory
needs-name = “{ $name }” needs a name
one-target = “{ $name }” takes only one target
register-letter = a register is a letter
rename-many-editor = for several files, “rename” without a name opens the editor
rename-bad = “rename” needs a name, without “/”
usage-chmod = usage: chmod 755, or chmod u+x,go-w
bad-mode = “{ $text }” are not permissions
bad-sort = cannot sort by “{ $text }”
bad-focus = “focus { $text }”: use other, left or right
usage-mark = usage: mark letter [directory [file]]
list-marks = Marks
list-registers = Registers
list-messages = Messages
list-undo = Can be undone
list-commands = Commands
compare-no-args = “compare” compares the two panes: it takes no arguments
trash-unknown = “trash { $text }” does not exist: use trash empty
empty-no-args = “empty” takes no arguments
does-nothing-yet = “{ $name }” does nothing yet
busy-wait = an operation is running: wait for it to finish
needs-number = “{ $name }” needs a number
unknown-option = unknown option “{ $name }”
no-search = nothing to repeat: use :search
search-not-found = “{ $text }” not found
output-late = the output of “{ $title }” comes too late: discarded

## commands

cmd-cd = change directory
cmd-multiplexer = move to tuios, zellij or tmux
cmd-claude = let Claude see the pane, at the side
cmd-pwd = show the directory
cmd-mkdir = create directories
cmd-touch = create empty files
cmd-copy = copy elsewhere
cmd-compare = compare with the other pane
cmd-move = move elsewhere
cmd-delete = to the trash
cmd-rename = rename
cmd-chmod = change permissions
cmd-sort = sort the list
cmd-filter = filter the list
cmd-search = search the list
cmd-select = select
cmd-unselect = clear the selection
cmd-sync = take the other pane there
cmd-focus = change pane
cmd-mark = set a mark
cmd-marks = show the marks
cmd-registers = show the registers
cmd-tabnew = new tab
cmd-tabclose = close the tab
cmd-view = preview in the other pane
cmd-shell = open a shell
cmd-edit = edit
cmd-file = open with a program
cmd-trash = see or empty the trash
cmd-empty = empty the trash
cmd-jobs = operations panel
cmd-undolist = show what can be undone
cmd-messages = show the messages
cmd-back = back in history
cmd-forward = forward in history
cmd-set = change an option
cmd-help = help
cmd-reload = read the configuration again
cmd-q = close the tab or quit
cmd-qa = quit
cmd-wq = save and quit
cmd-x = save and quit

## keys

key-down = down
key-up = up
key-first-n = start, or position n
key-first = start
key-last-n = end, or position n
key-last = end
key-half-down = half a page down
key-page-down = page down
key-page-up = page up
key-find-next = next that begins with…
key-find-previous = previous that begins with…
key-find-again = repeat f/F
key-find-reverse = repeat f/F backwards
key-match-next = next match
key-match-previous = previous match
key-go-mark = go to mark…
key-parent = parent directory
key-open = enter or open
key-scroll-top = cursor at the top
key-scroll-middle = cursor in the middle
key-scroll-bottom = cursor at the bottom
key-set-mark = set mark…
key-back = back in history
key-forward = forward in history
key-cut = cut
key-copy = copy
key-delete-forever = delete forever
key-put = paste
key-put-move = move here
key-link-absolute = paste as absolute link
key-link-relative = paste as relative link
key-visual = visual selection
key-visual-again = repeat the last selection
key-toggle-mark = mark or unmark
key-undo = undo
key-redo = redo
key-repeat = repeat the last operation
key-rename = rename
key-rename-end = rename from the end
key-rename-start = rename from the start
key-rename-empty = rename from scratch
key-rename-stem = rename without the extension
key-hidden = show or hide hidden files
key-drop-entries = take out of the list
key-real-dir = go to the file's directory
key-parent-or-out = go up, or leave the list
key-filter = filter the list
key-fuzzy = fuzzy finder
key-command-line = command line
key-change-pane = change pane
key-pane-left = left pane
key-pane-right = right pane
key-pane-other = other pane
key-pane-jobs = operations panel
key-window-focus = to the window of Claude
key-window-place = window of Claude fixed or floating
key-shift = Shift
key-swap-panes = swap panes
key-one-pane = a single pane
key-two-panes = two panes
key-split-left = separator to the left
key-split-right = separator to the right
key-tab-new = new tab
key-tab-close = close the tab
key-tab-previous = previous tab
key-tab-next = next tab
key-view-dual = two-pane view
key-view-miller = Miller view
key-preview = show or hide the preview
key-sync-other = this directory in the other pane
key-sync-cursor = open in the other pane
key-sync-jump = open in the other pane and go there
key-yank-path = copy the path of the file
key-yank-dir = copy the directory path
key-shell = shell here
key-edit-beside = edit at the side
key-edit-tab = edit in a tab of the multiplexer
key-terminal = shell at the side or, with no multiplexer, new terminal
key-terminal-tab = shell in a tab of the multiplexer
key-sort-menu = sort menu
key-background = open in the background
key-dir-size = measure the size
key-edit-config = edit the configuration
key-wrap = line wrapping in the preview
key-view-file = view
key-edit-file = edit
key-copy-other = copy to the other pane
key-move-other = move to the other pane
key-make-dir = create directory
key-trash = delete to the trash
key-quit-save = quit and save the state
key-quit-discard = quit without saving
key-suspend = suspend
key-visual-end = end the selection
hint-register = choose the register
hint-register-add = add to the register
hint-first-char = first character of the name
hint-mark = mark
hint-cut-n = cut n files
hint-copy-n = copy n files
hint-delete-n = delete n files forever
sort-name = name
sort-iname = name (Aa)
sort-ext = extension
sort-size = size
sort-mtime = date
sort-original = original order

## command line, keys and macros

ex-no-mark = the name of the mark is missing
ex-no-number = a number is missing in the range
ex-ambiguous = “{ $text }” may be several commands
ex-no-command = the command is missing
ex-no-shell-command = the command is missing after !
shell-off = Shell commands are off. To use them, set shell = true in [behavior] (,c opens the configuration)
macro-typed = what you typed after the command would end up as code: to use %a like this, set shell = true in [behavior]
ex-trailing-backslash = there is a stray backslash at the end
ex-open-quote = a quote is not closed
key-unknown = unknown key “{ $text }”
key-empty = the shortcut is empty
key-digit = a shortcut cannot begin with a digit from 1 to 9: that is a count
macro-lone-percent = a lone “%”: use %% to write it
macro-unknown = there is no macro %{ $c }: %% writes a “%”
macro-shell-only = %m, %u and %i are for shell commands
macro-many-in-word = several files do not fit in a single word
macro-piped = macros are not expanded when a pipe feeds an interpreter
macro-eval = macros are not expanded next to eval, let, [[ or ((: they evaluate the names
macro-split-line = macros are not expanded in a command with lines split by \
macro-comment = macros are not expanded in a comment
macro-in-program = macros are not expanded inside a program: pass them as an argument
macro-double-quotes = macros cannot be expanded with "…" and $: use '…'
macro-backquotes = a macro cannot be expanded between ` `: use $( )
macro-heredoc = a macro cannot be expanded next to <<
macro-case = a macro cannot be expanded next to case inside $( )
macro-braces = a macro cannot be expanded next to ${"{"} {"}"}
macro-ansi-quotes = a macro cannot be expanded next to $' '
macro-arithmetic = a macro cannot be expanded in arithmetic
macro-as-program = a macro cannot be part of the program that runs
macro-evaluator = that program interprets its arguments again: it takes no macros
macro-index = macros are not expanded as an index

## screen

too-small = Terminal too small: { $width }×{ $height } needed
free-space = { $kind } · { $size } free
mode-normal = NORMAL
mode-visual = VISUAL
mode-filter = FILTER
mode-menu = MENU
mode-command = COMMAND
mode-find = FIND
mode-insert = INSERT
mode-question = QUESTION
mode-jobs = OPERATIONS
mode-comparing = COMPARING
mode-claude = CLAUDE
comparing = comparing contents… Esc cancels
loading = loading…
selected =
    { $n ->
        [one] { $n } selected
       *[other] { $n } selected
    }
marked =
    { $n ->
        [one] { $n } marked
       *[other] { $n } marked
    }
read-only-mark = read-only
empty = empty
all-filtered = nothing passes the filter
finder-hidden = with hidden
finder-busy = searching…
hints-more = { $title } · and { $n } more
sort-title = Order { $arrow }
sort-help = Enter chooses · r reverses
program-editor = editor
card-type = type
card-size = size
card-mode = mode
card-date = date
card-target = target
kind-fifo = pipe
kind-socket = socket
kind-device = device
kind-unknown = unknown type
kind-broken-link = broken link
kind-big-archive = big archive: enter it to see it
kind-image = image
kind-binary = binary
kind-empty-dir = empty directory
kind-empty-file = empty file
kind-not-file = no longer a file
viewer-slow = the viewer took too long
archive-too-many = the archive has too many members
archive-not-one = not an archive
archive-damaged = the archive is damaged or incomplete, or ferruxe cannot read it
archive-password = it is encrypted with a password, and ferruxe cannot open it
archive-method = ferruxe does not know that compression method
archive-memory = it takes too much memory to decompress it
archive-dangling-link = link to something that is not in the archive
archive-changed = the archive has changed
archive-not-file = not a file of the archive

## operations panel and conflicts

jobs-title = Operations
jobs-more = and { $n } more
state-queued = Queued
state-running = Running
state-paused = Paused
state-waiting = Conflict
state-syncing = To disk
state-done = Done
state-failed = With errors
state-cancelled = Cancelled
jobs-to-resolve = { $n } to resolve
jobs-errors =
    { $n ->
        [one] { $n } error
       *[other] { $n } errors
    }
jobs-syncing = copied, writing to the disk: do not unmount it
jobs-counting = { $done } · counting
errors-help = j k moves · Esc goes back
conflict-title = { $name } already exists
conflict-new = New:
conflict-old = Present:
conflict-newer = newer
conflict-directory = directory
conflict-help = Upper case: for all · Esc: decide later

## program

usage =
    Usage: ferruxe [options] [directory] [directory2]

    Without directories it goes back to the previous session.

      --config <file>       use this config.toml
      --cwd-file <file>     write the last directory there on exit
      --choose-file <file>  write there the file that is opened, and quit
      -h, --help            this help
      -V, --version         the version

    ferruxe import-vifmrc [path] [--write]
      Translates a vifmrc. Without --write it only shows the result and a report.
    ferruxe mcp [--socket <socket>]
      Connects Claude Code with a ferruxe where :claude on has been typed.
cli-unknown = unknown option: { $text }
cli-needs-file = { $name } needs a file
cli-import-one = import-vifmrc takes only one path
cli-import-options = import-vifmrc only takes --config and --write
cli-write = --write belongs to import-vifmrc
cli-mcp-options = mcp only takes --socket
cli-socket = --socket belongs to mcp
cli-two-dirs = two directories at most
app-no-thread = a thread cannot be created: { $why }
app-cwd = current directory: { $why }
app-state-damaged = unreadable saved state, set aside on exit: { $why }
state-content = its content is not understood
app-state-unsaved = the state could not be saved: { $why }
app-paste-ignored = what is pasted is ignored outside a text
app-clipboard = clipboard: { $why }
app-names = list of names: { $why }
app-terminal = terminal: { $why }
app-command-ended = the command ended with { $status }
app-named-ended = “{ $title }” ended with { $status }
app-program-ended = the program ended with { $status }
exit-code = code { $n }
exit-signal = signal { $n }
app-set-terminal = set $TERMINAL to use ,t outside a multiplexer
app-not-found = { $name } not found
press-a-key = Press a key to go back to ferruxe

## configuration

config-asked = The file of --config cannot be used: { $what }
config-defaults = { $what }. The defaults are used
config-theme = the theme cannot be read: { $why }
toml-twice = it is already defined above
toml-equals = there is an extra “=”
toml-comma-extra = there is an extra comma
toml-comma-missing = a comma is missing
toml-no-value = the value is missing: it is written “key = value”
toml-quotes = the value is missing, or it is a text without quotes
toml-escape = “\” does not take what follows it: for a backslash, “\\”, or put the text in single quotes
toml-unclosed = a bracket or a brace is not closed
toml-extra = there is something extra in the line
toml-key = wrong key: letters, numbers, “-” and “_”, or in quotes
toml-number = wrong number
toml-boolean = it can only be true or false
toml-text = text that is not closed, or with a character that is not allowed
toml-other = it is not valid TOML
config-mark-path = a mark needs an absolute path
config-mark-letter = a mark is a single letter, a-z or A-Z
config-key = shortcut “{ $keys }”: { $why }
config-icon-type = “type” is dir, exe, reg or link
config-icon = an icon is a single character, one column wide
config-icon-glob = the pattern “{ $glob }” is not valid
config-miller = “miller” needs three positive integers
config-theme-name = a theme is a name, not a path
config-time = “{ $format }” is not a date format of strftime
config-rule = a rule needs “match” and “run”
config-color = a color is written “#rrggbb”
config-unknown = there is no “{ $name }”; allowed: { $valid }
config-expects = “{ $name }” expects { $what }
config-a-table = a table
config-a-list = a list
config-a-text = a text
config-a-boolean = true or false
config-an-integer = an integer between { $min } and { $max }
config-confine = “confine”: { $why }. It has to be the absolute path of a directory that exists: “readlink -f directory” writes it
config-confine-empty = it is empty
config-confine-relative = “{ $text }” is not an absolute path
config-confine-dots = “{ $text }” has “..” in it
config-confine-type = it is not a text
config-confine-broken = with this error nobody knows what limit it sets: { $why }
config-confine-kept = The limit is still the previous one, { $limit }. { $what }
config-confine-none = There is still no limit. { $what }

## import-vifmrc

import-missing = Not translated ({ $n }):
import-changed = Translated with changes ({ $n }):
import-factory = Already so by default ({ $n }):
import-line = line { $n }: { $text }
import-header = Generated by ferruxe import-vifmrc.
import-overwrite = { $path } already exists. Overwrite it? [{ $key }/N]
import-yes = yes
import-dry = Nothing was written. With --write it is saved in { $path }.
import-untouched = { $path } was not touched.
import-written = { $path } written.
import-no-command = ferruxe has no such command in its configuration
import-mark-file = the mark leads to the directory, not to the file
import-mark-form = a mark is a letter, a-z or A-Z, and a path
import-no-theme = ferruxe has no theme with that name
import-condition = the condition cannot be judged without running something
import-in-unknown-if = it is in an “if” whose condition cannot be judged
import-in-false-if = it is in a branch of an “if” that does not hold on this machine
import-key-no-action = what the shortcut does is missing
import-key-unknown = ferruxe does not know that key
import-key-same = the same shortcut by default
import-shell-off = it opens a shell, which is off by default: to use it, set shell = true in [behavior]
import-key-command = ferruxe does not understand that command
import-key-keys = ferruxe does not know one of those keys
import-command-empty = the command has no definition
import-command-finder = it is a fuzzy finder: ferruxe has its own, on “/”
import-command-replaced = a later definition with the same name replaces it
import-command-twice = defined twice: the last one stays
import-command-wrong = ferruxe does not understand it: { $why }
import-rule-empty = the patterns or the program are missing
import-rule-images = ferruxe already draws images: delete this rule to see them
import-rule-all = ferruxe already colors text and draws images: this rule hides that
import-rule-mount = ferruxe does not mount archives or remote systems
import-rule-status = there is no %S: the output is read before coming back
import-rule-mark = { $mark } is removed: it is not needed
import-rule-absent = “{ $name }” is not installed: the rule stays inactive
import-syscalls = ferruxe copies and deletes by itself
import-sortnumbers = names are sorted with their numbers in order
import-smartcase = searches use smartcase
import-links = entering a link does not resolve its target
import-hlsearch = matches are not highlighted
import-runexec = Enter does not run files
import-wildmenu = the command line completes in a window
import-classify-empty = “classify” without a value
import-trashdir = ferruxe uses the trash of the desktop, that of XDG
import-no-option = ferruxe has no such option
import-miller = lsize, csize or rsize is missing
import-no-columns = none of those columns exists in ferruxe
import-column-widths = ferruxe decides the widths of the columns
import-icon-unclear = it is not understood
import-icon-regex = regular expressions do not work for icons
import-icon-parent = ferruxe does not show the “..” entry
import-icon-type = there are no icons for that type
import-icon-suffix = ferruxe does not add suffixes to names

# Claude
claude-dir-not-ours = the directory of the socket is not yours or is not a directory
claude-went = Claude: to { $path }
claude-marked =
    { $n ->
        [0] Claude: marks removed
        [one] Claude: { $n } file marked
       *[other] Claude: { $n } files marked
    }
claude-listed =
    { $n ->
        [one] Claude: { $title }, { $n } file
       *[other] Claude: { $title }, { $n } files
    }
claude-key-dropped = Claude has just changed the pane: key discarded
claude-practice = Claude: directory to practise in, { $path }
claude-practice-kept = { $path } is kept: it has something that is not from the course
ask-claude = Let Claude see what is on the screen? The names, sizes and dates that it looks at leave this machine for Anthropic. What is in the files does not. It cannot change or open anything. In Claude Code, a line that starts with “!” runs a shell command, even if ferruxe has them turned off
claude-usage = usage: claude [course|on|off]
claude-missing = “claude” is not found: install Claude Code and try again
claude-no-runtime = XDG_RUNTIME_DIR is missing, and that is where ferruxe would listen
claude-on = Claude can connect. :claude off turns it off
claude-off = Claude disconnected
claude-not-on = Claude was not connected
claude-already = Claude is already connected
claude-opened = opening Claude Code…
claude-not-listening = Claude cannot connect: { $why }
claude-not-opened = Claude Code could not be opened with { $name }: { $why }. ferruxe is still listening; :claude off turns it off
claude-path = Claude Code does not take this path, that is not UTF-8: { $path }
claude-updated = ferruxe has been updated: close it and open it to use Claude
config-claude-open = open must have %s once, on its own and without quotes: Claude Code goes there
config-claude-model = model must be a model of Claude Code, such as haiku, sonnet or opus
beside-directories = directories are not opened in the editor
beside-silent = nvim does not answer: it may be waiting for you
beside-failed = { $name } has not opened it: { $why }
fragile-copy = If the connection is lost, this copy is cut short. To avoid it, cancel it, type :multiplexer and repeat it.
fragile-move = If the connection is lost, this move is cut short. To avoid it, cancel it, type :multiplexer and repeat it.
multiplexer-usage = type :multiplexer, or with one of these: tuios, zellij or tmux
multiplexer-choosing = with --choose-file, ferruxe does not move to a multiplexer
multiplexer-inside = ferruxe is already in { $name }
multiplexer-missing = { $name } is not installed
multiplexer-none = none is installed: tuios, zellij or tmux
multiplexer-busy = I can't move to { $name } with operations under way: they would be cut short. Wait for them to end or cancel them (Ctrl-w j and dd), and repeat :multiplexer.
multiplexer-claude-busy = I can't move to { $name } while Claude is working: it would be cut short. Wait for it to end, and repeat :multiplexer.
multiplexer-failed = { $name } could not be opened: { $why }
multiplexer-updated = ferruxe has been updated: close it and open it before moving it to a multiplexer
multiplexer-left = ferruxe is still open in { $name }. To come back: { $command }
multiplexer-arrived = In { $name }. If you lose it: { $command }
multiplexer-nobody = ferruxe did not get to open there
window-none = Claude is not open: :claude opens it
window-elsewhere = Claude is in the window that “open” of [claude] gives: :claude opens it
window-hidden = Claude is hidden: { $key } shows it
window-no-room = there is no room to keep it fixed: it floats until there is
window-one-pane = with one pane there is nowhere to fix it: it goes on floating
window-no-suspend = Ctrl-z would suspend Claude Code and freeze its window: it is not sent
window-asks = ferruxe is asking something: { $key } to answer
window-ended = Claude (ended)
claude-not-started = could not open Claude Code: { $why }. ferruxe is still listening; :claude off stops it
claude-course-inside = Claude is already open: type /ferruxe:cursillo to it
window-hide = hide
window-hide-back = hide and go back to the files
window-fix = fix
window-files = files
window-enter = enter
window-close = close
window-any-key = any key closes it
window-working = Claude is working
window-waiting = ● Claude is waiting
window-show = show
config-claude-toggle = toggle must be a single key, with Ctrl or Alt, or a function key. Ctrl-c, d, h, i, j, m, w, z and [ cannot be used
config-claude-taken = { $keys } will not be used: it begins with the key that shows and hides Claude, which toggle in [claude] changes
config-claude-multiplexer = multiplexer is no longer needed: Claude opens in a window of its own, inside ferruxe
claude-pick-title = Claude for ferruxe
claude-pick-haiku = fast and light: questions, simple searches
claude-pick-sonnet = balanced: the course and everyday use
claude-pick-opus = complicated searches and questions
claude-pick-own = The one you already use in Claude Code
claude-pick-effort = Effort
claude-pick-help = j/k model · h/l effort · Enter
claude-pick-help-model = j/k model · Enter
claude-effort-low = low
claude-effort-medium = medium
claude-effort-high = high
claude-effort-xhigh = very high
claude-effort-max = maximum
claude-effort-own = the one you already use
claude-welcome = Claude Code will help you use ferruxe
claude-welcome-keys = To read back: Ctrl-o (q to leave). For more keys, just ask it
claude-welcome-course = Course: /ferruxe:cursillo here, or :claude course in ferruxe
