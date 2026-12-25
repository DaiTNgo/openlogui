# 07: Small gaps of the saved row

**Type:** bug. **Severity:** low. **Blocked by:** None.

**Status:** done

- [x] The row's Undo, then ⌘Z on an older change of My commands (another command deleted or moved after saving) brings the saved command back: that step holds the whole file. Only the other change goes back
- [x] The row closes by itself when its line is dropped past the console's limit, or with Clear in the console's menu: the keyboard focus goes to the prompt, as with Esc and ×
- [x] The shell starts again and its old folder is gone: the next line runs in the login folder but is saved with `cd` to the old one (`terminal/shell.rs`, `rd.gone`, never tells `Term::cwd`; the prompt shows the old folder too)
- [x] A test that the field has the focus with its name selected: the tests of today would pass without it

## Comments

2026-12-25, review of `main` at dd1f6b5c. Read through, not run.

2026-12-25: Fixed on `claude/save-typed-lines-fixes`. The row's Undo takes the command out of the files kept by later changes too. The new focus test found one more: the name was never selected, as `select_all` is for text that is no field's; `set_selection` is used. The path field of Device Files (`devices/files/path.rs`) had the same call: a path too long for the field was not selected; fixed too.
