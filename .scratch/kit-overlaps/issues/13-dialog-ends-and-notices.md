# 13: Dialog ends and notices

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22 (`../reviews/`).

Blocked by: 08, 09.

- [x] `dialog_foot` has its own top room (6 callers add `.pt_1()`), and a form with a line over it (Add Device, Device Settings, Compare)
- [x] Files' five questions use it: buttons at the right, the main one last, like every other dialog. Check that three buttons fit in 300 pt
- [x] The host key question has one order and one pair of words (`dev-trust`, `set-test-trust`)
- [x] `message_bar(intent, text, actions)` (Fluent MessageBar) for the seven hand-made notices: `dev-lost`, `dev-browser-lost`, `cmds-banner`, `cmd-note`, `format-ask`, `format-origin`, `cmds-add-panel`
- [x] Compare and the Open picker stand on `dialog_surface`

Left: the top bars of Compare and Add Device have no kit piece.
