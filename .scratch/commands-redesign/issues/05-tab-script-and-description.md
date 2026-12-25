# 05: The tab: Script and Description, the rest in ⋯

**What to build:** the form is the script and one line saying what it does. Where the command lives and its rare options are in the ⋯ menu, and the head says the ones that change how it runs, so none is on without being seen.

Today the form also has Connection Types, "Ask before running", the pin and a link to the dock, its fields have no labels, and the head has a Set button, "in every Project · saved as you type" and a button that changes between Edit and Result.

**Blocked by:** None (can start immediately)

**Status:** done 2026-12-25 on `claude/commands-redesign`, merged into local main

- [x] The form: Script first, then "Description (optional)", each with a label over it; under Script the values it asks for, or how to write one
- [x] What is said today of a value stays: which Devices fill it, and the warning after `sh -c` or `sudo`
- [x] The head: `/name`, then its Set and only what differs from usual: "My commands · asks before running · ADB only". It is cut before the buttons move, whole in a tooltip. Then Edit | Result as a segmented choice, Run, ⋯
- [x] ⋯: Rename…, Move to Set ›, Shortcut… | Pin to the Terminal, Ask before running, Connection Types › | Duplicate, Delete. Pin and Ask are check items; Move to Set checks the Set it is in and ends with "New Set…"; Shortcut shows its key and opens the Keymap
- [x] The dock row's menu is the same list with Run… first, made by the same function
- [x] Connection Types: SSH and ADB, both checked when the file names none. Unchecking one leaves the other; the last cannot be unchecked; both checked writes none
- [x] Types written by hand that run no command are still said in the form, with Clear
- [x] Rename… is a small dialog as a Device's: refused names are said there, the pin and what it last printed follow the name. The name field of the head is gone
- [x] Duplicate makes a copy in the same Set and opens it; of a built-in, in My commands. A built-in opens to read, and its ⋯ has Pin, Shortcut and Duplicate only
- [x] Script and Description save as they are typed, as today; a file that could not be written is said in the head in place of the Set
- [x] "Open the Commands dock" is gone
- [x] `CONTEXT.md`: **Terminal Command** says where its options are
- [x] Headless tests: each item of ⋯ changes the file or the pins; the head's words; Connection Types' last check; a rename taken and refused. The tests on `cmd-view`, `cmd-set`, `cmd-saved` and `cmd-bad` follow

## Comments

2026-12-25. Frames 1 and 8 of the design. "Ask before running" is less visible in a menu than in the form: accepted by the user with the compact version, the head says it once it is on.

2026-12-25. Done. A rename is refused while the command runs. Rename and the options of ⋯ are not taken back with ⌘Z, as typing in the form is not. Not seen in the running app.
