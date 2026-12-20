# Duplicate and dead code in log_nsh (review 2026-12-20, after merging nsh-base 01/02/05/06/07)

Method: compiler warnings from the last `cargo test --test views` run (49 warnings), `rg` for callers, side-by-side
reading of look-alike builders. No code changed, nothing built beyond that test run.

## Dead code

- **Compiler says never used** (9): `colors::hover_overlay` (colors.rs:46), `ansi::parse` (ansi.rs:342), `live/android::saved_of`,
  `live/logcat_advanced_ui::{tag_grey_of, tag_grey, logcat_of}`, `live/terminal::COMMANDS`, `ruler::{y_of, snap_marker, lens_target}`,
  `log_core::adb::appset` associated `new` (appset.rs:591), one unused variable (`live/terminal_ui.rs:287`).
- **Hidden by `#[allow(dead_code)]` (38 places)**. Zero callers in `src` and `tests`: `kit::pill_badge`, `kit::soft_toggle_box`,
  `kit::text_btn_state`, `warm::is_warm`, `live::clock_state`. One caller only (check each is not the test alone):
  `kit::list_row`, `kit::segment_btn`, `live::watch::reads_hidden`, `live::source_format`. Others in the list are used.
- **Unused imports (35)**: `crate::tokens` in 34 files (left by the tokens move, ticket tailwind-builders 15/18), `self` in
  `commands/tab.rs:25`, `nsh_core::keymap::When` in `devices/settings.rs:20` (left by nsh-base 06).

## Duplicates

- **Tooltip bubble ×3**: `start::{tip, tip_live, tip_bubble}` (new, nsh-base 02), but `view_bar::tip_box` and `log_format_ui::tip`
  are thin copies that still exist next to them.
- **Small icon/text buttons ×5 beside the kit**: `commands/dock::small_btn` (icon), `format_templates_ui::small_btn` (text),
  `tab_bar::close_box`, `view_bar::{arrow_btn, regex_btn, field_btn}`, `bottom/view::place_btn`, `log_format_ui::pick_btn`.
  Same box, hover and press as `kit::icon_btn`/`text_btn`, which now render nsh-base `Button` (ticket 01): these do not
  get focus, keys or selected state.
- **Chip ×2**: `kit::chip` (pill, fg/bg) and `commands/dock::chip` (Device chip, ticked = blue) and `scope_ui::chip`.
- **Section heading ×3** with different looks: `start::section`, `devices/settings::section`, `format_templates_ui::section`,
  next to `kit::section_cap`. One "section title" builder with two variants would do.
- **`note(..)` ×4** (muted help line): `live/picker`, `compare/picker`, `commands/tab`, plus `history::note`.
- **Popover cards**: five sites now use `overlay_kit::popover_at` (02); `devices/files.rs` (7 `overlay()`), `live/terminal_ui`,
  `lib.rs`, `col_resize.rs` still hand-place the same card look.
- **Splitters**: `bottom/dnd.rs` has both `handle_splitter` (new `ResizeHandle`) and the old `splitter` (kept for columns,
  `rows` flag now always false).

## Tickets

- 01 Remove dead code the compiler already flags, and the `allow(dead_code)` ones with no caller
- 02 Remove unused `crate::tokens` imports (mechanical)
- 03 One tooltip builder: delete `view_bar::tip_box` and `log_format_ui::tip`
- 04 Move the look-alike small buttons, chips and section titles onto kit builders (depends on nsh-base 01)
- 05 Tests: 9 views tests fail after the merge; baseline comparison is open (not dead code, but blocks 01–04 being checked)
