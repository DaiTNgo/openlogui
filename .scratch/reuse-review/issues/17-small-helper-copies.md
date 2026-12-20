# 17: Small helper copies (mechanical)

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

Still present although lib-over-handwritten 11 / solid-kiss 13 are resolved:
- [x] `now_ms` ×4: activity.rs:53, mcp/logbuf.rs:110, device/adb.rs:917, devices/mod.rs:890
- [x] archives.rs:488-508 `escape`/`unescape` = `config_file::esc`/`unesc` (config_file.rs:40/45)
- [x] shell single-quote ×4: log_core remote/command.rs:9, log_core adb/sync.rs:148, term_shell.rs:88, devices/files_view.rs:162
- [x] (HOME done; `~` shortening left, see Comments) HOME / `~`: live/terminal.rs:68 `home()` (falls back to ".", no callers?), log_core terminal/session.rs:928, terminal/source.rs:148, mcp/groups.rs:191 — use `fs_util::home_dir` / `local_path::expand_tilde`; path→`~` ×3 (`picker::tilde`, `terminal/source::tilde`, `terminal.rs::prompt_dir`)
- [x] middle ellipsis ×2 in terminal.rs (174 `prompt_name`, 236-255 `prompt_dir`)
- [ ] (left, see Comments) UTF-16→byte offset: marks.rs:522, pretty.rs:224
- [ ] (left, see Comments) `otel_tab::duration_text` (:101, ns) vs `duration_fmt::format_duration` (ms): add a below-1 ms branch, delete the copy
- [x] forward-only wrappers of `picker::downloads_dir`: live/mod.rs:2106, devices/mod.rs:1026
- [x] (commands one done; other copies are not the same shape) "next free name" ×7: at least `commands/mod.rs:268 free_name` onto `device/store::free_name_by`
- [ ] (dev-dependency added; files not converted) tests: 31 `std::env::temp_dir()` in 26 files → `tempfile` as dev-dependency (log_core already uses it)

- [ ] Each item has one home; copies deleted; tests of the touched modules green

## Comments

Branch `claude/reuse-17-helpers-7386a2`. Not built or tested (rule of this round); the test box stays open.

- now_ms: one `picker::now_ms`; `devices::now_ms` is a `pub use` of it so existing callers stay.
- escape/unescape: archives.rs imports `config_file::{esc, unesc}` (byte-identical bodies).
- shell quote: `log_core::remote::shell_quote`; the three others are `use … as quote/sh_quote`.
- HOME: `fs_util::home_dir` in session.rs, source.rs, mcp/groups.rs. `live/terminal.rs::home` did have one caller (the pty's folder fallback); it now uses `picker::home`, so the no-HOME fallback is `/` instead of `.`. `expand_tilde` is `pub(crate)` in log_core, so groups.rs keeps its own `~/` join.
- `~` shortening ×3 left: `picker::tilde` (PathBuf, `~/` for home itself), `source::tilde` (`~`, log_core), `prompt_dir` (takes a Device's home as a parameter, not this machine's). Different results/inputs on purpose.
- Ellipsis: `terminal::cut_middle` used by `prompt_name` and `prompt_dir`.
- UTF-16: left. marks.rs clamps to the end (lenient, a mark may sit anywhere); pretty.rs returns `None` past the end or inside a character (strict). Different on purpose.
- duration_text: left. It shows `2.5 ms`, `4.2 s`, µs and ns; `format_duration` rounds to whole ms under a second. Merging would change what the Otel Tab shows; a ns variant of `format_duration` would still need its own decimals.
- downloads_dir: both wrappers removed, callers use `picker::downloads_dir`.
- free name: `device::free_name_sep(base, sep, taken)`; `free_name_by` is the `" "` case; commands use `"-"`. The other copies (ssh_import in log_core, unpack's file-name one with extensions) have different shapes; left.
- tempfile: added to `crates/log_nsh/Cargo.toml` dev-dependencies (3.27.0). Cargo.lock not edited (the next build updates it). The 31 `temp_dir()` uses in 26 files are not converted: that needs a build to check.
