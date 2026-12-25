# 03: The Command Palette finds Log Spaces and Recent Opens

Status: done
Type: task
Blocked by: none

**Problem:** the palette finds commands and settings only. Going to a log by name means the sidebar or the Open picker. Its button in the title bar is the bare text `⇧⌘P`, which tells a new user nothing.

**What to build:**

*The button*
- `Lucide::TextSearch` (the palette's icon in `CONTEXT.md`) before the shortcut. With no shortcut set: the icon and "Commands", as today. Same place, tooltip "Command Palette".

*The rows*
- Typing also finds Log Spaces, under "Log Spaces", and Recent Opens, under "Recent". Same matching as commands: every typed word, anywhere in the name, any case.
- Order of the groups: Log Spaces, commands, Settings, Recent.
- At most 5 Log Spaces and 5 Recent Opens, so commands stay in sight.
- With an empty field nothing changes: "Recently used", then "All commands".
- A Log Space's row: its icon, its name, "Live" or its number of files. Enter shows its tab, opening it when it has none.
- A Recent Open's row: its name, its verb (Open or Follow), and its Device or folder. Enter does what one click in the picker's Recent does (`open_picker::reopen`).
- A Recent Open that went into a Log Space already listed above is left out: one log, one row.

**Watch out:**
- `reopen` does not check what the `workspace.open_recent` Command checks (Device connected, files still there). Share that check; when it fails the status bar says why.
- Layers (ADR-0048): the palette knows no feature (`shell/registry.rs`). Log Spaces and Recent Opens come to it as rows with an action, handed over by the window, not by importing `spaces` and `live`.
- "Recently used" keeps commands only.
- The foot counts commands, and "Search settings for …" shows when no command matches: a matching Log Space must not hide it wrongly or break the count.

- [x] Headless: part of a Log Space's name and Enter shows its tab, open before or not
- [x] Headless: a Recent Open of a local file opens it; one of a Device not connected says so and opens nothing
- [x] Headless: "err" with a Log Space named "Checkout errors" lists it and "Navigate: Next Error"
- [x] Headless: the empty field lists what it did before
- [x] `views/palette.rs` and `views/palette_scope.rs` pass; `registry_order.txt` is unchanged
- [x] `openspec/specs/command-palette/spec.md` and **Command Palette** in `CONTEXT.md` updated

## Comments

2026-12-25. In main (cbb13d3a). Tests: `views/palette.rs`. A "Commands" heading shows only under a Log Spaces group. In Settings the settings still come before the commands.
