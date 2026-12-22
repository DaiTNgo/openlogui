# 08: Remove the Terminal commands page; its file errors move to the Commands dock

**What to build:** Settings has no "Terminal commands" page. Terminal Commands are managed in their dock (already the case); what only this page did moves there.

**Blocked by:** None

**Status:** ready-for-human

Found by reading `terminal/console.rs:666` `settings_page`.

- The page is a card "Terminal Commands have their own dock" with a button "Open the Commands dock", a link "Open .logviewer/commands.toml", and the list of files that could not be read (`l.errors`). It sets nothing: no row, no ↺, no dot. A page whose content is a signpost.
- The shortcuts of Terminal Commands are in Keymap (the card says so); the dock runs, pins, shares and edits them.
- What would be lost: the **read errors** of `commands.toml` and the link that opens the file. Both belong where the commands are listed (a Commands dock line "1 file could not be read — Open"), not in Settings.
- Same rule as ADR "one place per function": the Commands dock is that place.

- [ ] The page, `SetPage::Terminal` (id `cmds`) and `copy::about` entry removed; the nav loses the row
- [ ] The Commands dock shows file read errors and "Open commands.toml" when there are any (or always, in its ⋯ menu)
- [ ] Keymap page's intro mentions that Terminal Commands' shortcuts are listed there
- [ ] `tests/terminal_commands/commands.rs` / `tests/views/settings.rs` updated; CONTEXT.md **Settings** loses "Terminal commands" (see 01)

## Comments

2026-12-22: implemented on branch `claude/settings-organization`; not compiled, not tested, not merged into main.
