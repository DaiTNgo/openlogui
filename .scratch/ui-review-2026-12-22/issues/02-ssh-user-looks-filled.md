# 02: An SSH User that looks filled is refused

**Type:** HITL (which way). **Status:** needs-triage. **Blocked by:** None.

`fields.rs` `field_hint` shows this computer's login as the placeholder of an empty SSH User ("left empty stands for the login of
this computer", says its comment). `Store::reach_problems` refuses the same empty User with "Enter a user", and the label is `User *`.
The New Jump Server panel does the same. The user sees a name in the field, presses Add or Test, and is told to enter one.

- [ ] Recommended: empty means the login, as OpenSSH does: drop the refusal and the `*`, save and connect with the login
- [ ] Else: keep it required and use a placeholder that cannot be read as a value ("deploy"), and fix the comment
- [ ] Same rule in the form, the panel, Test and MCP's device commands
