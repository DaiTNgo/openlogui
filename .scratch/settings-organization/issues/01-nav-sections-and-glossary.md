# 01: The page list in two sections, and CONTEXT.md names the real pages

**What to build:** The left list of Settings shows two captioned sections: **Preferences** (Appearance, Log view, Live files, Devices, Performance, Agents) and **Libraries** (Keymap, Log Formats, Plugins). The Settings entry of CONTEXT.md lists the pages as they are.

**Blocked by:** 02, 03 (the page names), 08

**Status:** ready-for-human

Found by reading `settings/page.rs` `nav` and `prefs.rs` `SetPage`.

- `nav` draws `SetPage::ALL` as one list. A preference page has rows with ↺ and a blue dot (`page_changed`); Keymap, Log Formats and Plugins are tables with their own controls and never show the dot. Same list, two kinds of page.
- CONTEXT.md, **Settings**: "Its pages are Appearance, Log view, Live & remote, Memory, Agents, Keymap, Log Formats and Terminal commands." Plugins is missing (added 2026-12-19).
- Section captions are the pattern of macOS System Settings and VS Code's Settings tree (group, then page); no new idea for the user.

- [ ] `SetPage` gets a `section()` (Preferences / Libraries); `nav` draws a small caption before each section
- [ ] Keyboard and test ids unchanged (`set-page-<id>`)
- [ ] The footer sentence ("A blue dot marks a value you changed…") says "preferences"
- [ ] CONTEXT.md **Settings** lists the pages and the two sections
- [ ] A harness test: the nav shows both captions and every page once

## Comments

2026-12-22: implemented on branch `claude/settings-organization`; not compiled, not tested, not merged into main.
