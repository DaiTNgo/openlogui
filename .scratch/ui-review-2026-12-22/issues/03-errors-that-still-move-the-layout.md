# 03: Errors that still move the layout

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None. Rules: `ssh-add-ux-review/12` (one slot under every field).

- **Name dialog** (`name_dialog.rs` `card`): the error is an empty view until refused, then a row between the field and the buttons, so Back and Save move down as Save is pressed. Its text neither wraps nor shortens in a 380 pt card beside "Use <free name>": a long Device name pushes the button out.
- **New Jump Server** (`jump_new.rs` `body`): one error line inserted above the note and the buttons, away from the field it is about; only the first problem. The form around it says each under its own field.
- **Browser** (`connect.rs` `beside`): the result of Open a browser and Test wraps to as many lines as it has.
- Browser's Test is a section in the form while SSH and ADB have it in the foot: one place for one function.

- [ ] Name dialog: a slot of fixed height; the name shortens, "Use …" stays in view; the field gets the error edge as other fields do
- [ ] New Jump Server uses `settings::slot` under its rows, and says every problem
- [ ] Browser's Test moves to the foot (`test_and_status`), or say why not; the Open result is one line with its whole text in a tooltip
- [ ] A test takes the position of Save and Back before and after a refused name
