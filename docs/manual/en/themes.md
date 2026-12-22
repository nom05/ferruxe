# Themes

## Making a theme

1. Create `~/.config/ferruxe/themes/mine.toml` with the colors you want to change.
   Those that are missing come from the default theme.
2. Put its name in the configuration:

```toml
[ui]
theme = "mine"
```

An example:

```toml
# themes/mine.toml
background = "#000000"
directory = "#87afff"
cursor_bg = "#5f5faf"
```

## The colors

| Name | Where it is used |
| --- | --- |
| `background`, `text` | Background and text |
| `secondary` | Secondary text |
| `border`, `border_active` | Frame of the panes and of the active pane |
| `bar` | Status bar |
| `cursor_bg`, `cursor_fg` | Background and text of the cursor |
| `selection` | Background of what is selected |
| `directory`, `executable`, `link` | Directories, executables and links |
| `media`, `archive` | Images, video and sound; archives |
| `mode_normal`, `mode_visual`, `mode_search` | The mode, in the bar |
| `pending` | The command in progress and the operations |
| `error` | Errors |

They are written like `"#5fafd7"`. If the terminal has no true color, the closest
of the 256 is used.

## Without colors

With the `NO_COLOR` variable, ferruxe only uses bold, underline and reverse.
