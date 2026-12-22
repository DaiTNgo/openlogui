# 01: Reorder by keyboard, with an announcement

**Type:** AFK. **Status:** done in code, not verified (branch claude/ui-behaviors-01-reorder-keyboard-67ffbd). **Blocked by:** None.

Bookmarks cards (⋮⋮ "Drag to reorder", `marks/bookmarks.rs:288`) and Highlight Rules ("Drag to reorder: the rule on top wins", `shell/right_dock.rs:1152`) reorder by pointer only. The only other way is the `index` argument of the Bookmark Command (`view/cmds.rs:639`, `:703`), which is for agents. A user on the keyboard cannot reorder, and nothing is announced to a screen reader when a drag drops. Order matters here: the rule on top wins.

ui-sdk's rule (createReorder): every reorder is possible by pointer and by keyboard, and says what happened.

- [x] Pick the keys following a widely adopted standard (memory: follow widely adopted standards; WAI-ARIA APG fixes none for reorder, so check what Finder, VS Code and Windows Explorer do) and record them in the ticket and CONTEXT.md. Per-OS words stay per-OS.
- [x] Highlight Rules list and Bookmarks list: move the focused row up or down with those keys; the row keeps focus after it moves.
- [~] After every reorder (key or drop) call `announce_for_accessibility` (`nsh_core::element`) with the row's name and new place ("Rule 3 of 7").
- [x] The move is one change with Undo, as the drag is today.
- [x] Filter values (ADR-0049) and Bottom View tabs (ADR-0034): list here if they reorder; leave out if they do not.
- [~] Test: moving the first row down twice gives the order a drag would; announce text checked.

Not here: drag UX (ADR-0034 stays), a new reorder component. Check first whether nsh-base gains one (ADR-0047 item 4: a gap is asked of nsh).

## Done (2026-12-22)

- **Keys: Alt+↑ / Alt+↓ (Option+↑ / Option+↓ on macOS)** on the grip (⋮⋮), which is now a Tab stop. Why: VS Code's Move Line Up/Down uses Alt+↑/↓ (Option on Mac) and the APG rearrangeable-listbox example uses Alt+↑/↓ too; Finder has no keyboard reorder and Windows Explorer none for a list's order. Plain arrows stay free for moving focus; Ctrl/Cmd/Shift with them is left alone. Term "Reorder Key" in CONTEXT.md.
- Highlight Rules: `highlight/reorder.rs` (`step_of`, `place_text`, `target`, `FilterHl::move_rule_by`) calls the drag's `move_rule`: one Undo step. Grip in `highlight/panel.rs` shows while focused (hover signal set on focus).
- Bookmarks: `marks/reorder.rs` (`Ws::move_bookmark_by`) moves among the cards of the Log Space and list shown, via `move_bookmark`: one Undo step ("Bookmark moved").
- Announcement: "Rule 3 of 7" / "Bookmark 3 of 7" via `announce_for_accessibility`; at either end "Rule 1 of 7, can't go further".
- Focus: `moved` + `moved_ref` signals (Highlights, Marks): the rebuilt grip of the moved row takes the ref, a 30 ms timeout focuses it. No helper in `kit/` (ticket 02 owns that).
- Filter values (ADR-0049) and Bottom View tabs (ADR-0034): out. Filter values: not looked up here; Bottom View tabs reorder by drag only and stay as ADR-0034 says.
- No Keymap command added: the keys are widget-local on a focused grip, not Keymap commands, so MCP parity does not ask for one. Agents already have the Bookmark `index` argument.

## Not done / not verified

- No build, no tests run (instructed). Unit tests are inline in the two `reorder.rs` files (key decode, target, text). Not written: the headless test that moves row 1 down twice and compares with a drag, and one that reads the announcement.
- Not verified: that the grip really takes focus back after the 30 ms timeout (Bookmarks list is virtual: if the moved card scrolls out, nothing is focused); that `on_key_down` on a focusable view receives Alt+arrows on macOS; that the grip's label (unchanged, no key hint) is enough; add the keys to a tooltip if the design wants a hint.
- Dropping by pointer does not announce yet (the drag's drop calls `move_rule`/`move_bookmark` directly): announce there too.
