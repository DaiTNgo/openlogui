# 05: `{…}` in a typed line is taken for a value

**What to build:** braces that were part of a typed line stay as typed when the command runs.

**Type:** bug. **Severity:** high: the command does something else without a word. **Blocked by:** None.

**Status:** done

- `!git stash show stash@{1}` runs as `stash@`, another stash; `!grep -E '^[0-9]{3} ' f` runs as `'^[0-9] '`
- `{device}`, `{user}` and a Device Variable's name are replaced too, `${user}` included
- Changing the Script in the command's tab turns `${TAG}` into a value that must be typed, `<TAG>`

The other way round: in `{ ./deploy.sh {env} || echo failed; }` the `{env}` a user adds later is not found, since `vars_of` pairs the group's `{` with the first `}`. The group is put there by ticket 03.

**Decided** (by the user, 2026-12-25): `\{1}` in Script means the text `{1}`; saving a line writes it only where the engine would replace something. The price is a `\` the user sees when editing such a line.

- [x] The three lines above run as typed after being saved, and still after an edit elsewhere in the form
- [x] A `${NAME}` of the shell is never a value
- [x] `{env}` inside `{ …; }` is found
- [x] Tests in `commands/engine.rs` and `commands/model.rs`; a headless one for `stash@{1}`

## Comments

2026-12-25, review of `main` at dd1f6b5c. `fill`, `fill_device` (`commands/engine.rs`), `vars_of`, `args_for` (`commands/model.rs`). Older than this folder, except the group.

2026-12-25: Fixed on `claude/save-typed-lines-fixes`. One reader of a step, `model::pieces`, is used wherever a value is looked for or put in. `\{name}` is the text `{name}`; `${NAME}` and a template's `{{end}}` are never values. What is put in is not filled again, so a typed `{1}` stays. The price: `C:\logs\{file}` in a Script written by hand now means the text `{file}`; write `C:/logs/{file}`, or put the folder in a Device Variable.
