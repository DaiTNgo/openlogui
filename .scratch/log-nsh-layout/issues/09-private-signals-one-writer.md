# 09: Signals private to their feature (R3 checked by the compiler)

**Type:** task
**Status:** resolved

Done so far: R1 findings, `ws/` split, R6 and part of R3/R2 done; rest listed in Comments.
**Blocked by:** 05 (per-feature `state.rs`)
**Related:** maintainability 03 (`Ws` split)

## Problem

R3 says only a feature's `actions.rs` writes its signals, but `Ws` fields are `pub`: any screen anywhere can `.set()` them. A newcomer who does not know R3 breaks it and nothing tells them. Same for the line between `actions.rs` and `model.rs`: logic drifts into actions and screens because moving it to `log_core` means another crate.

## What to build

- Each `<Area>State` keeps its signals `pub(super)` (visible to its own folder only) and exposes read accessors (`ReadSignal` / `Memo` or `fn query(&self) -> …`) for other folders.
- `Ws` holds the states; its own fields are not `pub` beyond `ws/`, only the state handles are.
- Rule written in ADR 0048 under R3 / R8, in one checkable sentence: "what can be tested without a `Ws` does not live in `actions.rs` or a screen". One example pair (before/after) in the add-a-feature guide (ticket 07).

- [ ] A `.set()` on another feature's signal is a build error (done for Palette, Term, Cmds, Live, Groups, Compares, FormatState, ThemeState, SpaceAsk, Share, Hist; not yet for the rest, see Comments)
- [x] Guide has the model-vs-actions example

## Comments

Branch `layout-09` (from `claude/log-nsh-layout`), compiled; `cargo test -p log_nsh --lib` 627 pass; `--test views` exactly the 7 known failures; `devices_files` 6, `live` 1, `mcp_otel` 1 (all known); `terminal_commands` all pass. Nothing new fails. The nsh 0.10.1 fix is NOT on the branch (it was a "WIP (not to merge)" commit under a throwaway branch `layout-09-dev`, whose history is the branch plus that one commit at the bottom).

**1. R1 findings (8 of 8 fixed)**
- `terminal/state.rs`: the functions that need a `Ws` (`device_name`, `pick`, `has_terminal`, `prompt_text`, `all`, `reload`, ...) moved to `terminal/actions.rs`; `Term::new` takes the shell-devices memo that `Ws::new` builds (`terminal::shell_devices`).
- `bottom`, `compare`, `files/picker`, `settings` `state.rs`: only an unused `use crate::ws::*` was there.
- `mcp/state.rs` was the `get_state` tool, not a state file: renamed `mcp/get_state.rs`; `state_label` moved to `live/ui.rs` (it reads Live), `set_made_by` to `spaces/actions.rs`.
- `palette` imports no `shell`: `Palette::new(commands)` takes the list; `shell::registry::all()` (palette's own, then the features') is what `Ws::new` passes. The "palette lists every feature's commands" test moved to `shell/registry.rs`.
- New file names kept clean on the way: `spaces/state.rs` (SharedSpace, Build) imports no `ws`; the Agent Tab's `TabView` (needs `Ws`) is `view/tab_view.rs`, not a `state.rs`; `view::is_detected` moved down from `shell/right_dock.rs`.

**2. `ws/mod.rs` 2,839 -> 232 lines** (`Ws` struct and `new()`), plus `ws/{ids,toast,undo}.rs` (121, 193, ~75).
- Out to `spaces/`: `open.rs` (open, read, load, unpack notes, `quietly`), `close.rs` (close tabs, remove Log Space, `Removed`), `show.rs` (activate, tabs, `loaded*`, pages), `state.rs` (`SharedSpace`, `Build`).
- Out to `view/`: `cols.rs` (`Cols`, `ViewCol`), `tab_view.rs` (`TabView`, `ViewRuns`, mirror helpers), `actions.rs` (Go to time, hide/show column, user/agent views, mirror, `line_count`...). Out to `files/picker/actions.rs`: `open_picker`, `pk_*`.
- Methods stayed `impl Ws` methods (no call site changed); `ws` re-exports the moved types (`pub use crate::spaces::{SharedSpace, ...}`) so `use crate::ws::*` users did not change. The tests moved with their code.
- NOT done (needs a real redesign, left as is): the bare signals of `Ws` (`spaces`, `tabs`, `file`, `status`, `cols`, `query`, `pages`, `shown`, `views`, ...) are not yet grouped into `SpacesState` / `ViewState` handles: about 40 fields read by 128 files, so it is a rename of every call site (`w.cols` -> `w.view.cols`), also in destructuring patterns (`let Ws { file, selected, .. } = w`). Do it field group by field group in a ticket of its own; then `Ws`'s own fields can go `pub(in crate::ws)`.

