# 04: The order of pages after a restart

Status: done
Type: task
Blocked by: 01

**Problem:** the tabs of Log Spaces and Compare tabs come back after a restart; Settings, Device, Command and Log Format tabs do not. The order of the Log Space tabs is kept. That of Compare tabs is not: they are saved from `cmp.specs` (`spaces/entry.rs:899`), which a drag does not reorder, and they come back after all Log Space tabs.

**Decide:**

- **A. Keep the order in `spaces.json`** (proposed): one more field with the keys of the tabs that come back; an older file without it reads as today.
- **B. Leave it**, and say in `CONTEXT.md` that a page's place is for the session.

- [x] A Compare tab dragged before a Log Space's tab is there after a restart (A)

## Comments

2026-12-25: the user chose A. `SpacesFile::tab_order` (`KeptTab`: a Log Space's tab or a Compare's) is written while a Compare tab is open and a tab was dragged; `shell::tab_order::restore` puts it back. An older file reads as before. Test: `compare_tabs_come_back_where_they_were_dragged`.
