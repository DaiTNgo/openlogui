# Asks of nsh (nsh-base 0.10.1)

Each ask is a gap named in ADR-0047's exceptions table. Paths are under `nsh-base-0.10.1/src/`.

## 1. Double press on `ResizeHandle`
- `resizable/resize_handle.rs:322` `ResizeHandleEvent` has DragStart, DragMove, DragEnd, StateChange only. Add `DoublePress` (like `TreeEvent::Action`, `tree.rs:~520`, "a double press (a double click, a double tap)"), taken from the platform's click count, not a timer in the app.
- Why not done here: the band claims every touch at its start (`resize_handle.rs:218`, `claim_touches(on_start)`) and reports the press only as `on_responder_grant` (`:231`), so a child's `.on_press` with `clicks == 2` is unlikely to fire, and the child (our 1-2 px line) is not the band's 5 px anyway. Counting DragStart, DragEnd, DragStart needs the system double-click interval, which nsh-core 0.10.1 does not expose (no `double_click_interval` found); a fixed 500 ms would differ from the system and cannot be tested (`app.drag` only).
- Needed for: Bottom View column splitters `col-splitter-N` (`bottom/view.rs`, `share_widths`: every column the same width).

## 2. Band thickness
- `resize_handle.rs:14` `HANDLE_PADDING = 4 px`, `:17` `HANDLE_SIZE = 1 px`, band = 5 px (edge) or 9 px (straddling) (`:~108`), both `pub(crate)`. Ask for a `thickness`/`hit_width` prop so the kit keeps its `SPLITTER_W` hit width (today 6 px strip, `bottom/dnd.rs`) and "same hit width" in ticket 07 is exact.

## 3. `Tree`: multi-select, ticks, drag on rows
- `tree.rs:437` `TreeProps`: one `selected`; `tree.rs:504` `TreeEvent::SelectedChange(SharedString)` reports one id. Ask for `selected: Vec<id>` (Shift/Cmd ranges), a per-row tick (checkbox state) and a row drag source/target (`on_drag_start`, `on_drop` with the id) for the sidebar tree (Log Spaces, files) and the Remote browse picker.

## 4. `DataTable`: per-cell spans
- `data_table/mod.rs:439` `DataTableProps`, `data_table/data.rs` cells hold number/bool/text. Ask for a cell made of styled spans (Syntax Color, Value Colors), a selection mode of Lines (not rows/columns/cells; `DataTableEvent::SelectionChange`, `mod.rs:580`), and resize on release with a guide line (`ColumnResize` reports every step of a drag, `mod.rs:~615`).

## 5. A hook to wrap `nsh_engine::logging`'s Logger
- `nsh-engine-0.10.1/src/logging.rs`: `install(LogOptions)` makes the runners' rolling file + panic logger the process's logger, but `Logger` is `pub(crate)` and `install` calls `log::set_logger` itself, so an app that wants its own record sink (log_nsh keeps an in-memory ring that the MCP `app_logs` tool reads) cannot wrap it. `LogOptions::output` is called only for lines the filter lets through and gets no panics.
- Ask: either `LogOptions::sink: Option<Box<dyn Fn(&Record) + Send + Sync>>` that also sees panic lines (or a public `Logger` that implements `log::Log` and a `write_panic`), or `install` returning the `&'static Logger` without setting it, so the app can wrap it.
- Why: log_nsh now carries its own copy of the rolling file (`crates/log_nsh/src/mcp/logfile.rs`, same names, limits and line format as nsh's `app.log`, folder `config_dir()/logs`) and registers it with `nsh_core::log_file::set`. With the hook the copy can be deleted and the app can use `nsh_engine::logging::install` directly (nsh-engine is only a dev-dependency today).

## 6. Number formatting by locale
- `nsh_core::i18n` has `locales()` and `element::locale()` gives the user's tag, but nothing formats a number (TS has `Intl.NumberFormat`). Ask for a `format_number(n, locale)` (CLDR digit grouping, decimal mark) in nsh-core. Until then `log_nsh::kit::grouped` formats with `icu_decimal` (ticket reuse-review 18).
