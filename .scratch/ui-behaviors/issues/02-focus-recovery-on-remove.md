# 02: Focus goes to a neighbor when a row is removed or undone

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None.

When the focused row of a list is removed (× on a Highlight Rule or Bookmark, removing a Filter value, Undo of an add), nothing sends focus to a neighbor. Only nsh-base's `Toolbar` does this (`roving.rs`: the next enabled item, else the one before). Searched nsh-base 0.10.1 and log_nsh on 2026-12-22: no generic recovery in either. On the keyboard the user loses their place and Tab starts again from the top of the window.

ui-sdk's rule (createFocusRecovery): when the focused item leaves, walk the stable order from its place; the next one still there first, else the previous, else let focus go.

## Done 2026-12-22 (branch `claude/ui-behaviors-02-focus-recovery-f65a0f`; code written, **no build, no test run**: AGENTS.md)

### Where focus goes today (read from the code, not run)

| List | What removes a row | Focus after × / delete | After Undo |
|---|---|---|---|
| Highlight Rules (`highlight/panel.rs` `rule_row`) | × `hl-remove-{id}` → `fh.remove_rule` | Nothing sends it: the focused × is gone, focus falls to the window | `put_back` sets state; nothing focuses the returned row |
| Bookmarks (`marks/bookmarks.rs` `card_head`) | × `bm-{k}-remove` → `remove_bookmark` | Same: lost | Same (`Undo::Marks` sets `kept`) |
| Filter (`filter/panel.rs` `column_row`) | × `fremove-{key}` (the column island and its values). Custom values and pattern chips: no ×, so no row leaves | Lost | Same |
| Devices (`devices/dock.rs` `row`) | "Delete Device…" asks on the row, `devices::remove` | Lost (the row view, then its question, leave) | Not undoable ("This cannot be undone") |
| Commands (`commands/dock.rs` `row`) | row menu Delete / Remove from this Project → `commands::actions` | Lost | Banner Undo restores the files; nothing focuses the row |

Only nsh-base `Toolbar` recovers. The Terminal's pinned chips (`terminal/console.rs` `pins_row`) are not a removal list: no change.

### What was built

- [x] Table above.
- [x] Helper `crates/log_nsh/src/kit/row_focus.rs`: `RowFocus<K>` and the pure `neighbor(removed, before, after)` (next still there in the list's order, else previous, else none). It watches the list's keys from state (`RowFocus::new(|| keys)`, an `effect`), so it needs no call in any remove action and covers every way a row leaves (×, menu, Palette, MCP, Undo of an add). The focus target of each row carries `.element_ref(&rf.item(&key)).on_focus(rf.on_focus(&key)).on_blur(rf.on_blur(&key))`; focus is given 30 ms later (after the list is built again), like `terminal::cmds::focus`.
- [x] Used in: Highlight Rules (× of the rule), Bookmarks (× of the card head), Filter column islands (× of the island), Devices (the row), Commands (the row). Order is the list's state (`fh.rules`, the `Shown` memo, `fh.shown`, `dev.list` filtered, the commands as the dock lists them), never element order.
- [x] Undo of a remove: the key that held focus when it left is remembered (`back`); when it reappears, it gets focus. Only that key does: an add never takes focus from the field being typed in.
- [x] Test: `kit::row_focus::tests` (unrun): first, middle, last, only row, rows that left together, list order over key order. The effect and focus calls are not covered by a test.

### Not verified / limits

- Nothing compiled or run. Check first: `.on_focus`/`.on_blur`/`.element_ref` on the `View` builders used (buttons.rs and inputs use them elsewhere); that a pressable `view()` takes keyboard focus (the Devices and Commands rows, on macOS and web "where Tab stops at it"); that Highlight Rule and Bookmark ids come back the same after Undo.
- Bookmarks is a virtual list: a neighbor card whose head is off-screen has no element, so `focus()` does nothing there.
- Only the control carrying the ref is tracked (the ×, or the row). Focus on another control of the row (switch, pin) when the row is removed is not recovered.
- Filter: only the column islands have a ×; "removing a Filter value" (ADR-0049) has no removal control for custom values today.
- Placement: `kit/`'s closed list (ADR 0048 R13) does not name a behavior. It sits in `kit/` because it knows no feature and no `Ws` and five features use it; no feature folder fits five users. Needs an ADR 0048 amendment (add "row behaviors") or a move; `check_layout.sh` passes.
- Merge: ported onto ticket 01's branch (main layout, 2026-12-22): wirings in `highlight/panel.rs`, `filter/panel.rs`, `marks/bookmarks.rs`, `devices/dock.rs`, `commands/dock.rs`, a few lines each; ticket 01's grips and keys are untouched.
