# 05: `{…}` in a typed line is taken for a value

**What to build:** braces that were part of a typed line stay as typed when the command runs.

**Type:** bug. **Severity:** high: the command does something else without a word. **Blocked by:** None.

**Status:** ready-for-agent

- `!git stash show stash@{1}` runs as `stash@`, another stash; `!grep -E '^[0-9]{3} ' f` runs as `'^[0-9] '`
- `{device}`, `{user}` and a Device Variable's name are replaced too, `${user}` included
- Changing the Script in the command's tab turns `${TAG}` into a value that must be typed, `<TAG>`

The other way round: in `{ ./deploy.sh {env} || echo failed; }` the `{env}` a user adds later is not found, since `vars_of` pairs the group's `{` with the first `}`. The group is put there by ticket 03.

**Decided** (by the user, 2026-12-25): `\{1}` in Script means the text `{1}`; saving a line writes it only where the engine would replace something. The price is a `\` the user sees when editing such a line.

- [ ] The three lines above run as typed after being saved, and still after an edit elsewhere in the form
- [ ] A `${NAME}` of the shell is never a value
- [ ] `{env}` inside `{ …; }` is found
- [ ] Tests in `commands/engine.rs` and `commands/model.rs`; a headless one for `stash@{1}`

## Comments

2026-12-25, review of `main` at dd1f6b5c. `fill`, `fill_device` (`commands/engine.rs`), `vars_of`, `args_for` (`commands/model.rs`). Older than this folder, except the group.
