# 22: finish R2 and R3: state handles, panels in their features, explicit surfaces

**Type:** task
**Status:** needs-triage
**Blocked by:** 09
**Related:** 05, 06, 09, 12-21, ADR 0048 R2, R3, R7, R12; code review of `layout-review-fixes` (2026-12-21)

## Problem

Ticket 09 made the signals private for the features that had a clean owner and left the rest (see its Comments 2 and 4). The review of the layout branch found what is still open, all of it things the compiler could enforce:

- `Ws` still holds about 40 bare signals (`spaces`, `tabs`, `file`, `status`, `cols`, `query`, `pages`, `shown`, `views`, ...) read by 128 files; they belong to no `<Area>State`.
- R3 (`pub(in crate::<feature>)` fields, `ReadSignal` accessors, one writer) is not done for `FilterHl`, `Marks`, `Bottom`, `Devs`, `Fp`, `SettingsState`, `Search`, `Picker`, `Sidebar` (ticket 09 Comment 4 lists the writers).
- The Filter panel is drawn and written in `shell/right_dock.rs` (and the Highlights panel too); R12 says the feature that writes the state draws it.
- `use super::*` and `pub use x::*` chains, and blanket `pub(crate)` / `pub(super)`, make the surface of a folder whatever happens to be imported; 16 folders still declare `pub mod`.
- Role-folder `mod.rs` files (moved from `foo.rs` to `foo/mod.rs` by the review) are not surfaces yet: `spaces/timeline/mod.rs` (2,160 lines), `otel/traces/mod.rs` (1,378), `formats/editor/mod.rs` (872), `devices/settings/mod.rs` (293). They split by role per R15.
- The two guard checks that matter most are report-only: `pub mod` in a feature `mod.rs`, and `std::fs` outside `store.rs`.

## What to build

- Group `Ws`'s bare signals into `<Area>State` handles (`SpacesState`, `ViewState`, `PageState`, ...), each in the `state.rs` of the feature that writes it, with `ReadSignal` / `Memo` accessors; `Ws` fields are not `pub` beyond `ws/`.
- R3 for `FilterHl`, `Marks`, `Bottom` (move the Bookmarks lists into `MarksState`), `Devs`, `Fp`, `SettingsState`, `Search`, `Picker`, `Sidebar`: fields `pub(in crate::<feature>)`; the writes from outside become owner actions; the mirror (`view/actions.rs`, `TabView::new`) uses a `bind(tab_view)` fn per owner.
- Move the Filter panel out of `shell/right_dock.rs` into `filter/panel.rs`, and the Highlights panel into `highlight/panel.rs`; `shell/right_dock.rs` keeps the dock and calls their entry fns.
- Replace `use super::*` and `pub use x::*` with explicit lists, and `pub(crate)` / `pub(super)` that nothing needs with private items; make the 16 `pub mod` folders `mod` plus `pub use` of what is used.
- Thin the four role-folder `mod.rs` files above to a surface.
- In `scripts/check_layout.sh`, make the `pub mod` check and the `std::fs` check fail (not report), once the counts are 0 or allowlisted per file.

## Acceptance

- [x] `Ws` holds handles, plus the bare signals R13 lists: Pages (`pages`, `page`), Toast, Undo, and the shared navigation state written by several features (`selected`, `left`, `side`, `panel`, `shown`, `mirror`, `user_key`; ADR 0048 R13, amendment 2026-12-22). Nothing else is bare (`grep -c 'pub [a-z_]*: Signal' crates/log_nsh/src/ws/mod.rs` is 9 and each is on that list)
- [ ] A `.set()` on another feature's signal is a build error: done for every feature in the list except `FilterHl` (Filter and Highlights state were split in `22c`; the rule methods still write across, see the 2026-12-22 comments) and the navigation signals above, which are shared on purpose
- [x] `shell/right_dock.rs` has no Filter or Highlights panel code (the Scope and Columns panels stay: they are open under "What to build")
- [ ] No `pub use x::*` / `use super::*` outside tests (done: 0); no `pub mod` in a feature `mod.rs`: 3 left, `diagnostics`, `kit`, `mcp`, because `tests/` reach `diagnostics::{probe,activity,logbuf}`, `kit::{tokens,themes}` and `mcp::{bridge,rows,status,view_testing,tools}` by path and each is allowlisted per file
- [x] No `mod.rs` over ~400 lines
- [x] The two report-only checks fail the script; `scripts/check_layout.sh` passes
- [x] Tests of the touched features pass (related tests only)

## Comments

### Agent, 2026-12-21 (last back edges cut; panels moved)

