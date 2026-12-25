# 0048. log_nsh Is Vertical Slices in a Layered Modular Monolith

> **Status: accepted (2026-12-21).** Decided with the review `.scratch/log-nsh-layout/` (PRD, `design.md`).

## Context

`crates/log_nsh/src` has 93 files at one level (~57k lines) next to 7 folders. Related files are grouped only by name prefix (`hl_*`, `view_*`, `term*`, `otel*`), suffixes `_ui`, `_tab`, `_pane` mean the same thing, and Command Palette commands live both in top-level `*_cmds.rs` files and in folders' `cmds.rs`. `device/` (no UI) and `devices/` (its screens) read as a typo. UI-free modules (`device/`, `picker`, `file`, `space`, the stores) sit in the UI crate. `state.rs` (the `Ws` handle) imports features and features reach into each other's files, so dependencies run both ways. No rule said where a new file goes, so each move was argued again.

## Decision

`log_nsh` is organized as **vertical slices (package by feature) in a layered modular monolith**. It combines known patterns, each with one job:

| Pattern | What it decides here |
|---|---|
| Vertical slices / package by feature (Screaming Architecture) | One folder per `CONTEXT.md` area, holding that area end to end: state, actions, screens, commands, store |
| Layered architecture (strict) | Five layers, `use` only downward: `shell/` → features → `command/` → `ws/` → `kit/` → `log_core` |
| Functional core, imperative shell | Pure logic (`model.rs`, `log_core`) has no nsh and no `Ws`; actions and screens wrap it |
| Unidirectional data flow | State → `actions.rs` (the one writer) → screens read and call actions |
| Ports and adapters (light) | `palette/` and `mcp/` turn outside input into a feature's commands; `store.rs` is the only way to disk |
| Registry / composition root | `shell/registry.rs` is the one list of every feature's commands, pages, panels, groups |
| Modular monolith | One crate, but a feature's submodules are private: other folders reach only what its `mod.rs` exports |

### Layers

| Layer | Folder | Holds | Must not |
|---|---|---|---|
| L4 | `shell/` | window frame (title, docks, status bar), page routing, start page, `registry.rs`, boot | logic of a feature |
| L3 | feature folders | one `CONTEXT.md` area each | draw another feature's screen; write another feature's signals |
| L2.5 | `command/` | the Command contract every feature's `cmds.rs` builds; imports `ws/`, `kit/`, `log_core`, no feature | name a feature |
| L2 | `ws/` | the `Ws` handle composed of features' `state.rs`; shared ids (`ViewId`, `TabView`, `Page`, `Panel`); `Undo` wrapper; `Toast` | call feature code (only `ws/mod.rs` and `ws/undo.rs` name feature types: the fields of `Ws`, the variants of `Undo`) |
| L1 | `kit/` | builders, icons, Tokens, themes, fonts, popovers, text layers, OS words | know a feature or `Ws` |
| L0 | `log_core` | everything that works without a window | depend on a UI crate (`scripts/check_core_deps.sh`) |

A feature's `state.rs` is a leaf (signals only, `kit`/`log_core` imports), so `ws/` holds it without depending on the rest of the feature.

### File roles inside a feature

Fixed names; a feature uses only those it needs.

| File | Role |
|---|---|
| `mod.rs` | surface: doc (CONTEXT term, spec, ADR), private `mod` lines, `pub use`, entry fns (`panel(w)`, `page(w, id)`); no logic, ≤ ~200 lines |
| `state.rs` | `<Area>State` of signals; no `Ws` import |
| `actions.rs` | what can be done; the only writer of the area's signals; pushes its Undo, shows its Toast |
| `model.rs` (or a domain name) | pure logic of this feature only, unit-tested without a window; moves to `log_core` when another feature or crate needs it (R15) |
| `store.rs` | the area's file on disk |
| `panel.rs`, `tab.rs`, `page.rs`, `card.rs`, `menu.rs`, `bar.rs`, `row.rs` | screens, named by `CONTEXT.md` words; read state, call actions |
| `cmds.rs` | `commands() -> Vec<Command>` for Palette, Keymap and MCP; thin |
| `undo.rs` | the area's Undo payload and how it is put back |

