# Design: `log_nsh` layout — overview, folder roles, file roles, rules

Status: draft for ADR (ticket 01). Replaces the PRD's short map; the PRD keeps the measurements.

## 1. Overview: five layers, one direction

```
            ┌───────────────────────────────────────────────┐
  L4        │ shell/      window frame, docks, routing,     │  knows every feature
            │             the registries                    │
            └───────────────┬───────────────────────────────┘
                            │ calls feature::entry fns, collects feature::commands()
            ┌───────────────▼───────────────────────────────┐
  L3        │ features    spaces/ view/ search/ filter/     │  one folder per CONTEXT.md area
            │             highlight/ marks/ live/ devices/  │  talk to each other only
            │             … (17 folders)                    │  through `crate::<feature>::X`
            └───────────────┬───────────────────────────────┘
                            │ read/write the window state
            ┌───────────────▼───────────────────────────────┐
  L2        │ ws/         `Ws` handle, shared ids, Undo,    │  holds feature states,
            │             Toast                             │  calls no feature code
            └───────────────┬───────────────────────────────┘
            ┌───────────────▼───────────────────────────────┐
  L1        │ kit/        builders, Tokens, themes, fonts,  │  knows no feature, no `Ws`
            │             overlays, text layers, OS words   │
            └───────────────┬───────────────────────────────┘
            ┌───────────────▼───────────────────────────────┐
  L0        │ log_core    engine: parse, index, filter,     │  no UI crate in its tree
            │             devices, stores on disk           │  (check_core_deps.sh)
            └───────────────────────────────────────────────┘
```

An arrow means "may `use`". Nothing points up. Today `state.rs` (L2) imports `filter_hl`, `focus_pane`, `picker`, `saved`, `search` (L3), and features reach into each other's files (`crate::hl_ui::TemplateUndo` from `state.rs`, `crate::live::*` 190 times from everywhere): that is what the layers stop.

The one allowed "upward" type: a feature's **`state.rs`** is a leaf (signals only, imports `kit`/`log_core` only), so `ws/` can hold it without depending on the rest of the feature.

## 2. Kinds of folder

| Kind | Folders | Responsible for | Not responsible for |
|---|---|---|---|
| **Engine** (other crate) | `log_core/src/<area>/` | Everything that works without a window: parsing, Line Index, Filter/Search evaluation, Device transports, JSON stores, pure rules | Anything drawn, signals, `Ws` |
| **Kit** | `kit/` | Building blocks every screen uses, with no product meaning: builders, icons, sizes, Tokens, themes, fonts, popovers, coloured text spans, platform words | Knowing what a Log Space or a Device is |
| **Window state** | `ws/` | The `Ws` handle that composes every feature's state; ids and enums shared by several features (`ViewId`, `TabView`, `Page`, `Panel`); the Undo stack and the Toast | Logic of any feature; drawing |
| **Feature** | `spaces/`, `view/`, … | One `CONTEXT.md` area end to end: its state, its actions, its screens, its commands, its store | Drawing another feature's screen; writing another feature's signals |
| **Container** | `bottom/`, `shell/` | Laying out parts that features provide (Bottom View groups; title bar, docks, center, status bar) | What is inside the parts |
| **Adapter** | `palette/`, `mcp/` | Turning outside input (a key, ⌘K, an MCP call) into a feature's command | Feature logic: they call `cmds`, never internals |

## 3. Inside a feature folder: fixed file roles

A feature uses only the files it needs. The names are fixed, so the same question always has the same file.

