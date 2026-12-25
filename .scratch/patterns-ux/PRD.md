# Patterns: the details of a pattern beside the list

**Goal:** choosing a pattern shows at once what differs between its lines, and the list stays where it is.

**Status:** direction A accepted by the user on 2026-12-24. Mockup: `mockup.html` (A, "bên cạnh"). No code changed yet.

## Problems today

From the user's screenshots of 2026-12-24 and `crates/log_nsh/src/focus/patterns.rs`:

- The values are listed in the order of the `∅` in the text. A leading timestamp, different on every line, fills the 200 pt panel; the values worth reading are below the fold.
- A wildcard is called `∅ 1`, `∅ 2`: the user counts chips to know which one it is.
- Values are text only (`· 374 · 14%`), and a share under 1% is written `0%` (integer division).
- Pressing a value copies it. Focus on this value, Focus on pattern and Hide pattern are only in right-click menus.
- The head takes three rows. Level, First and Last keep their columns when no line has them.

## What is built

### Details (tickets 02, 03, 04)

- Pressing a row or a `∅` chip opens the details of that pattern; × closes them. While they are open, ↑ ↓ change the pattern they show. The list keeps its order and its scroll.
- Beside the list when the group is at least 660 pt wide (list at least 360, details at least 300), with a splitter; below the list otherwise.
- From the top: the pattern's whole text, wrapped, with its chips; **Focus on pattern**, **Hide pattern**, previous and next line, "k of n"; the 32-column chart, larger, with the first and last time (line numbers when the log has no times); the wildcards.
- The wildcards are in three groups, in this order:
  1. **Varied** (at least 2 values, and at least one of them on several lines): a title with the name, `∅n` and the number of values, then the 5 most frequent, each with a bar, count and share.
  2. **Same on every line**: one line, "always 502".
  3. **Different on every line**: one line, "different on every line, first …".
- Inside a group the order is that of the text. The numbers `∅n` stay those of the text, as `patterns.values` and `patterns.focus` use them.
- Pressing a value turns Focus on this value on or off. Copy value stays in its menu.

### Names of wildcards (ticket 02)

Only from the text of the pattern, never guessed:

| Wildcard | Name |
|---|---|
| `user=∅`, `order=#∅` | `user`, `order` |
| `depth ∅`, the word before it is constant | `after depth` |
| `POST ∅ ∅`, the second one | `after POST, 2nd` |
| no constant word before it | `start` |

The mockup writes `source`, `status` and `last word` for some of them. Those are illustrations: nothing in the pattern says them.

### Hover (ticket 05)

The pointer or the keyboard's focus on a chip shows its name and its 3 most frequent values. Nothing in the list moves.

### Head and columns (tickets 07, 08)

- One row: Find in patterns, the summary, level, sort, New since, Main View | Focus. It wraps in a narrow column.
- First and Last leave the list while the details are beside it (the details say them) and in a narrow column. Sort is a dropdown, so every order stays reachable.
- A column no pattern has a value for is not drawn, and one line says why.

## Decisions

- **Kept from ADR-0042:** the mining; `∅` in the list, not values; grouping never hides what it grouped; Hide writes the Scope, Focus the Filter; at most 100 000 lines are read for values, in the background, kept nowhere; the pattern's text is never cut.
- **Changed, by accepting A:** the values are no longer "under the row"; pressing a value focuses instead of copying.
- **Decided by the user on 2026-12-24:** Focus from the details does not bring a Focus Tab in front when that would cover Patterns (same column). Today it does, and the user would lose the details at each press. The toast says what happened, with Undo.
- Rejected: details inside the row (B). They push the other patterns out of sight.

## Not here

Anomaly marks (spike, drop), comparing two periods, export of values, multi-selection of patterns, any change to mining or masking.

## Tickets

| # | What | Blocked by |
|---|------|------------|
| 01 | The order of the list is the order it says | — |
| 02 | Each wildcard has a name, a kind and its number of values | — |
| 03 | The details of the chosen pattern, beside the list | 02 |
| 04 | Splitter, and below the list when narrow | 03 |
| 05 | Values on hover of a chip | 03 |
| 06 | Focus on a value inside a word (`user=∅`) | — |
| 07 | The head is one row, with sort and level | 03 |
| 08 | No empty columns | 07 |
| 09 | Show all values of a wildcard | 03 |

03, 04, 05, 07, 08 and 09 all edit `focus/patterns.rs`: one at a time. 01, 02 and 06 can run beside each other.

## For every ticket

- The same commit updates `openspec/specs/line-patterns/spec.md` and the `CONTEXT.md` terms it changes (**Patterns**, **Values behind a wildcard**).
- Looks come from `kit`; a new look goes into `kit`, not into the feature. `scripts/check_layout.sh` passes.
- Only the related tests run: `patterns_tab`, `patterns_hover`, `patterns_scope` in `tests/views`, and the `pattern` tests of `log_core`, through `scripts/agent-cargo.sh`.
- `patterns.rs` is 1,238 lines: the details go into `focus/patterns/details.rs`.

## Sources

Datadog Pattern Inspector (values on hover, then a side panel), CloudWatch Logs (inspect pane with token values), OpenObserve (value popover with bars and shares; Include and Exclude in the details), Dynatrace (sidebar with the value distribution), Grafana Logs Drilldown (Include and Exclude on the row).
