# 03: Evaluate Tabs, Tree, Select and ResizablePanel/DockArea

**Type:** research (no code). **Status:** resolved (2026-12-20). **Blocked by:** None.

Answer for each, with proof from `nsh-base` source or a scratch prototype (no `cargo build`; `cargo test --test <name>` only):

1. `Tabs/Tab` under the tab bar (`tab_bar.rs`): can it carry Agent Group chips, a ✕ that keeps its room, a scrolling strip that brings the shown tab into sight, Watch/Live/New Lines sign slot? If not, can the app keep its bar but use `roving` for arrow keys?
2. `Tree` for the left dock sidebar and the Remote browse (`left_dock.rs`, `picker_ui.rs`).
3. `Select` / `Combobox` for the Settings pickers, Log Format picker, Device form.
4. `ResizablePanel` for the left/right docks and `col_resize`'s splitter (the guide line on release is a decided UX: ADR in `project-column-resize`).
5. `DockArea` vs the Bottom View "row of equal columns, drop joins a group" (ADR-0034).
6. `DataTable` vs the grid: only to confirm "keep"; name what is missing at 10M+ rows.

Each: **adopt / wrap / keep**, one line of proof; adopt/wrap become tickets here, keep is written in the ADR (04).

## Answer

Researched 2026-12-20 by reading `nsh-base` 0.10.1 (`tabs.rs`, `tree.rs`, `select.rs`, `resizable/`, `dock/`, `data_table/`) against `tab_bar.rs`, `left_dock.rs`, `devices/settings.rs`, `bottom/dnd.rs`, `col_resize.rs`. **Nothing was built or run** (AGENTS.md); where a claim needs a try, it says so.

| # | Widget | Verdict | Proof (one line) |
|---|---|---|---|
| 1 | `Tabs` / `Tab` under the tab bar | **adopt (wrap)** | `Tab` has no look and takes any children (`TabProps.children`), so chips, sign slot, ✕ with its room kept and the Agent Group band stay ours inside it. The list is one Tab stop, arrows/Home/End move between tabs, `selected` is a real state; a scroll view around `Tabs` is the documented way to scroll the strip, as `scroll().horizontal()` is today. The app has none of the keyboard today. |
| 2 | `Tree` for the sidebar and Remote browse | **keep** (sidebar, picker) | `TreeItem` has id, label, children, disabled only: one `selected`, no ticks, no drag. The sidebar needs drag of Log Spaces and files with drop lines (`SpaceDrag`, `FileDrag`), a chevron that is its own target, ⋯ slots, Rotation Chain blocks; the picker needs ticks and globs. Gap to ask of nsh: multi-select/ticks and drag source/target on tree rows. |
| 3 | `Select` / `Combobox` for pickers | **adopt (wrap)** | `Select` gives trigger, popup placement, `searchable`, typeahead, Esc/outside close, focus return: exactly what `devices/settings.rs` hand-builds for the Jump Server list (overlay + anchor + `on_press_outside` + a filter input). `devices/files.rs`, `history.rs`, `live/sources.rs` overlays (⋯ menus) are menus, ticket 02. |
| 4 | `ResizablePanel` / `ResizeHandle` for docks and `col_resize` | **docks: adopt (wrap), column header: keep** | `ResizeHandle` is a band with idle/hover/pressed/dragged states and `size_range`, which is what the dock's inner edge (`bottom::dock_w`, `dnd.rs` splitters) does. It resizes live; the Column Header's decided UX is a guide line and width on release (`project-column-resize`), so `col_resize.rs` stays. The Bottom View top edge and column edges: try `ResizeHandle` alone first. |
| 5 | `DockArea` for the Bottom View | **keep** | Its model is `PaneTree` (Split/Tabs, free nesting, persisted layout). ADR-0034 is a row of equal columns, a group dropped on a column joins it, long press lifts the group, "Split left/right" overlay, `no_split_cols`. Mapping that onto a free tree loses the equal-column rule. Gap to ask of nsh: none cheap; revisit only if the Bottom View changes. |
| 6 | `DataTable` for the grid | **keep** | It windows by `rowCount`/`dataStart` so size alone is not the blocker, but rows are `Cell` values of number/bool/text (no per-cell Syntax Color spans, Value Colors, Level tint, bookmark mark), selection is rows/columns/cells (ours is Line Selection with gutter), and resize is live. The grid's hot path is documented in `row-draw-cost`. Not measured. |

### Follow-up tickets (each leaves the app working, `no_literals` green, no layout shift)

- **05 Tab bar on `Tabs`/`Tab`** (1): wrap `log_tab` in `Tab`, the strip in `Tabs` with an `accessibility_label`, keep `scroll()` around it. First check: does a `Tab` take `.on_context_menu` and `.tooltip` (the app uses both on every tab); if not, wrap the content in a view that does and put the press on `Tab`. Acceptance: Left/Right move between tabs, the shown tab scrolls into sight, drag and ✕ unchanged, Agent Tab × still keeps its room.
- **06 Pickers on `Select`** (3): Jump Server list first (one site, has search), then each hand-built dropdown found by `grep overlay()` that chooses a value. Menus are 02.
- **07 Dock and Bottom View edges on `ResizeHandle`** (4): `bottom::dock_w` edges and the Bottom View top edge; keep `col_resize.rs`. Check the touch target (`SPLIT_HIT`) and `Cursor` stay the same.

Kept, each with the gap named (to go in the ADR-0047 exceptions list): sidebar and picker trees (ticks, drag), Bottom View (equal columns, join drop), Column Header resize (guide line on release), the grid (cell spans, Line Selection).

### Not answered (needs a try, not reading)

- Whether `Tab` forwards `on_context_menu`, `tooltip`, `drag_value` (05 starts here).
- Cost of `Tabs`' spring indicator: we draw none, so leave `indicator_class` unset.
- Whether `Select`'s popup looks right on WARP (Cloud PC, no GPU): check in 06.