| File | Role | May use | Must not |
|---|---|---|---|
| `mod.rs` | The surface: `//!` doc (CONTEXT term, spec, ADR), private `mod` lines, `pub use` of what other folders may call, the entry fns (`panel(w)`, `page(w, id)`, `group(w)`). ≤ ~200 lines | its own files | hold logic; `pub mod` (submodules stay private) |
| `state.rs` | `pub struct <Area>State { signals… }`: `Copy`, built once by `ws`. The feature's whole memory while the window is open | `kit`, `log_core`, `nsh_core` | import `Ws`, another feature, or do work |
| `actions.rs` | What can be done: `pub fn do_x(w: Ws, …)`. The **only** writer of this feature's signals; pushes its Undo, shows its Toast, starts off-thread work | `ws`, its `model`/`store`, `log_core`, other features' `pub` actions | draw; read files directly (go through `store`) |
| `model.rs` (or a domain name: `rules.rs`, `runs.rs`) | Pure logic of the area: no nsh, no `Ws`; unit-tested without a window | `log_core`, std | nsh, `Ws`. Moves to `log_core` when another feature or crate needs it (R15); no line-count rule |
| `store.rs` | Reading/writing this feature's own file under the config folder | `log_core::fs_util`, serde | signals, drawing |
| screens: `panel.rs`, `tab.rs`, `page.rs`, `card.rs`, `menu.rs`, `bar.rs`, `row.rs` | `fn …(w: Ws, …) -> View`. Named after what it is on screen (CONTEXT.md words) | `ws` (read), own `actions`, `kit`, other features' **entry fns** only to embed them | write signals directly (call `actions`); disk; heavy work on the UI thread |
| `cmds.rs` | `pub fn commands() -> Vec<Command>`: every Command Palette / Keymap / MCP command of the area. Thin: args → `actions` | `palette::{Command, Ctx, Arg}`, own `actions` | logic of its own |
| `undo.rs` (optional) | The payload of this area's Undo (`pub struct <Area>Undo`) and how to put it back | own `state`, `actions` | — |

Size of a feature decides how many files it has:

- small (`otel/`, `focus/`): `mod.rs` + one screen file (+ `cmds.rs` if it has commands);
- medium: + `state.rs`, `actions.rs`;
- large (`live/`, `devices/`): the same roles, each possibly a sub-folder (`devices/settings/{mod,ssh,adb,route}.rs`).

A screen file over ~600 lines splits by part of the screen (`files/{list,toolbar,transfers}.rs`), never by "helpers".

## 4. Rules of interaction

**R1 — Direction.** `shell → features → ws → kit → log_core`. A feature's `state.rs` uses only `kit`/`log_core`. `kit` never uses `ws` or a feature.

**R2 — Surface only.** From outside its folder a feature is reached only as `crate::<feature>::Item` (what `mod.rs` re-exports). `crate::live::held::Foo` from another folder is a build error, because submodules are private.

**R3 — One writer.** A signal is written only by its feature's `actions.rs`. Another feature that needs the change calls that action (`search::set_query(w, q)`), it never `w.search.query.set(…)`.

**R4 — Registries live in `shell/registry.rs`.** The only list of all features: their commands (`palette` asks the registry), their pages (`Page` → `page(w, id)`), right-dock panels, Bottom View groups, Settings pages. A new feature = one folder + one line per registry it joins. No `more_cmds.rs`-style catch-alls.

**R5 — Adapters call commands.** `palette/` and `mcp/` run a feature through its `cmds.rs` (`Ctx` + args), or read through `pub` query fns the feature exports. `mcp/` holds protocol (tools, bridge, gate, target), not feature logic.

**R6 — Undo is owned by the feature.** `ws::Undo` is a thin enum: `Undo::Marks(marks::Undo)`, `Undo::Highlight(highlight::Undo)`… The feature defines the payload and how to restore it.

**R7 — Disk only in `store.rs` or `log_core`.** Screens and actions never touch `std::fs` / `config_file` directly.

**R8 — Work off the UI thread lives in `model`/`log_core`.** `actions` starts it; screens only read results.

**R9 — Tests mirror folders.** Unit tests in the file (`#[cfg(test)] mod tests`). Integration tests in `tests/<binary>/<feature>_*.rs`; a model test that needs no window belongs to `log_core`.

**R10 — Only `lib.rs` and `main.rs` at the top of `src/`.** No `_ui`, `_tab`, `_pane`, `_cmds`, `_store` suffix anywhere: the folder says the feature, the file says the role. No `utils/`, `helpers/`, `common/`.

**R11 — No cycles between features.** Feature → feature `use` is acyclic; shared parts move down, or a third feature orchestrates.

**R12 — Owner by state.** A file that writes a feature's signals is that feature's. A screen belongs to the feature whose term names what it shows. A file that fits two features does two jobs: split it.

