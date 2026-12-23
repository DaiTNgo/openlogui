# 12: The Add Device / Device Settings form must not shift

**Status:** ready-for-human — rules 1-7, 9-11 done (2026-12-23); left: rule 8 (needs a scrollbar gutter in nsh)

Design: canvas artboard 11 "No layout shift". Follows the owner's rule (memory: no shift on hover or tab switch) and `.scratch/ui-tokens-layout-shift`.

## What shifts today (read in code, not yet measured)

- `ssh_fill::host_suggestions`: the "From ~/.ssh/config" chips are made again on every keystroke in Host, in a wrapping row between Host and User; the count of chips changes the rows below.
- Under-field errors and the foot's error line appear after Add/Test and add a line.
- Test's note and its questions (host key, secret) are inserted under the Test row (`test_row.rs`).
- The sign-in note is reserved by `SIGN_IN_NOTE_H`/`HINT_LINE_H` as a minimum, but a wrapping note can still push; the Key file field pushes by design.
- `sections()` is a single `dynamic` rebuilt when kind, sign-in, asks, route, tags, agents, jump list or Allow devices change: the whole form is made again (scroll offset and focus are at risk).
- The route line wraps by length; the keepalive line changes with the numbers; a forward rule's warning appears while the listen address is typed.
- A selected segment or section in the index changes weight (width) in places.

## Rules (what to build)

1. One slot under every field or row for hint and error; the error replaces the hint; the slot keeps one line's height. User and Port share the slot below their row.
2. Suggestions from `~/.ssh/config` are a popup over the form under Host, not inline chips.
3. Sign in has a pane tall as its tallest variant; Agent and Password sit at its top.
4. The route line holds two lines; longer chains shorten in the middle, full path on hover and focus.
5. The foot's status is one line: the result, or the cause in a few words (ellipsis), then a Details link. The full message, the next step and the technical text open in a popover over the form (button or Enter on Details, Esc or Close shuts it, Copy details). Test has one width for "Test" and "Stop"; buttons never move.
6. Test results go to the foot, questions to a dialog; nothing is inserted into the form.
7. Selected state changes colour and background only, never weight or border width; focus is a box shadow.
8. The body reserves its scrollbar gutter.
9. Add rule sits in the Port forwards heading line; each rule's Listen on slot says "This computer only" or, in warning colour, "Anyone on your network can use this".
10. Only the user's own action may grow the form, and only downward from the control pressed (a Route option, Add rule, New Jump Server). The dialog's size never depends on content.
11. Rebuild only the region that changed; keep scroll offset and focus.

## Check

A test that sets each state in turn (empty, error, long text, each Route option, Test running, result, question open) and asserts that the position of every field above the changing region is the same.

## Done (2026-12-23)

- Rule 11: each part of the form is its own region (`settings::region`), so a segment, box or switch keeps its focus and the form its scroll. All below Connect with is still made again when the kind changes (ADB: also its adb server). Segments inside the ADB sections were not touched.
- Check: `devices_files/device_form_positions.rs`.
- Focus as box shadow: not done. The kit has no box-shadow focus; segments and boxes show focus as a ground (fields: border colour), which moves nothing.
- Rule 8 skipped: needs nsh.
