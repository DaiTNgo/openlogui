# Settings organization review (2026-12-21)

Status: needs-triage

Review of the Settings tab (`crates/log_nsh/src/settings/`, `log_core/src/prefs.rs`, the pages `formats/plugins_page.rs`, `terminal/console.rs` `settings_page`, `diagnostics/save.rs` `settings_block`): is each setting on the page whose purpose it serves, and does the tab say what each page is for?

Read only: no code changed, nothing run in the app. Compared with CONTEXT.md (Settings, Data Font, Keymap, MCP Server…) and the decisions in memory (one place per function; no row that duplicates a visible control; follow widely adopted standards).

## What is there now

Nine pages in one flat list (`SetPage::ALL`): Appearance (5 rows + Theme notes + Diagnostics block), Log view (8), Live & remote (14, four groups), Memory (3), Agents (4 rows + server block), Keymap, Log Formats, Plugins, Terminal commands. 31 rows in `prefs::DEFS`.

## What is wrong, by purpose

1. The list mixes **preferences** (rows with a default, ↺ and a blue dot) with **libraries** (Keymap, Log Formats, Plugins: tables you edit) and a **link card** (Terminal commands). Nothing in the list says which is which, and CONTEXT.md's Settings entry lists eight pages — Plugins is missing. → 01, 08
2. **Live & remote** is a grab bag: file-reading limits, Device Files behaviour (download folder, Follow from Files, copies at once, Editor) and ADB (program, port of *This Computer's* server, not remote at all). → 02
3. **Appearance** carries things that are not appearance: Performance Monitor (a row) and Diagnostics (a block with its own switch). **Memory** is three rows. → 03
4. Two rows say "Kept now; this build does not use it yet": one is wrong (Warm Tab Budget is read), one is true (Time histogram). A setting that does nothing should not be on the page. → 04
5. **Log view** is eight unrelated switches in one list; the Appearance page has a row called "Appearance". → 05
6. **Agents**: Port is last, the server's address is far below the switch, and the three permission switches do not show that they depend on each other. → 06
7. **Search** finds only the 31 rows; its empty text sends the user to the Keymap page by hand. → 07

## Proposed shape (accepted by the user, 2026-12-21)

```
Preferences                         Libraries
  Appearance (4)                      Keymap
  Log view (5)                        Log Formats
  Files and memory (5)                Plugins
  Devices (4)
  Agents (4)
```

22 rows, down from 31; 5 preference pages, down from 6 (a Performance page was proposed first and dropped: Memory left with two rows joins Files and memory). Every setting is one global value (see `research-shared-settings.md`).

- Appearance: Theme, Light or dark, Data Font, Data Font Size.
- Log view: Colors (Syntax Color, Value Colors, Search Highlight) · Rows (Density, Time Gap).
- Files and memory: Remote files (Live Window, Full Read Limit) · Live Globs (Files per Live Glob) · Memory and disk (Warm Tab Budget, Index Cache Limit; 0 = cache off).
- Devices: Device Files (Download folder, Editor) · ADB (ADB program, adb server port).
- Agents: MCP Server (+ address, Copy config, Port), Allow control, Allow devices.
- Terminal commands: no page (08).

Removed: Time histogram, Pretty, Source Column, Performance Monitor, Diagnostics block and "Include full paths", Index Cache switch, Load More Step, Look for new files every, Files copied at once, Follow from Files (ticket 10).

Keys in `settings.tsv` stay readable; a removed key is ignored.

## Tickets

| # | What | Status |
|---|---|---|
| 01 | Nav in two sections (Preferences, Libraries); CONTEXT.md Settings lists the real pages | needs-triage |
| 02 | Split "Live & remote" into Files and memory and Devices | needs-triage |
| 03 | Memory joins Files and memory; Performance Monitor and Diagnostics leave Appearance (removed by 10) | needs-triage |
| 04 | No row for a setting the build does not use; fix the wrong `live: false` of Warm Tab Budget | needs-triage |
| 05 | Log view in captioned groups; the "Appearance" row inside Appearance renamed; shorter help | needs-triage |
| 06 | Agents: order, Port beside the switch, address under it, permissions shown as a chain | needs-triage |
| 07 | Search covers Keymap commands, Log Formats and Plugins | needs-triage |
| 08 | Remove the Terminal commands page (a link card); its file errors move to the Commands dock | needs-triage |
| 09 | One definition per setting, several surfaces, one global value (no overrides) | needs-triage |
| 10 | Remove nine settings and fix their values or surfaces | needs-triage |

Order: 02 and 03 first (they move rows), then 01 (nav), 05, 06; 04, 07, 08 are independent. 02, 03, 05 and 06 all edit `prefs::DEFS` and `SetPage`: one writer at a time.

Amended 2026-12-21 after the user accepted the mockup: 02 and 03 now end in "Files and memory" (no Performance page); 10 removes the rows they would have moved.
