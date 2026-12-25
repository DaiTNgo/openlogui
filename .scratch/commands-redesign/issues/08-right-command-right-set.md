# 08: The command and the Set that were chosen, and Stop always there

**What to build:** three places where the redesign acts on something else than what the user sees.

**Blocked by:** 07

**Status:** done

- [x] Move to Set › New Set… moves the command it was opened on: it carries the command's file, not only its name. Today, with `/x` in the Project and in My commands, the hidden one's row moves the Project's out of the shared file
- [x] Making the Set and moving into it is one ⌘Z
- [x] While a command runs, its tab's head has Stop, even when the command or its Set is gone or its file cannot be read. Today the button goes away and the run goes on; the old result head kept it
- [x] Edit Set writes only what was changed in it: a Project an agent added while it was open stays
- [x] A Set whose file went away while Edit Set was open is not made again: the dialog says so
- [x] A headless test for each

## Comments

2026-12-25. From the review before the merge. The first was so before the redesign as well.

2026-12-25. Done. Stop with an unreadable file is tested in `terminal_commands/commands.rs`, the rest in `command_files.rs`.
