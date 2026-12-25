# 06: Split `focus/tabs.rs`

**Type:** task (moves, no behaviour change)

**Status:** needs-triage

**Blocked by:** the merge of `claude/flood-interactions` (changes this file). Same rule as `log-nsh-layout/05` (R15, ~600 lines).

## Problem

`log_nsh/src/focus/tabs.rs` has 2,084 lines and five reasons to change:

| Lines (about) | Job | Goes to |
|---|---|---|
| 76–345 | the pane's state `Fp`, `Listed`, `Hits` | `focus/state.rs` |
| 355–980 | which lines the tab lists, kept up as a Live batch comes | `focus/listed.rs`; the pure steps (`with_traces`, `cut_traced`, `list_step`, `since_merge`, `add_hits`, `cut_hits`) with their tests to `focus/model.rs` |
| 984–1295 | Find | `focus/find.rs` |
| 1300–1550 | opening, closing, switching tabs, their menu | `focus/tabs.rs` |
| 1551–1720 | copy, export, the count's words | `focus/export.rs`, `focus/find.rs` |

It also has the state and the actions in one file, so `pub(in crate::focus)` protects nothing inside the folder.

Other long single fns seen, for whoever next works there: `path_row` (`devices/files/path.rs:79`, 465 lines: state, folder lookup and drawing in one), `menu_items` (`live/ui.rs:555`, 286).

- [ ] No file of `focus/` over ~600 lines
- [ ] The pure steps are tested without a window
