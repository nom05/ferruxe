# Release notes

To paste at the top of the draft release, above the notes that GitHub generates.

## Next version

**Shell commands are now off by default.** If you use `:!`, `:!!`, `s`, `:shell`
or `,t`, add this to your `config.toml` (`,c` opens it) to keep them:

```toml
[behavior]
shell = true
```

With the default, `shell = false`, nothing you type reaches a shell as code. Your
own commands, key bindings and opening and preview rules keep working, with one
change: what you type after one of your commands (`%a`) is passed as words, so it
cannot add a command or an option, and a command such as `vim "+grep %a"` needs
`shell = true`.
