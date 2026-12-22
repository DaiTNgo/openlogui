# 10: Remove nine settings

**What to build:** The rows below leave Settings (`prefs::DEFS`). Each keeps working through the place named, or becomes a fixed value. Accepted by the user with the mockup on 2026-12-21 (31 → 22 rows).

**Blocked by:** None (02, 03 and 09 read the new list)

**Status:** ready-for-human

| Row (key) | After removal |
|---|---|
| Time histogram (`timeHistogram`) | gone; nothing reads it. The agent mapping `view.toggle_histogram` → `settings.set timeHistogram` (`tests/terminal_commands/agent_commands.rs:142`) goes with it |
| Pretty (`inspectorPretty`) | only the switch in the Inspector header, still remembered app-wide |
| Source Column (`sourceCol`) | only the Columns panel switch; the default stays "on from two files up" (decision 2026-12-12) |
| Performance Monitor (`perfMonitor`) | `NSH_FPS` and the Palette command; the pill and panel stay. Its value is no longer persisted, or becomes a session toggle: decide when implementing |
| Diagnostics block, "Include full paths" | the Palette command `diagnostics.save` (`SAVE_ARGS` already holds the paths choice) |
| Index Cache (`indexCache`) | Index Cache Limit; 0 MB turns the cache off and deletes kept indexes (as the switch did) |
| Load More Step (`loadMore`) | fixed 10,000 lines |
| Look for new files every (`globScan`) | fixed 5 s |
| Files copied at once (`xferAtOnce`) | fixed 4 |
| Follow from Files (`filesFollow`) | asked on use: the Follow menu of Device Files offers "New Live Log Space" and "The open Live Log Space of this Device"; the last choice is not remembered |

Notes from reading the code, to check when implementing:

- Users who changed a removed key: the value is ignored; Load More Step, Look for new files and Files copied at once change behavior for them. Say so in the release note.
- `settings.tsv` with an unknown key must still load (verify `Prefs::load`); agents' `settings.set` is built on `DEFS` (`mcp/gate.rs:112`), so a removed key must answer "unknown setting", not panic.
- Tests that seed removed keys (`live_dormant_cache.rs:76` sets `loadMore`): switch them to the constant.
- 4 says "no row that does nothing" and 09 lists the surfaces left; after this ticket `also_at` is needed only for Density, Search Highlight and Time Gap.

- [ ] Nine rows (twelve keys with the three constants) removed from `DEFS`; `DEFS` length and the Settings tests updated
- [ ] Constants named once (`LOAD_MORE_STEP`, `GLOB_SCAN`, `XFER_AT_ONCE`) where the keys were read
- [ ] Follow menu entries in Device Files, with a test for each
- [ ] Index Cache Limit 0 = off, with the help text said
- [ ] Palette commands for Performance Monitor and Diagnostics still work without the Settings rows
- [ ] An old `settings.tsv` with the removed keys loads and the app starts
- [ ] CONTEXT.md entries that cite a removed setting (Index Cache "a switch in Settings", L20 "app-wide settings", Source column) corrected

## Comments

2026-12-22: implemented on branch `claude/settings-organization`; not compiled, not tested, not merged into main.