### Rules

- **R1** Dependencies go down the layers only.
- **R2** From outside, a feature is `crate::<feature>::Item`; submodules are private, so the compiler enforces it.
  Methods on `Ws` are defined only in `ws/`; a feature exposes free fns taking `w: Ws`, so every call between features is a `use` the guards see (amendment 2026-12-21).
- **R3** One writer per signal: other features call the owner's `actions`. A feature's signals are `pub(in crate::<feature>)` with `ReadSignal` accessors for other folders, so a `.set()` from another feature does not compile. What can be tested without a `Ws` does not live in `actions.rs` or a screen: it goes to `model.rs` (R8).
- **R4** `shell/registry.rs` is the only list of all features; no catch-all files (`more_cmds.rs`).
- **R5** `palette/` and `mcp/` call `cmds` or exported queries, never internals.
- **R6** `ws::Undo` wraps per-feature Undo types.
- **R7** Disk only in `store.rs` or `log_core`.
- **R8** Work off the UI thread lives in `model` / `log_core`.
- **R9** Tests mirror folders: unit tests in the file, integration tests in `tests/<binary>/<feature>_*.rs`.
- **R10** Only `lib.rs` and `main.rs` at the top of `src/`; no `_ui` / `_tab` / `_pane` / `_cmds` / `_store` suffixes; no `utils/`, `helpers/`, `common/`.
- **R11** No cycles between features: the graph of feature → feature `use` is acyclic. When two features need each other, the shared part moves down (`ws/` for ids, `log_core` for logic), or a third feature orchestrates both and neither calls it (added 2026-12-21).
  The features have an order, high to low, and one may `use` only those after it: compare, inspector, mcp, view, search, focus, settings, marks, bottom, otel, palette, live, commands, terminal, spaces, filter, highlight, devices, files, formats, diagnostics. `ORDER` in `scripts/feature_graph.py` is that list, and the guard fails on the first use against it, before a second one closes a cycle. A new feature takes a place in it; moving one is a change to both (amendment 2026-12-25).

### One right place for every file (R12–R15, added 2026-12-21)

A folder means one thing, so two people placing the same file pick the same folder. No folder is "generic enough" to take a file that also fits elsewhere.

- **R12 Owner by state, not by feeling.**
  - A file that **writes** a feature's signals belongs to that feature (R3 makes the answer unique).
  - A file that writes no state (a screen) belongs to the feature whose `CONTEXT.md` term names **the thing on screen**: the Δt in the Inspector is `inspector/band.rs`; the Δt arithmetic belongs to no screen and goes to `log_core`, or, while it needs a `Space`, to `spaces/timeline/time_band.rs` (an agent reads it through `mcp`, which is below `inspector`; amended 2026-12-22 when merging mcp-parity). The Pretty layout of JSON is pure and is `log_core::pretty_json`.
  - A file that fits two features is doing two jobs: split it (`filter_hl.rs` → `filter/compute.rs` + `highlight/paint.rs`). If one pass must compute both for speed, the file belongs to the feature that produces the result, and the other only reads it.
