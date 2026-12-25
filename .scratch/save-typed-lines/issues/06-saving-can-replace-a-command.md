# 06: Saving can replace a command, and Undo then deletes it

**What to build:** saving a line never changes a command that is already in the file.

**Type:** bug. **Severity:** high: it loses the user's command. **Blocked by:** None.

**Status:** ready-for-agent

`check_name` and `free_name` look at the commands loaded; `store::put(f, None, …)` replaces one of that name in the file. The two differ when:

- `commands.toml` is good TOML with one entry the app refuses (a wrong `types` word, a bad name): none of its commands is loaded. The row offers `deploy`, Enter replaces the user's `/deploy`, nothing says "Saved", and ⌘Z removes it
- the file was changed outside the app less than 2 s before

New Command writes the same way.

- [ ] A new command whose name is in the file is refused, and the file stays as it is
- [ ] Saving reads the file again first
- [ ] A file whose commands cannot be loaded is said in the row, which stays open
- [ ] Tests: both cases, for the Terminal's row and for New Command

## Comments

2026-12-25, review of `main` at dd1f6b5c. Read through, not run: `commands/actions.rs` `save_line`, `add_command`; `commands/store.rs` `put`; `commands/model.rs` `parse_set`.
