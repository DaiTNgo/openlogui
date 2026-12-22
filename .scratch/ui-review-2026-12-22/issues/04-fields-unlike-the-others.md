# 04: Port forward and New Jump Server fields behave unlike the others

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None; easier after `nsh-base-components/11` (one text field).

`forwards.rs` `rule_field` is a copy of `field_hint` that lost two things:

- No error edge: a refused rule focuses the wrong field and says why under Listen on, but the field itself is not outlined (its border is always `theme().border`), even when the wrong one is on the second row (To, Port).
- Enter does nothing in the Add Device dialog, where it is Add in every other one-line field.

New Jump Server (`jump_new.rs`): Enter does nothing in its fields either (`field_hint` submits only for `ADDING`); it should be "Add and use".

Every rule's button is just "Delete", and its two fields are both "Port": a screen reader cannot tell which rule or which end.

- [ ] Error edge on the field that is wrong
- [ ] Enter: Add in a rule, Add and use in the panel
- [ ] Labels for screen readers name the rule and the end
