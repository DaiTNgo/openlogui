# 02: Errors of a field are said in the status bar

**What to build:** each refusal shows under the field that was typed in, and stays until the text changes.

**Severity:** high: the user must act on it, and it is far away and gone after 6 s. **Blocked by:** none.

**Status:** ready-for-agent

| Where | What happens now |
|---|---|
| "Save as command" in the Terminal: `commands/actions.rs:426`, `:429`; form in `live/console/panel.rs` | A bad or taken name is said in the status bar; the form shows nothing. Done on 2026-12-25 by `save-typed-lines` 02 |
| "+ Custom token" in the Log Format editor: `formats/editor/page.rs:628` | An empty or bad name or regex is said in the status bar; the form shows nothing |
| Save of a Log Format: `formats/editor/form.rs:366` | A bad name goes to `fmt.note` in the editor, but a disk error goes to the status bar |
| Go to time: `view/bar.rs` `go_to_field` | The field turns red; why is only in the hover tooltip, and Enter shows no reason |

- [ ] Use `message_slot` and `error_when`, as `devices/name_dialog.rs` does; a slot keeps its height, so nothing shifts
- [ ] The typed text stays and the focus is in the wrong field
- [ ] A taken command name offers a free one, as Name this Device does
- [ ] Go to time: Enter on a wrong time shows the reason under the field
- [ ] The MCP and palette calls still return the same error text
- [ ] Tests: `terminal_commands` (save form: done), `views` (custom token, Go to time)