- **R13 Shared folders take a closed list only.**
  - `kit/`: builders, icons, sizes, Tokens, themes, fonts, popovers, text spans, OS words, row focus. Builders are buttons, switches and ticks with their rows, fields and dropdown triggers, chips, cards and dialogs, headings, notes and message slots (amendment 2026-12-22, ADR-0047). `kit/book/` is the Widget Book, which shows every builder (debug builds only; amendment 2026-12-22).
  - `ws/`: `Ws`, ids (`ViewId`, `GroupId`, `TabView`), `Page` / `Panel` / `LeftPanel`, `Undo`, `Toast`. A type written by one feature lives in that feature even when others read it.
  - `command/`: the Command contract (`Command`, `Here`, `Ctx`, `Arg`, `Level`) and nothing that names a feature; a low folder of shared vocabulary above `ws/` and below the features (amendment 2026-12-21).
  - `shell/`: window frame, `registry.rs`, boot.
  - `ws/` also holds **shared navigation state written by several features**, as bare signals (`selected`, `left`, `side`, `panel`, `shown`, `mirror`, `user_key`): their writers span the order (`command/ctx.rs` below every feature, `shell/`, `view/`, `spaces/`, `commands/`), so any single owner would be a back edge. Every other `Ws` field is a handle owned by one feature (amendment 2026-12-22). The tabs of pages are of this kind too: `pages`, `page` and `tab_order` (the user's tabs as dragged), the last written by the functions of `ws/ids.rs` only (amendment 2026-12-25).
  - Adding a kind of thing to these lists is an amendment to this ADR. No `utils/`, `helpers/`, `common/`, `shared/`, `misc/` at any depth.
- **R14 Every folder has a charter** in its `mod.rs` `//!` doc: its `CONTEXT.md` term(s), **Belongs here**, **Not here → goes to X**. No term is claimed by two charters (checked by the guard). Example, `search/`: belongs: Search, Matches, Search History; not here: Filter → `filter/`, Focus Find → `focus/`, the view bar's field → `view/bar.rs` calls `search::field(w)`.
- **R15 Sub-folders split a role, never open a new meaning.**
  - A sub-folder appears when one role file passes ~600 lines (`devices/settings/{ssh,adb,route}.rs` is still Device Settings).
  - A new `CONTEXT.md` term is a new top-level feature, never nested in another.
  - At most two levels: `feature/role/`.
  - `model.rs` vs `log_core`: pure logic used by **this feature only** stays in its `model.rs`; it moves to `log_core` when a second feature or crate needs it. No line-count rule.

### Where a new file goes

Ask in this order; the first answer wins.

1. Works without a window (no nsh, no `Ws`) and is needed by more than one feature or crate → `log_core/src/<area>/`.
2. Does it write some feature's signals? → that feature (R12).
3. Is it on R13's closed list? → `kit/`, `ws/` or `shell/`.
4. Is it a screen? → the feature whose term names what it shows (R12); the role table picks the file.
5. Does the folder's charter (R14) take it? If two charters seem to, the file does two jobs: split it.
6. None fits → add the term to `CONTEXT.md` first, then a top-level folder (R15).

### Code-only folder names

`shell`, `ws`, `kit`, `diagnostics`, `palette` (Command Palette) are code words, not `CONTEXT.md` terms; every other folder is a `CONTEXT.md` area. The folder-by-folder map (today's file → target file, with its responsibility) is `.scratch/log-nsh-layout/design.md` §6.

## Consequences

- Moves are pure (`git mv`, path fixes, `pub use` for old test paths), one commit per folder, after the parallel `claude/reuse-*` branches are merged or dropped (tickets `log-nsh-layout/02`–`04`).
- `Ws` is split into per-feature states and `more_cmds.rs` dissolves into features' `cmds.rs` (ticket 05, with `maintainability/03`).
- UI-free modules move to `log_core` (ticket 02): `device/` becomes `log_core::device`, so `devices/` holds screens only.
- A guard script checks R1, R7, R10, R11, "no `pub mod` in a feature" and "no term in two charters" (tickets 06, 08, 11).
- Until the moves land, new code already follows the role table and placement order, so the flat top level does not grow.
- Known gaps for someone new adding a feature, tracked as `log-nsh-layout/07`–`10`: no add-a-feature guide or scaffold, the R11 graph check not yet built, R3 not yet enforced by the compiler, no feature → test binary map.
- Every folder gets its charter (R14) in the moves of ticket 03, written from `design.md` §6; ticket 11 tracks it and the two-charter check.
