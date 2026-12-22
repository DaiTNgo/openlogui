# 02: Split "Live & remote" into Live files and Devices

**What to build:** Two pages in place of one. **Live files** keeps what limits how much of a file the app reads; **Devices** gets what is about reaching and using a Device (and the adb server).

**Blocked by:** None

**Status:** ready-for-human

Found by reading `prefs.rs` `DEFS`. The page has 14 rows and four captions (Live files, Live Globs, Devices, ADB); the label "remote" is wrong for three of them.

| Row | Today | Goes to |
|---|---|---|
| Live Window, Load More Step, Full Read Limit | Live & remote › Live files | Live files |
| Files per Live Glob, Look for new files every | › Live Globs | Live files (caption "Live Globs") |
| Download folder, Follow from Files, Files copied at once, Editor | › Devices (place "Device Files" ×4) | Devices (caption "Device Files") |
| ADB program, adb server port | › ADB (place "ADB Devices", "ADB Devices on This Computer") | Devices (caption "ADB") |

- "adb server port" is the port of **This Computer's** server (CONTEXT.md: This Computer is not a Device). A page named "remote" hides it from the person looking for it.
- The page's description says "How much of each remote file the app keeps and reads. One value for the whole app." — true only of the first five rows.
- Settings keys stay; only `Def.page` and `SetPage` change (`SetPage::Live` keeps id `live`, new `SetPage::Devices` id `devices`).

- [ ] `SetPage::Devices` added; the six rows move; groups renamed as in the table
- [ ] Page labels "Live files" and "Devices"; `copy::about` for both says what the page is for in one sentence
- [ ] Code that opens a page by id (`SetPage::ALL.find(id == …)`) still works; the Agents link in Device Settings (`devices/settings/meta.rs:132`) untouched
- [ ] `tests/views/settings.rs` and any test that clicks `set-page-live` for Download folder / Editor / ADB updated
- [ ] The doc comments that say "Settings › Live & remote › Devices / ADB" (`prefs.rs`, `live/held/limits.rs`) follow

## Comments

Amended 2026-12-21: the first page is named **Files and memory** and also takes the three Memory rows (Warm Tab Budget, Index Cache Limit; Index Cache switch goes, ticket 10). Devices keeps Download folder, Editor, ADB program, adb server port; Files copied at once and Follow from Files go (10). `SetPage::Live` is renamed `Files` (id `files`, old id `live` still opens it).

## Comments

2026-12-22: implemented on branch `claude/settings-organization`; not compiled, not tested, not merged into main.