**R13 — Shared folders take a closed list.** `kit/`, `ws/`, `shell/` hold only what ADR 0048 lists; a type written by one feature lives there even if others read it. No `utils/`, `helpers/`, `common/`, `shared/`, `misc/`.

**R14 — Every folder has a charter** (`mod.rs` `//!`): term(s), Belongs here, Not here → where. No term in two charters.

**R15 — Sub-folders split a role**, never open a meaning; two levels at most; `model.rs` → `log_core` only when a second user appears.

The ambiguous pairs these rules settle (review 2026-12-21):

| Pair | Today's file | Settled by |
|---|---|---|
| `filter/` ↔ `highlight/` | `filter_hl.rs` | R12 split: `filter/compute.rs` (passing rows) + `highlight/paint.rs` (paints); if kept as one pass, `filter/` owns it, `highlight/` reads |
| `search/` ↔ `filter/` ↔ `view/` | `view_bar.rs`, `view_share.rs` | bar is a `view/` screen embedding `search::field`; share writes several features' state through their actions → `view/share.rs` as orchestrator (R11) |
| `view/` ↔ `inspector/` | `time_delta.rs` | arithmetic → `log_core`; status bar Δt → `view/`; Time band → `inspector/` |
| `files/` ↔ `spaces/` | `picker_ui.rs`, `copy_one_file.rs` | picker writes picker state → `files/`; it calls `spaces::open`. Copy one file reads a Live Log Space, writes nothing of it → `live/` |
| `terminal/` ↔ `live/` ↔ `devices/` | `term_input.rs` | input state written by the Terminal → `terminal/input.rs`; Log Terminal embeds it |
| `kit/` ↔ feature | `layers.rs`, `ansi.rs` | on R13's list (text spans; ANSI is a text span source) → `kit/` |
| `ws/` ↔ feature | `Page`, `TabView` | on R13's list → `ws/`; anything else → its writer |
| `model.rs` ↔ `log_core` | `ruler.rs`, `files_view.rs` | one user each → stay in their feature's `model.rs` until a second appears |
| sub-folders | `devices/settings/` | R15: same meaning, split by section |

## 5. Where does a new file go? (decision order, ADR 0048)

1. Works without a window and needed by more than one feature or crate → `log_core/src/<area>/`.
2. Writes some feature's signals → that feature (R12).
3. On R13's closed list → `kit/`, `ws/`, `shell/`.
4. A screen → the feature whose term names what it shows; §3 picks the file.
5. The folder's charter (R14) takes it; two charters seem to → split the file.
6. None fits → add the term to `CONTEXT.md`, then a top-level folder (R15).

## 6. Folder by folder

Each row: target file ← today's file(s). "→ core" = moves to `log_core` (ticket 02).

### L2 `ws/` — window state

| File | Responsibility | From |
|---|---|---|
| `mod.rs` | `Ws`: one `Copy` handle of the window, composed of `<Area>State`s (`w.search`, `w.marks`, `w.view`, …) plus window refs (`list`, `hscroll`) | `state.rs` (struct part) |
| `ids.rs` | `ViewId`, `GroupId`, `TabView`, `Page`, `Panel`, `LeftPanel` | `state.rs` |
| `undo.rs` | `Undo` (wrapper enum), the stack, ⌘Z dispatch to the owning feature | `state.rs` |
| `toast.rs` | `Toast`, `ToastButton`, `ToastAction` | `state.rs` |

### L1 `kit/` — building blocks

| File | Responsibility | From |
|---|---|---|
| `mod.rs` | icons, sizes, small builders | `kit.rs` |
| `overlay.rs` | popovers on `nsh_base::Popover` | `overlay_kit.rs` |
| `text_layers.rs` | coloured spans over a line's text | `layers.rs` |
| `ansi.rs` | program output in palette colors | `ansi.rs` |
| `tokens.rs`, `themes.rs`, `colors.rs`, `fonts.rs` | the one color store, theme catalog, computed grounds, built-in fonts | same names |
| `os_words.rs` | Finder / Explorer / This Mac words | `os_words.rs` |

### L4 `shell/` — the window frame