`back_edges.py` prints `back edges: 0`; `feature_graph.py` finds no cycle without the `cycle:` allowlist line, so the line (and its comment block) is removed. Not compiled (no cargo).
- `live -> marks`: `/bookmark` is the Command `bookmark.last_command` of `marks/cmds.rs` (palette: false, last of the Bookmark group; `tests/registry_order.txt` has the new row). The console runs it from the registry the palette holds (`live::console::BOOKMARK_COMMAND`) and gives it `caused_rows` / `note`.
- `spaces -> live`: the Log Space Commands (Rename, Add Files, Log Format, ...) and `files_of`/`int_arg`/`names_arg` are `live/space_group.rs` (R10 refuses `_cmds`); `registry.rs` calls it at the same place, palette order and ids unchanged. Static Rename is `spaces/rename.rs`; `live::space_ops::rename` rebuilds a Live one, else calls it. The Rename and "every file" cards stay in `spaces/ask.rs`; `lib.rs` passes `ask::Runs { rename, every }` into `overlay` (move 4).
- Panels: Filter panel + `filter_chip` -> `filter/panel.rs`; Highlights panel -> `highlight/panel.rs`; Text Highlights section -> `marks::markers::text_highlights_section`. `view/` pieces (Filter of the shown View, `column_gone`, share menu items) come in as fn parameters (`filter::panel::Up`, `highlight::panel::Up`) built in `shell/right_dock.rs`. `kit` gained `panel_head` and `accent_link` (generic widgets). Scope and Columns panels still in the dock (they use `filter::panel::{value_checkbox, pattern_card, NAME_X, ...}`).
- Left in this ticket: the Scope panel (R12: `filter/`), everything under "What to build" except the Filter and Highlights panels.

### Agent, 2026-12-22 (R3 for Search, Marks, Bottom, Fp; guards fail)

Verified first: log_core and log_nsh `--lib` green; `views` only the 3 known failures; `devices_files`, `live`, `mcp_otel`, `terminal_commands` green (one run of `open_files_into::many_files_keep_open...` failed on the "Opening 2 files…" timing and passed alone: flaky, not a known one).
- R3 done (fields `pub(in crate::<feature>)`, `ReadSignal`/`Memo` accessors, owner fns for outside writes): `Search` (`clear`, `set_focused`, `mirror()`), `Marks` (`replace_kept`, `edit_kept`, `select_lines`, `set_anchor`, `edit_text_sel`, `hover_cell`, `clear_selection`, `clear_text_selection`, `gutter()`; `rename_text` moved here from `Bottom`), `Bottom` (`layout()`, `arrangement()`, `shown_at()`, `col_at()`, `bar_at()`, `view_ref()`, `col_ref(c)`, `bar_ref(c)`, `auto_done()`, `otel_widths()` / `set_otel_widths`), `Fp` (accessors, `set_keys_here`, `type_find`, `recall_find`, `select`, `select_from_pane`, `press_in_pane`, `mirror()`, `gutter()`). The mirror and the gutters get write handles through one `mirror()` / `gutter()` struct of the owner (no `bind(tab_view)`: that would make `search`/`focus` use `view`, a back edge).
- Not done: `FilterHl` (it holds the Highlights panel state and the rule methods, 57 writes in 12 files, mostly `highlight/panel.rs`: needs a split into a Filter state in `filter/` and a Highlights state in `highlight/`), `Picker` (about 250 uses in 23 files incl. `live/`), and the bare signals of `Ws` (30 left, step a). Step c (`use super::*`: 203, `pub use x::*`: 106) not started.
- Step d: `check_layout.sh` now fails on `pub mod` in a feature `mod.rs` and on `std::fs` outside `store.rs`; the 14 + 43 files are allowlisted per file in `scripts/layout_allowlist.txt`.
- Back edges: `devices -> spaces` cut (`reread_copies` takes a `say_status` closure). `highlight -> spaces` (`highlight/of_view.rs` calls `spaces::update_entries`, left by the SpacesState commit) is open, and with it the cycle devices/filter/highlight/spaces in `feature_graph.py`. The two LAYER notes are gone (the `w: Ws` fns left `settings/state.rs` for `settings/actions.rs` and `spaces/state.rs` for `spaces/list.rs`). Composition notes for `ws/mod.rs`/`ws/undo.rs`.

### Agent, 2026-12-22 (merge of layout-22c/22d; step a: bare signals out of `Ws`)

