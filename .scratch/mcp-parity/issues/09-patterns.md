# 09: Patterns tab

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Only `patterns.show` exists and it returns nothing. ADR-0042 (line-patterns).

- [ ] Read: `patterns.list {since?, sort?, find?, limit}` returning pattern id, text, count, first/last row and time, rhythm (patterns_tab.rs:348, log_core::pattern). Works on an Agent Tab.
- [ ] `patterns.values {id}` (∅ opens values; :706/:916).
- [ ] `patterns.go {id, first|last|next|prev}` (:701/:702/:450).
- [ ] `patterns.focus {id, value?}` (:715/:925) and `patterns.unfocus {id}` (right_dock.rs:720–766).
- [ ] `patterns.hide {id}` into the Scope (:725/:742) and `patterns.show_again {id}` (:785).
- [ ] `patterns.since {…}` window (:967–:972/:1023).