| File | Responsibility | From |
|---|---|---|
| `mod.rs` | the window's root layout: title, left dock, center, right dock, status bar | parts of `lib.rs`/`state.rs` |
| `title.rs`, `left_dock.rs`, `right_dock.rs`, `status_bar.rs` | the frame parts; they host features' entry fns | same names |
| `page.rs` | center of a non-log tab: `Page` → feature `page()` | `page.rs` |
| `start.rs` | start page with no Log Space | `start.rs` |
| `registry.rs` | R4: lists of commands, pages, panels, groups, settings pages | `palette_ui.rs` list + `more_cmds.rs` |
| `boot.rs` | window start: fonts, themes, stores loaded, MCP started | from `main.rs`/`lib.rs` |

### L3 features

**`spaces/`** — Log Spaces as the user manages them (CONTEXT: Spaces)

| File | Responsibility | From |
|---|---|---|
| `mod.rs` | surface | — |
| `state.rs` | `spaces`, `tabs`, shown space signals | `state.rs` |
| `actions.rs` | open/show/close/remove/rename a Log Space, files in it | `state.rs`, `actions.rs` |
| `entry.rs` | `SpaceEntry` and what a Log Space is without a tab | `saved.rs` |
| `store.rs` | saving the Log Spaces list | `saved.rs` (save part) |
| `tab_bar.rs` | the tab bar | `tab_bar.rs` |
| `menu.rs` | right-click / ⋯ menu of a Log Space row | `actions.rs` |
| `ask.rs` | Rename card | `space_ask.rs` |
| `cleanup.rs` | clearing what a removed Log Space left | `space_cleanup.rs` |
| `row_order.rs` | Row Order and Rotation Chain direction | `row_order.rs` |
| `warm.rs` | Warm Tab Budget | `warm.rs` |
| `waiting.rs` | the words of a tab whose file is not there yet | `program_log.rs` |
| `cmds.rs` | Log Space commands | `space_cmds.rs` |
| → core | the merged timeline of a Static Log Space | `space.rs` → `log_core::workspace` |

**`view/`** — the Main View (CONTEXT: Views)

| File | Responsibility | From |
|---|---|---|
| `grid.rs` | rows, column headers | `grid.rs` |
| `columns.rs` | Column Resize Handle, guide line | `col_resize.rs` |
| `ruler.rs` | overview ruler drawing (math → core) | `grid.rs` part, `ruler.rs` → core |
| `ruler_lens.rs` | the Ruler Lens | `ruler_lens.rs` |
| `bar.rs` | view bar: Search field + Go to time | `view_bar.rs` |
| `nav.rs` | landmarks, Time Gap mark | `view_nav.rs` |
| `share.rs` | Copy/Paste View Settings | `view_share.rs` |
| `cmds.rs` | View commands | `view_cmds.rs` |
| `testing.rs` | test bridge (feature `testing`) | `view_testing.rs` |

**`inspector/`** — the Inspector group of the Bottom View

`panel.rs` ← `inspector.rs`; `pretty.rs` ← `pretty.rs`; `time_band.rs` ← `time_delta.rs` (the formatting → core with `duration_fmt`).

**`search/`** — Search and its history: `state.rs`/`actions.rs`/`model.rs` ← `search.rs`; `history.rs` ← `history.rs`; `cmds.rs` ← Regex from `more_cmds.rs`.

**`filter/`** — Filter, Time Range, Scope: `compute.rs` ← `filter_hl.rs` (off-thread passing rows; the paints part → `highlight/paint.rs`, R12); `scope.rs` ← `scope_ui.rs`; `panel.rs` ← Filter part of `right_dock.rs`; store → core ← `saved_scope_store.rs`.

**`highlight/`** — Highlight Rules and Templates: `paint.rs` ← paints part of `filter_hl.rs`; `panel.rs` ← `hl_ui.rs`; `format_templates.rs` ← `format_templates_ui.rs`; `undo.rs` ← `TemplateUndo`; → core: `hl_template.rs` (pure), `hl_template_store.rs`.

**`marks/`** — Line Selection, Markers, Bookmarks (CONTEXT: Marking): `selection.rs`, `markers.rs`, `actions.rs` ← `marks.rs` (1.6k, split by concept); `bookmarks.rs` ← `bookmarks.rs`; `export.rs` ← `bookmarks_image.rs`; `kept.rs` ← `kept_bookmarks.rs`; `undo.rs` ← `marks::Kept`; `cmds.rs` ← Markers/Bookmarks from `more_cmds.rs`.

