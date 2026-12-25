# 01: The keyboard moves through the Main View

Status: ready-for-agent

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
