# 04: New Command asks before it writes

**What to build:** "New Command…" opens a dialog with the three things that matter when a command is made: its script, its name, its Set. The file is written on Create.

Today "+" writes an empty `/my-command` at once and opens its tab, so every slip leaves a command behind (`/my-command`, `/my-command-2`, …).

**Blocked by:** 02

**Status:** ready-for-agent

- [ ] The dialog: Script (four lines, focused), Name, Set, Cancel, Create. Nothing else
- [ ] Under Script: "One step per line. Write {name} for a value typed when it runs.", and once the script has values "Asks for {service} when it runs."
- [ ] Name follows the script's first word as "Save this line as a command" does, with a number when it is taken, until the user types in it
- [ ] A name that is not letters, digits, - and _, or is taken (a built-in, another command), is said under the field in room kept for it. Create waits for a script and a name that can be used
- [ ] Set is My commands, or the Set whose + or menu opened the dialog; it lists the Sets used here
- [ ] Enter in Name and ⌘/Ctrl+Enter anywhere create; Esc and Cancel write nothing. A press outside closes it only while nothing was typed
- [ ] Create writes the command once, unfolds its Set, clears a filter that would hide it, opens its tab on the form and says "Added /name" with Undo; Undo removes it and closes the tab
- [ ] The Command Palette's "New Command" opens the same dialog and reads "New Command…"; `commands.new` stays refused to agents
- [ ] The warning about a value after `sh -c` or `sudo` shows here too
- [ ] Headless tests: Cancel leaves the files as they were; the name suggested, taken and typed; Create from a Set's +; Undo

## Comments

2026-12-25. Frame 7 of the design. `commands::name_for` and `free_name` make the suggestion; `tab::vars_of` finds the values. The + of ticket 02 and the menu item of ticket 03 lead here; if 03 is not merged yet, its item is added by whichever lands second.