**`focus/`** — Focus Tabs and Patterns: `tabs.rs` ← `focus_pane.rs`; `patterns.rs` ← `patterns_tab.rs`.

**`otel/`** — `model.rs` ← `otel.rs`; `traces.rs` ← `otel_tab.rs`.

**`formats/`** — Log Formats and Reader Plugins: `mod.rs`/`library.rs` ← `formats.rs`; `editor.rs` ← `log_format_ui.rs`; `plugins.rs` ← `plugins.rs`; `plugins_page.rs` ← `plugins_ui.rs`.

**`files/`** — opening local files: `picker.rs` ← `picker_ui.rs`; `index_cache.rs`, `disk_sweep.rs`, `cache_move.rs`; `cmds.rs` ← Quick Connect from `more_cmds.rs`; → core: `picker.rs` (paths, Recent), `file.rs`, `archives.rs` (unpack part).

**`terminal/`** — the Device Terminal: `console.rs` ← `terminal.rs`; `shell.rs` ← `term_shell.rs`; `input.rs` ← `term_input.rs` (also used by `live/terminal`).

**`settings/`** — the Settings tab: `page.rs` ← `settings.rs`; `prefs.rs` ← `prefs.rs`; `appearance.rs` ← `theme_ui.rs`; `font_picker.rs` ← `font_ui.rs`; `cmds.rs` ← `settings_cmds.rs`.

**`diagnostics/`** — `save.rs` ← `diagnostics.rs`; `activity.rs`; `perf_monitor.rs`; `probe.rs`.

**`live/`** (kept) — split `mod.rs` (2.4k) into `state.rs`/`actions.rs`; `held.rs` (4.3k) by concept; + `follow_browser.rs`, `copy_one_file.rs` (R12: reads a Live Log Space); `live_sources.rs` → core.

**`devices/`** (kept, screens only) — `device/` → `log_core::device`; `settings.rs` (2.6k) → `settings/` sub-folder per section; `files.rs` (2.2k) → `files/` sub-folder; `files_view.rs` (no nsh) → core.

**`commands/`, `compare/`, `bottom/`** — already follow §3 (`model`, `store`, `engine`, `tab`, `dock`, `cmds`, `layout`, `view`, `dnd`); only `mod.rs` thinned.

### Adapters

**`palette/`** — `mod.rs`/`card.rs` ← `palette_ui.rs` (the ⌘K card and `Command`); `args.rs` ← `cmd_args.rs`; `ctx.rs` ← `cmd_ctx.rs`; its own `cmds.rs` (Command Palette toggle). `more_cmds.rs` disappears: each command goes to its feature's `cmds.rs`.

**`mcp/`** — protocol only (`bridge`, `gate`, `target`, `tools`, `logbuf`, `status`); tools call features' `cmds`/queries. `agent_group.rs` → `mcp/agent_groups.rs` (or `agents/` if Agent Groups grow a screen of their own). `NOTES.md` leaves `src/`.

## 7. Example: one interaction end to end

"Add a Highlight Rule" from three entry points:

```
⌘K row ──► palette ──┐
MCP call ─► mcp ─────┼─► highlight::cmds  ─► highlight::actions::add_rule(w, rule)
Panel "+" ► highlight::panel ─────────────┘          │
                                                     ├─ writes w.highlight.* (R3)
                                                     ├─ pushes Undo::Highlight(..) (R6)
                                                     ├─ highlight store / log_core (R7)
                                                     └─ filter::actions::repaint(w)  (R2: other feature's pub action)
view::grid reads w.highlight + filter results ─► rows painted
```

## 8. Migration (fits tickets 02–06)

1. **02** engine out: everything marked "→ core".
2. **03** pure moves into this map; old paths kept by `pub use`.
3. **04** `lib.rs` = map; tests on new paths.
4. **05** role split inside folders: `state.rs` (Ws decomposed — maintainability 03), `actions.rs`, thin `mod.rs`, `more_cmds` dissolved, R2 made a build error (private submodules).
5. **06** guard script: R10 + "no `pub mod` inside a feature" + "no `std::fs` outside `store.rs`".
