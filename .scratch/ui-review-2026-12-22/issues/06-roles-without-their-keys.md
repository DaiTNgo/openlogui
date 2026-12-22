# 06: Host suggestions and the section index: roles without their keys

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None.

- **Host suggestions** (`ssh_fill.rs` `host_with_suggestions`) are a hand-made combobox: arrows, Enter and Escape are there, but the field is not told as one (no expanded state) and the highlighted row is not announced, so a screen reader hears nothing on Down. ADR-0047 wants the gap in nsh-base `Combobox` written where it lives; it is not.
- **Section index** (`form_index.rs`) says `Tablist` / `Tab`, but arrows do not move in it and each entry is its own Tab stop: up to 7 stops before the first field. They are not tabs either: nothing is hidden, a press scrolls. A list of buttons, or one stop with arrows, is the honest form.

- [ ] Look at `Combobox` 0.10.1 again for a free-text field with suggestions; use it, or write the gap in the file and in ADR-0047's table
- [ ] Announce the highlighted Host (as nsh-base `listbox.rs` does), and expanded or collapsed on the field
- [ ] The index: one Tab stop with ↑/↓, or plain navigation; the red mark is in the entry's label ("Address, needs attention")
