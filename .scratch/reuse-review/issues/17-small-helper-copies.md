# 17: Small helper copies (mechanical)

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Still present although lib-over-handwritten 11 / solid-kiss 13 are resolved:
- `now_ms` ×4: activity.rs:53, mcp/logbuf.rs:110, device/adb.rs:917, devices/mod.rs:890
- archives.rs:488-508 `escape`/`unescape` = `config_file::esc`/`unesc` (config_file.rs:40/45)
- shell single-quote ×4: log_core remote/command.rs:9, log_core adb/sync.rs:148, term_shell.rs:88, devices/files_view.rs:162
- HOME / `~`: live/terminal.rs:68 `home()` (falls back to ".", no callers?), log_core terminal/session.rs:928, terminal/source.rs:148, mcp/groups.rs:191 — use `fs_util::home_dir` / `local_path::expand_tilde`; path→`~` ×3 (`picker::tilde`, `terminal/source::tilde`, `terminal.rs::prompt_dir`)
- middle ellipsis ×2 in terminal.rs (174 `prompt_name`, 236-255 `prompt_dir`)
- UTF-16→byte offset: marks.rs:522, pretty.rs:224
- `otel_tab::duration_text` (:101, ns) vs `duration_fmt::format_duration` (ms): add a below-1 ms branch, delete the copy
- forward-only wrappers of `picker::downloads_dir`: live/mod.rs:2106, devices/mod.rs:1026
- "next free name" ×7: at least `commands/mod.rs:268 free_name` onto `device/store::free_name_by`
- tests: 31 `std::env::temp_dir()` in 26 files → `tempfile` as dev-dependency (log_core already uses it)

- [ ] Each item has one home; copies deleted; tests of the touched modules green
