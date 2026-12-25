# 01: The keyboard moves through the Main View

Status: ready-for-human

**Blocked by:** none.

## What happens

No key moves the current line or scrolls the Main View.

## Do

In the Main View, the keys move the current (selected) line and bring it into sight; the Inspector follows it.

| Keys | macOS | Windows / Linux |
|---|---|---|
| Line up / down | ↑ ↓ | ↑ ↓ |
| Page up / down | PageUp, PageDown | PageUp, PageDown |
| First / last line | Home, End, ⌘↑, ⌘↓ | Home, End, Ctrl+Home, Ctrl+End |

- A page is the rows the list shows, less one (as `devices/list.rs` does).
- With no current line, ↓ and PageDown take the first line in sight, ↑ and PageUp the last in sight.
- A held key repeats.
- Live: going up away from the last line turns Follow off, as scrolling does. End / ⌘↓ goes to the last line and turns Follow on.
- The keys do nothing while a text field or a Log Terminal has the cursor, or while a page is in front of the log.
- A list or menu that has the keys keeps them: Palette, Search and Find history, Patterns, Traces, Devices, Files, menus.
- ↑↓ are Fixed Keys (`log_core::keymap`). Page and first/last are Commands of the Keymap, listed on the Keymap page and in the Command Palette (ADR 0053).
- Update the Shortcuts paragraph of `CONTEXT.md`.

The lines selected in the gutter stay as they are, as on a click on a line's text. ⇧ + arrows to extend that selection is not part of this ticket.

## Done when

- A test in the `views` target covers each row of the table, the two ends of the file, a filtered view, and ↑ with the Search field focused (nothing moves).
- A Live test: PageUp turns Follow off, End turns it on; neither is undone by a trim (see `flood-interactions/01`, `02`).
- One step on a file of 1,000,000 lines draws no more than a click on a line does (`nsh-smooth-scroll/04`).

## Comments

2026-12-25, branch `claude/keyboard-scroll-01`. Written, **nothing compiled or run** (parallel agents: code only). Only `scripts/check_layout.sh` ran (ok).

Written:
- `view/move_keys.rs`: the keys, the move, bringing into sight. `target` (pure) and `reveal` are what 02 can reuse.
- Keymap Commands `navigate.page_up`, `page_down`, `first_line`, `last_line` (`log_core::keymap`), in the Command Palette and `tests/registry_order.txt`. Not in the menu bar.
- Live: `live::leave_end` and `follow_within` (`live/install.rs`); one line of `view/grid/list.rs`.
- Tests, unrun: unit tests in `move_keys.rs` and `keymap.rs`, `tests/views/move_keys.rs`, `page_up_leaves_the_end_and_end_follows_again_over_trims` in `tests/live/live_trim.rs`.

Choices:
- The four Commands are bound by the Main View, not by the palette's registry: the registry binds again whenever a Command changes, which would take the keys from a list that bound them before.
- Going up while following turns Follow off even when the last row stays in sight. It stays off while the view is within a row of the end; there, scrolling back down does not turn it on (Follow, End or ⌘⌥F do).
- "A filtered view": the Filter never narrows the Main View, so the test checks that ↓ still takes the next line.
- After the Focus Tab's lines were pressed, the keys do nothing until the Main View is pressed (02 gives them to the Focus Tab).

Not done: no test that a step on 1,000,000 lines draws no more than a click (a step is the click's `ListKind::press` and at most one scroll). Not tried in the real window.

Tests run 2026-12-25: `views` move_keys 3/3 and `live` live_trim pass, log_nsh lib and focus/follow/palette/keymap tests 724/725 (the one failure, the unlisted `Circle` icon, is not from this change and is fixed on main by 5d7b6242), log_core keymap 9/9. Fixed in the tests: a Focus Tab opens at its end, so they press lines it shows there; the Ctrl+Home/End test is built off macOS only (Keymap defaults follow the build system, so it has not run). Not tried in the real window.
