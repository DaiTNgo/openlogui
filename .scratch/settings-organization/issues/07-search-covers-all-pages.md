# 07: Search settings covers Keymap commands, Log Formats and Plugins

**What to build:** "Search settings" finds what a user would call a setting on any page, not only the 31 preference rows.

**Blocked by:** None

**Status:** ready-for-human

Found by reading `prefs::search` (`prefs.rs:206`: label, help, place of `DEFS` only) and `settings/page.rs` `rows`.

- Typing "shortcut", "format", "plugin", "theme folder" or a Command name finds nothing, or finds one unrelated row. The empty text says: "No setting matches “x”. Try a Keymap command name in the Keymap page." — it sends the user to do the search by hand on another page, where a search box already exists (`keys-search`).
- While a search is active the nav shows no page selected and the page title is "Search"; results from Keymap would need their Shortcut control inside a result row.
- A light version is enough: a result for a Keymap command, Log Format or Plugin is **a link row** (name, its page, "Open") that goes to that page with its own search filled in (`keys_q`). No control is duplicated in the results.

- [ ] Search also matches the Command names (from `log_core::keymap`), Log Format names, installed Plugin names; each is one link row under a "Keymap" / "Log Formats" / "Plugins" caption
- [ ] A link row opens the page and, for Keymap, puts the text in `keys_q`
- [ ] The empty message no longer tells the user to go and search elsewhere
- [ ] Tests: a Command name finds a row; Enter or a click opens the Keymap page filtered

## Comments

2026-12-22: implemented on branch `claude/settings-organization`; not compiled, not tested, not merged into main.
