# 18: Mac key signs still hard-coded in a few labels

Status: resolved (unit tests pass, not run on Windows)
Priority: low

**Problem:** Left over from ticket 01, shown as they are on Windows and Linux:

- `terminal/input.rs:24` and `live/terminal_panel.rs:364`: "Stop what runs · ⌃C"
- `live/terminal_panel.rs:365`: "Hide, the shell lives on · ⌃`" (also ignores a key the user changed)
- `compare/view.rs:331`: `⇧N` (`view/bar.rs` already writes Shift+Enter through `shortcut_label`)
- `log_core/src/view_settings.rs:303`: "paste with ⌘V" in the copied view settings, which people send to each other: name both keys or none

**What to build:** `kit::key_label(…)` for the fixed keys, the Keymap's label for `terminal.toggle`. Add a check to `scripts/check_layout.sh` or a test, so `⌘ ⌥ ⌃ ⇧` in a string outside tests and the Widget Book fails.

- [ ] The labels above read `Ctrl+C`, ``Ctrl+` ``, `Shift+N` on Windows
- [x] macOS labels unchanged; old copied view settings still paste

Found by reading the source on 2026-12-25; not reproduced on Windows.

**Done 2026-12-25:** Labels go through `kit::key_label` / the Keymap; the copied view settings name no key. Guard: `scripts/check_key_signs.py`, run by `check_layout.sh`; a line that needs a sign says `// key-sign-ok: <reason>`. It also found `⌘Z` in the `get_state` description (now "Undo"). Unit tests take the platform as a parameter; nothing was run on Windows, so the boxes left open need a look there.
