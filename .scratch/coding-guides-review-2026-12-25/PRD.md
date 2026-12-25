# PRD: log_nsh against the NSH Coding Guides (2026-12-25)

Status: needs-triage

Read from source only, against https://nsh.dev/docs/coding-guides/ (v0.11.0, the version of the crates). Nothing was compiled, run or measured, and no code was changed. The working tree had uncommitted probes of `.scratch/effect-listeners/`; line numbers are from that tree.

## Verdict

The code follows the guides in most places. The one gap with a visible effect is the text size: the app never reads the system's (`font_scale()`), which matters on Windows, its target.

| Guide section | State | Evidence |
|---|---|---|
| UI foundations, theme tokens | good | one kit; raw colors only in the theme and in data or tests; guards `no_literals`, `no_own_looks`, `props_only` |
| Architecture | good | ADR 0048 and `check_layout.sh`; gaps are in `solid-review-2026-12-25` |
| Runs once / runs again | good | the 10 virtual lists read (of 12) take their row through a `computed`; none keeps a row's state in the cell |
| Stable identity | good | `each` keyed by domain id or value. One key by place: `devices/settings/forwards.rs:55`, harmless as its fields read by place too |
| Text size | **broken on Windows** | tickets 01, 02 |
| Lists and large data | two lists are not virtual | ticket 03 |
| Focus | 30 focus calls behind a fixed wait | ticket 04 |
| Feedback loops, copied signals | a few effects copy what could be computed | ticket 05 |
| Cursor | pointing hand on every control | ticket 06 |
| Async, errors | good where read | export and save failures reach the toast. Not every `spawn` (169 matches) was read |
| Tests | good | headless, by press and test id, six binaries |

## Tickets

| # | Ticket | Severity | Status |
|---|---|---|---|
| 01 | The app's text measures ignore the system's text size | high on Windows | done, in local main |
| 02 | Fixed heights do not grow with the text | med | done, in local main |
| 03 | Device Files and the picker on a Device build every row | med | done, in local main |
| 04 | Focus moves after a fixed wait | low | done, in local main |
| 05 | Effects that copy state which could be computed | low | done, in local main |
| 06 | The pointing hand is on every control | low | done, in local main |
| 07 | Keys after a press on a file row go to the Shell | high on macOS | done, in local main |
| 08 | A sidebar menu closes when its row is made again | med | done, in local main |
| 09 | Other menus close when their row is made again | med | fixed on `claude/menus-stay-open`, not merged |

Order: 01, 03, then the rest. 02 after 01.

## Already ticketed, not repeated

- Effects that write files, or run on every Live batch: `effect-listeners/01`, `02`, `04`, `05`.
- No fmt, clippy or `[lints]` gate: `maintainability/01`. The `#[allow(dead_code)]` whose comment says "cannot tell without the compiler" (`focus/scan.rs:87`, `live/watch.rs:87`) would be settled by it.
- Roles without their keys, focus after a row is removed, menu buttons, visible focus: `ui-review-2026-12-22/06`, `ui-behaviors/02`, `04`, `05`.

## Not checked

The running app, a Windows machine, screen readers, contrast, `nsh test --trace`, and whether each command goes through one function from every entry point.