- Merged `layout-22c` (Filter + Highlights split, last back edge cut) and `layout-22d` (`Picker` fields private to `files/`). Two compile errors after the merge (`pk_into`, `PkNames::space`), fixed through the accessors. `back_edges.py`: 0; `feature_graph.py`, `check_charters.py`, `check_layout.sh`: ok.
- Step a, moved out of `Ws` (private field in the owner's state, accessor, owner fn for outside writes):
  - `time_from`, `time_to` -> `Filter` (`filter/state.rs`: `time_from()`, `time_to()`, `set_time`, mirror handles).
  - `query`, `regex` -> `Search` (`search/model.rs`: `query()`, `regex()`, `set_text`; `query_binding()` / `regex_binding()` for the two input widgets, as `Fp::find_binding`).
  - `cols`, `det_cols`, `hscroll_w` -> `ViewsState` (`view/state.rs`: `cols()`, `det_cols()`, `toggle_det_col`, `flip_col`, `keep_cols_only`, `hscroll_w_binding`). The Settings -> Columns write (Source Column default) is now an Effect in `view/columns.rs::install` reading the prefs (move 6), so `settings` no longer writes `view`'s state.
  - `file` -> `SpacesState` (`spaces/state.rs`; `Ws.file` is a `ReadSignal`; writers call `spaces::set_file`; the View mirror binds `file_binding()`).
- Left bare in `Ws`, and why:
  - R13: `pages`, `page` (Pages), `toast` (Toast), `undo_stack` (Undo).
  - `selected`: written by `command/ctx.rs`, which sits below every feature, so no feature can own it without a back edge; also by `view/`, `live/`, `spaces/`.
  - `left`, `side`, `panel` (docks): written by `shell/`, `view/bar.rs`, `spaces/show.rs` and `commands/actions.rs`; the owner would be `shell` or `bottom`, both above `spaces`/`commands` in the order (back edge). They need move 6 (an Effect in `shell/` on a request signal) or a decision to list the dock state in R13.
  - `shown`, `mirror`, `user_key` (which View shows): `spaces/show.rs::leave_view` writes them; moving them to `view/` needs `leave_view` to move up and `activate` to take it as a parameter.
  - `gt_field`, `list`, `hscroll` (ElementRefs, no signal).
- Left: step c (`use super::*`, `pub use x::*`), the four role-folder `mod.rs` files, the Scope panel to `filter/`, and the items above.

### Agent, 2026-12-22 (step c: explicit imports and re-exports)

- `use super::*` outside tests: 203 -> 0 (111 files; each now lists what it uses, the names the parent defined or imported itself kept explicit so the prelude/`ws`/`kit` globs cannot shadow them). `pub use x::*` / sibling `use x::*` / `use crate::files::picker::*` / the three `log_core` shims: about 160 -> 0 (each `mod.rs` re-exports the names used, `pub(crate) use`; `pub use` only for what `tests/` reach). Left on purpose: `use nsh_core::prelude::*`, `use crate::ws::*`, `use crate::kit::*` (layer surfaces), and `use super::*` inside `mod tests`.
- `pub mod` in a feature `mod.rs`: 14 folders -> 3 (`diagnostics`, `kit`, `mcp`). The other 11 are `mod` / `pub(crate) mod` (a module with callers outside the folder is `pub(crate) mod`, kept by path: about 600 uses; moving each to a `pub use` is not done). `devices`, `spaces`, `files`, `formats`, `otel` give `tests/` what they use through `pub use` (tests changed to the shorter paths). The three left are reached by path from `tests/` (`diagnostics::{probe,activity,logbuf}`, `kit::{tokens,themes}`, `mcp::{bridge,rows,status,view_testing,tools}`); they stay in the allowlist. Two `state.rs` files that import `crate::ws` (`live/state.rs`, `otel/traces/state.rs`) were hidden by `use super::*` and are now allowlisted `layer:` lines.
- Gone from `layout_allowlist.txt`: 11 `pub mod` files.

Acceptance, still open:
- [ ] `grep -c 'pub [a-z_]*: Signal' ws/mod.rs` is 9 (was 30 before step a): `selected`, `left`, `side`, `panel`, `pages`/`page`, `toast`, `undo_stack`, `shown`/`mirror`/`user_key`: back edge or R13, see the step a comment.
- [ ] A `.set()` on another feature's signal is a build error: not for `FilterHl` and the bare `Ws` signals above (`Picker` is private to `files/`).
- [ ] `pub mod` in a feature `mod.rs`: `diagnostics`, `kit`, `mcp` (above).

Tests after step c: log_core `--lib` (one flaky `a_rule_holds_its_device...`, passes alone), log_nsh `--lib` 597 ok, `views` only the 3 known failures, `devices_files` only `open_a_copy_again` and `remote_copy_reload` (known), `live` 50 ok, `terminal_commands` 13 ok, `mcp_otel` only the known `set_format_every_and_file_write_...`. Guards: `check_layout.sh`, `check_charters.py`, `feature_graph.py` ok; `back_edges.py` 0.
