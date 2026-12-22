# 01: Selected Filter Values come first; the Filter and the Scope share one list

**Status:** needs-triage

**Blocked by:** `.scratch/signal-placement/issues/03` (column list keyed on names, not counts). Do it after 03 unless 03 is not scheduled; then this ticket keys the memo itself.

Decided in a grilling session 2026-12-22. See ADR-0049 (`docs/adr/0049-*.md`).

## What happens

A column's value list is most frequent first, Custom Values on top. Ticked values are scattered through it. The Filter list (`column_row`, `right_dock.rs` ~773-960) and the Scope list (`right_dock.rs` ~443-495) are two copies: the Scope has no "Find or add value" and cuts at `take(200)`; it also has a block of set conditions (~306-345).

## What to build

1. **One list component** for both. Input: the column's `ColInfo.values`, the Custom Values, a reader for `value_state(folded)` and a writer (Filter or Scope). Has the "Find or add value" field. No 200 cut (a column holds at most 1000 values, CONTEXT rule 15).
2. **A pure function** `order_values(values, customs, state_of, previous_order, search) -> Vec<Row>` (in `log_core` or the list's module, no GPUI) that returns the rows in order:
   - selected group: Show, then Hide (Custom Values Show/Hide among them in their state), each most frequent first;
   - then off Custom Values, then the other values most frequent first;
   - with a search: only matching values, same grouping.
3. **Frozen order.** Sort when the column opens, when the search text changes, when the Log Space changes. A press on a checkbox keeps the row in place. A Live value is appended at the end; changed counts never reorder. Key the memo on the ordered names, not the counts.
4. **Label.** "Selected · n" and a thin line under the group, only when n > 0. n counts values, not rows. Nothing sticky: label, selected group and rest are in the one scroll area (`COLUMN_VALUES_MAX_H`).
5. **Scope:** remove the block of set conditions; keep the hint and "Clear all".
6. CONTEXT.md Filter Value text (already edited with this ticket's docs) and a `test_id` for the label: `fsel-{key}`.

## Done when

- [ ] Unit tests for `order_values`: no selection (same order as today); Show before Hide; selected Custom Value in the group, off Custom Value first of the rest; search keeps only matches and drops a non-matching selected value; a value toggled keeps its place when `previous_order` is given; a new value is appended; a changed count does not reorder.
- [ ] A GUI test: tick three values of a column in a row; they do not move; close and open the column: they are on top under "Selected · 3".
- [ ] The Scope column has the search field and lists more than 200 values.
- [ ] Only the related tests run (`cargo test --test <name>`, no `cargo build`); `scripts/check_layout.sh` passes.

## Comments

2026-12-22, UI (`crates/log_nsh`):

- The component is `filter/values.rs`. The pure function is `log_core::value_order` (`sort`, `hold`), not `order_values`.
- Scope only: a value listed since the last sort stays in the list though it is no longer detected. A Static Log Space is read again under its new Scope, so otherwise a value pressed back to Off would leave and come back at the end. The Filter does not do this (CONTEXT L12).
- Scope cards fold, and their search text is cleared, when the Log Space changes, as the Filter's do. The next open sorts.
- Scope cards also show for a column with a condition and no detected values, a column the Log Format does not have, and Message (only while the Scope has a text for it).
- A value that has a state and was never detected while the card was open reads in folded (lower case) form.
- `tests/views/scope_menu.rs` presses `id:scope-level-error` (the removed block) and counts Tabs from `scope-add-text`; both need updating.
- Open: a SOURCE condition on a Static Log Space (moved from an old saved view by `move_sources_to_scope`) has no control that unticks it: Sources is Live only and "Clear all" keeps sources. Only "Show all lines" and ⌘Z remain.