**3. R6**: `ws::Undo` is `Marks | Commands | Spaces | View | Filter | Highlight | Mcp | Formats | Live | Group(Vec<Undo>)`, each holding that feature's `<feature>::Undo` (`<feature>/undo.rs`, with `put_back(self, w)` and `From<..> for ws::Undo`). `did`, `did_and`, `did_joined` take `impl Into<Undo>`, so call sites only changed the path (`Undo::Cols` -> `crate::view::Undo::Cols`).

**4. R3 (signals private)** `pub(in crate::<feature>)` fields with `ReadSignal` accessors, writes from outside through owner methods: `Palette` (`retain_commands`, `jump_to`, `set_keymap`, `set_recent`), `Term` (`forget_shells`), `Cmds` (`save_line`), `Live` (`sign_in`; `terminal()`), `Groups` (`call_began`, `call_ended`, `said_on`), `Share` (`name_scope`), `Hist` (`set_find_focused`, `find_focused`), `Compares`, `FormatState`, `ThemeState`, `SpaceAsk`. Left as they were, with the reason (writes from other folders counted when every field was made private for a trial, 518 errors in all):
- `FilterHl` (142 errors, 54 writes): `shell/right_dock.rs` draws and writes the Filter / Highlight / Columns panels, `view/actions.rs` mirrors it into `TabView`, `highlight/panel.rs` writes its UI flags. Needs the panels moved to `filter/` and `highlight/` (R12) first.
- `Marks` (55, 22 writes): `view/grid/{gutter,row}.rs` (gutter selection) and `live/pump.rs` write `lines`, `anchor`, `text_sel`, `cell`. Needs `marks::select_*` actions.
- `Bottom` (50, 20 writes): `marks/bookmarks.rs` writes the Bookmarks lists (they are `marks`' state held in `Bottom`: move `lists`, `list`, `names`, `renaming` to `MarksState`).
- `Devs` (41), `Fp` (37, 11 writes from the gutter and `search/history.rs`), `SettingsState` (55; `tpl`, `plugins` written by `highlight/format_templates.rs` and `formats/plugins_page.rs`: those are Settings pages that belong to `settings/`), `Search` (26; `view/actions.rs` mirror and `view/bar.rs`).
- `files/picker` `Picker` (`opt`, `q`, `field` used by `live/picker.rs`) and `Live::pk` (`files/picker` resets and fills it): `files` and `live` use each other's Follow picker state; left `pub`. `Sidebar.collapsed` is written by `spaces/close.rs`.
- The mirror (`view/actions.rs` `start_mirror`, `TabView::new`) writes Search, Fp and FilterHl signals by design: each owner should export a `bind(tab_view)` fn. One more ticket.

**5. R2** (private submodules): 33 modules of 14 folders are now `mod x;` (nothing outside used the path); `lib.rs` reaches entry fns through re-exports (`view::Lens`, `spaces::tab_bar`, `shell::{title, status_bar, page_view, start_page}`, `devices::right_dock`, `live::logcat_overlay`, `settings::font_overlay`, `kit::register_fonts`). 16 feature `mod.rs` still have `pub mod` (the guard prints it): the rest have 1 to 100 users outside, mostly `crate::<feature>::<sub>::Item`; a script that rewrites the paths and adds `pub use` was tried and reverted: `lib.rs` and `use crate::a::b::{self, c}` forms need hand edits (60 errors). Do it feature by feature.

**6. ADR 0048**: R3 now says the compiler check and the "what can be tested without a `Ws` does not live in `actions.rs` or a screen" sentence. The add-a-feature guide (ticket 07) has the model-vs-actions pair (`docs/agents/add-a-feature.md` step 5, "what can be tested without a `Ws` does not live in `actions.rs`"). What is left of R3 and R2 is ticket 22.

**Guards**: `check_charters.py` ok; `feature_graph.py` reports only the known cycle (now with `shell` and `ws` in it; the allowlist line lists 22 folders without them, so it still counts as 1 new) and the known `ws->*`, `kit->files` layer items; no `state.rs` imports `crate::ws` any more, `palette`/`mcp` no longer import `shell`. `check_layout.sh`: 16 `pub mod` folders, 45 files with `std::fs` (report-only).

### Comment: review of `layout-review-fixes` (2026-12-21)

What is still open (bare `Ws` signals, R3 for nine handles, the Filter and Highlights panels in `shell/right_dock.rs`, glob chains, `pub mod` folders, report-only guard checks) moved to ticket 22.

### Comment (2026-12-21)

What is left of this ticket is ticket 22; closed here.
