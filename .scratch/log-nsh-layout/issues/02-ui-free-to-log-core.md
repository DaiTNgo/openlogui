# 02: Move UI-free modules to `log_core`

**Type:** task (moves, no behaviour change)
**Status:** needs-triage
**Blocked by:** 01

## Problem

`device/` (7.2k lines: Device model, SSH/ADB/browser transports, `devices.json` store) has no UI and depends only on `crate::picker`, which has none either. Same for `file`, `space`, `archives`, `hl_template_store`, `saved_scope_store`, `live_sources`, `duration_fmt`. They sit in the UI crate, so their tests link nsh, and `device/` vs `devices/` reads as a typo.

## What to build

- Per module, confirm no nsh / `Ws` / `cx` use (`grep`), then `git mv` to `log_core/src/<area>/`: `device/` → `log_core::device` (next to `adb/`, `remote/`), `picker` + `file` + `archives` → `log_core::files` (or the existing module that fits), `space` → `log_core::workspace`, the two stores next to their models, `live_sources` → `log_core::live`, `duration_fmt` → next to `time_of_day`.
- `log_nsh/src/lib.rs`: `pub use log_core::device;` etc. so tests and callers keep compiling.
- `scripts/check_core_deps.sh` still passes.
- One commit per module; run only the test binaries that use it (`devices_files`, `live`).

- [ ] No `log_nsh` module without UI left (list any kept on purpose, with why)
- [x] `log_nsh/src/device/` gone; `devices/` is only screens
- [ ] Related test binaries pass

## Comments

Part A (branch `layout-02a`, no cargo run; compile not checked):

- Moved with `git mv`: `device/` -> `log_core::device`; `picker`, `config_file` -> `log_core::files::{picker, config_file}`; `archives` -> `log_core::files::archives`; `live_sources` -> `log_core::live::sources`; `duration_fmt` -> `log_core::duration_fmt`; `numbered` + `file_names` (from `space`) -> `log_core::files::names` (`space` re-exports them).
- Old paths kept in `log_nsh/src/lib.rs` (`pub use log_core::device;`, `pub use ... as live_sources`, `use log_core::files::{archives, config_file}`, `duration_fmt`). `log_nsh/src/picker.rs` is now a shim: `pub use log_core::files::picker::*` plus `downloads_dir()`, the one function that reads Settings (core has `downloads_dir_with(setting)`).
- Prefs cut: device's ADB port / program settings go through `device::adb::set_settings(fn, fn)`, called at the top of `App()`; unset means no setting. `live::held::LOGCAT_KEY` is now `log_core::live::LOGCAT_KEY` (held re-exports it).
- Cargo: log_core gains the `testing` feature (log_nsh's `testing` turns it on, for `FakeRemote`) and `getrandom` (used by `device::write_tag`; Cargo.lock of both workspaces edited by hand).
- Kept in log_nsh: `file.rs` (colors take `tokens::Palette`, `probe::row_syntax`: needs a split of the colored part from the reading part) and `space.rs` (uses `formats`, `index_cache`, `copy_one_file`, `probe`, and `file`): real redesign, left for after those move.

### Part B (layout-02b): hl_template, hl_template_store, saved_scope_store

- `hl_template` -> `log_core::hl_template`. Its Highlight Rule types moved down first, to the new `log_core::hl_rule` (`Rule`, `RuleKind`, `ColInfo`, `parse_rule`, `RULE_HUES`, `rule_colors_for`, `MAX_PINNED`); `filter_hl` and `ruler` re-export them, so old paths hold. `SpaceHighlights::effective_now` needs the Theme (`colors::tone()`), so it stays in log_nsh as the trait `SpaceHighlightsExt` in the `crate::hl_template` shim in `lib.rs` (3 callers import it).
- `hl_template_store` -> `log_core::hl_template_store`, `saved_scope_store` -> `log_core::saved_scope_store`; `lib.rs` has `pub use log_core::<name>;`. They get their file path from `config_file::path(..)` instead of `picker::config_dir()`.
- They use `crate::config_file` (`Cached`, `Named`, `PerFormat`, `save_json`, ...) inside log_core: this needs part A to land `config_file` at `log_core::config_file` (else change the one `use` line in each store).
