# 13: Files from Finder/Explorer: `next_open_files` + `fileTypes`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

main.rs:16 reads only `args_os().nth(1)`. On macOS, double-click / Open With / drop on the Dock icon never arrive on argv, so they cannot reach the app. nsh-core `element::next_open_files()` (element/ambient.rs:1180) delivers them when `nsh.json` declares `"fileTypes"`; `next_second_instance()` (:1206) + `"singleInstance": true` hands a second launch to the running app (Windows/Linux).

**Owner decides:** which file types (`.log`, `.txt`, archives?) and whether single instance is wanted (today a second window refusing the same Remote Cache is the rule).

- [ ] Decision; `fileTypes` declared; opened files go to `set_open_path` / a new tab

## Decision (2026-12-20, owner: follow the widely adopted standard)

- Declare `"fileTypes"` in `nsh.json` for `log` (text/x-log) and `txt` (text/plain) with role **viewer** (nsh default): the app shows in Open With and accepts drops on its icon but does **not** claim to be the default handler (what log viewers such as Console, Klogg, glogg do). Archives (`gz`, `zip`) too, as viewer, since the app opens them.
- `"singleInstance": true`: a document app opens files in the running instance (macOS always does; on Windows/Linux this is what VS Code, Notepad++, Klogg do). `next_second_instance()` and `next_open_files()` open each file in a new tab of the front window. This replaces "refuse a second window on the same Remote Cache" for normal launches; keep that guard for a forced second process.
- argv stays the fallback (`log_nsh <file>`).

Type is now AFK.
