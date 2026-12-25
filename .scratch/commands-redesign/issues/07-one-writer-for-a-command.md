# 07: One place writes a command, and an open tab never holds old text

**What to build:** changing a command, from its tab, from ⋯ or from the dock, goes through one path in `commands/actions.rs`. The file is the truth; what a tab holds is only what is typed there and not saved yet.

Today `tab::save` writes the whole draft and `cmd_menu::write` writes the file's text with one option changed: two paths with opposite truths. Drafts outlive their closed tab, so:

- **Loses data.** Open `/x`, close its tab, change its script outside (`git pull` on `.logviewer/commands.toml`), then Rename… from the dock: the old script is written back (`cmd_menu.rs`, `rename` → `tab::save`). Opening the tab again and typing does the same; that was so before the redesign.
- **Hides an error.** A save failed and the head says so; ticking "Ask before running" clears the message while the typed script is still in no file.
- **Runs the wrong script** (before the redesign too): two Sets have `/x`; click the hidden one, close its tab, double-click the other: the hidden one's script runs, as drafts go by name only.

**Blocked by:** None

**Status:** done

- [x] `write`, `rename` and `save` live in `actions.rs` (ADR-0048: the one writer); `tab.rs` and `cmd_menu.rs` only draw and call, and no longer import each other
- [x] One `rename`, whether the tab is open or not; `save` has no rename parameter. The pin and the last output follow the name; renaming a hidden command leaves the pin of the one that hides it
- [x] Opening a command whose tab is not open takes its text from the file. The Device and the values typed last stay, as CONTEXT.md says of Run again
- [x] A draft belongs to a command of one file: another of the same name never shows or runs its script
- [x] An option changed in ⋯ while text is unsaved saves both, or leaves the error up
- [x] Rename and the options of ⋯ can be taken back with ⌘Z; the tab's name and form follow. ⌘Z after New Command then Rename leaves no tab behind
- [x] ⌘Z of Duplicate closes the copy's tab, and ⌘Z of a move puts the open tab back on its first Set
- [x] A headless test for each case above

## Comments

2026-12-25. From the review before the merge; each case was traced in the code, none was run. Undo of Duplicate matters more since every command has it.

2026-12-25. Done. More than asked: an open tab follows its file when another program or ⌘Z changes it, and the file is read again right before a command is written or opened (it was looked at only every 2 s). Tests: `terminal_commands/command_files.rs`.
