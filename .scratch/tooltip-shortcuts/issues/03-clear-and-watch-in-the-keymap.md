# 03: Clear and Watch can be given a Shortcut

Status: done
Type: task
Blocked by: 01

`live.clear` and `live.watch` are in the Command Palette but not in `log_core::keymap::Command`. So "Change shortcut" on their rows only answers "That command has no shortcut to change here." (`settings/jump.rs`).

- Add both to the Keymap with **no default Shortcut**. VS Code's key to clear a terminal is ⌘K, which is the Command Palette here (ADR-0053), and Clear should not run by a slip.
- Their buttons (`live/ui.rs:63`, `:478`) use `Btn::command`, so a key the user sets shows in the tooltip. Watch's text is bound and `tip` is static: `tooltip_text` takes `name` only after `title`, so an empty `title` must not win.
- Update the Keymap tests that count the Commands (`Command::ALL` is 61).

## Comments

2026-12-26. Done. `tests/live/live_watch.rs` gives Watch a Shortcut in `keymap.json`, reads it in the tooltip and runs it by key. Clear has no test of a Shortcut given by the user. Not looked at in the running app.
