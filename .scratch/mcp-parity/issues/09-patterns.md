# 09: Patterns tab

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None.

Only `patterns.show` exists and it returns nothing. ADR-0042 (line-patterns).

- [x] Read: `patterns.list {since?, sort?, find?, limit}` returning pattern id, text, count, first/last row and time, rhythm (patterns_tab.rs:348, log_core::pattern). Works on an Agent Tab.
- [x] `patterns.values {id}` (∅ opens values; :706/:916).
- [x] `patterns.go {id, first|last|next|prev}` (:701/:702/:450).
- [x] `patterns.focus {id, value?}` (:715/:925) and `patterns.unfocus {id}` (right_dock.rs:720–766).
- [x] `patterns.hide {id}` into the Scope (:725/:742) and `patterns.show_again {id}` (:785).
- [x] `patterns.since {…}` window (:967–:972/:1023).

## Comments

**2026-12-25:** Already there: list, values, go, focus, unfocus, hide, show_again (`focus/patterns/cmds.rs`). Added: `patterns.since` (`since` or `from`: line, break, opened; `only_new`) for the user's own tab, as its New since menu does (`patterns.list` has a `since` of its own, for reading). Fixed: on a Live Log Space whose lines keep coming every call answered "still counting"; a Command now waits up to 250 ms for a Scan of at most 20 000 lines. Test: `tests/terminal_commands/patterns_compare_commands.rs`; the Live fix has none.
