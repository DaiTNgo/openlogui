# Breaking the feature cycle: the order and the allowed moves (2026-12-21)

Replaces the "intended direction" line and the "Fix" sections of tickets 13, 17, 18, 20, which
told agents to move feature code into `ws/` or to add callbacks on `Ws`. That hid the cycle
instead of cutting it (review of `claude/log-nsh-cycles`) and is now forbidden.

## The order (high -> low)

Derived from the code: the order that leaves the fewest feature -> feature `use` against it
(90 files in 40 pairs on main `5cb16c03`). `python3 .scratch/log-nsh-layout/back_edges.py [folder ...]`
lists what is left.

`compare, inspector, mcp, view, search, focus, settings, marks, bottom, otel, palette, live,
commands, terminal, spaces, filter, highlight, devices, files, formats, diagnostics`

Since 2026-12-25 the list is `ORDER` in `scripts/feature_graph.py`, and `scripts/check_layout.sh` fails on a use
against it: change it there.

Above them: `shell/`. Below them: `command/`, `ws/`, `kit/`, `log_core`. A feature may `use`
only features after it in this list.

What the order means: `live` (following sources) orchestrates `devices`, `files`, `terminal`
and `spaces`; the Log Space model (`spaces`) sits under everything that shows or follows it.

## Allowed moves (pick the first that fits)

1. **Pure, no UI** (data types, parsing, counting, paths, disk helpers): to `log_core`.
2. **Belongs to the other feature** (R12: the feature whose state it writes, or whose term names it):
   move the fn or file there. A Follow button's action writes `live` state, so `follow` code is
   `live/`'s; a file that draws the Log Space tab bar and opens Compare is not the model's.
3. **Split the file**: the part that calls up moves up to the caller's feature, or to `shell/`
   for window furniture (tab bar, docks) that composes several features.
4. **Pass it in**: the higher feature calls the lower one and passes a value or a closure as a
   plain fn parameter at that call site (`lower::list(w, |path| live::follow(w, path))`).
5. **A third feature that orchestrates both** (R11): only with a charter (`scripts/check_charters.py`)
   and a term in `CONTEXT.md`; say why in the ticket.

6. **React to shared state**: when a lower feature changes state that `ws/` holds by R13
   (the open Pages, the shown Page, a Toast) and a higher feature must react, the higher feature
   installs an `Effect` on that `ws` signal in its own `install`/`start` fn. It reads downward; no
   registry. Example: `show_page`/`close_page` only change `w.pages`/`w.page` and live in `ws/`
   (Page is on R13's list); Compare's "a Compare tab shows: read its Log Spaces" and the Device and
   Command "tab closed: let go" become Effects in `compare/`, `devices/`, `commands/`. The user's
   close (the tab's x, the close Command) goes through `shell/`, which first asks the Format editor
   and Device "changes not saved" checks, then calls `ws::close_page`.

## Forbidden

- New files or new items in `ws/`, `command/` or `kit/` (kit takes only a generic widget or
  text helper with no product meaning; say which in the commit).
- Fn-pointer tables, `OnceLock`/`thread_local!` registries, callback or hook fields on `Ws`,
  global `static` slots of closures: any way of calling a feature without `use`-ing it.
- `pub(crate)` widening of a feature's fields (R3).
- Re-exports that make a moved item look like it still lives in the old folder, except a
  `// layout shim: ticket NN` for tests, and remove it if nothing uses it.

## Wave 2 (2026-12-21, after `impl Ws` became fns): 78 files in 33 pairs

`back_edges.py` now also counts `shell` (top) and `command`, `ws`, `kit` (bottom).

| Wave 2 | Source folders |
|---|---|
| A | `devices/`, `files/` |
| B | `live/`, `spaces/`, `ws/`, `command/` (also owns moving `show_page`/`close_page` to `ws/`, move 6) |
| C | every other feature folder |

## Wave 1: who does what (by source folder, so the agents touch different files)

| Ticket | Source folders | Back edges on main |
|---|---|---|
| 17 | `devices/`, `files/` | devices -> live 11, files -> spaces 6, files -> live 6, devices -> spaces 3, devices -> commands 2, files -> devices, devices -> palette, devices -> mcp |
| 13 | `spaces/` | spaces -> live 10, -> compare 5, -> marks 2, -> view, -> focus, -> commands, -> bottom |
| 18 | `search/`, `highlight/`, `focus/`, `filter/`, `marks/`, `palette/`, `view/`, `settings/` | settings -> mcp 2, search/highlight/focus/filter -> view 2 each, filter -> spaces 2, view -> mcp, palette -> view, marks -> view, highlight -> spaces, focus -> search, filter -> live |
| 20 | `terminal/`, `formats/`, `diagnostics/`, `bottom/`, `otel/`, `live/` | terminal -> commands 5, formats -> spaces 2, diagnostics -> files 2, bottom -> marks 2, and seven single edges |

A fix may move code into the target folder (move 2); that is fine. When the back edge
`a -> b` is gone, so is the job; edges between two folders in the right order are not yours.
