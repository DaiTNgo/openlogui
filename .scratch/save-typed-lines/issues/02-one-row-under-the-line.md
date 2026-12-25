# 02: One row under the line

**What to build:** "Save as command" opens one row right under the line: `/`, the name, Save, ×. Enter saves, and the row's place says how to run it.

Today the form is close to this, but it also says "Save as" and "My commands, every Project", refuses a name in the status bar, suggests names that are taken, and tells the result far from where the user looks.

**Blocked by:** 01

**Status:** done

- [x] The row has the name field, Save and ×, nothing else (ticket 03 adds a button). The line it saves is colored as a selected row
- [x] The field has the focus with the name selected: Enter saves, typing replaces it, Esc and × close the row and write nothing. The focus then goes to the prompt
- [x] The name is the first word without its folder and extension: `./deploy.sh staging` gives `deploy`. Taken: the next free one (`deploy-2`)
- [x] An empty, bad or taken name is said under the field with the kit's `message_slot`, not in the status bar; the row stays open with what was typed
- [x] Saved, the row's place says "Saved. Type /deploy to run it." with Edit and Undo. No tab opens and the user stays in the Terminal (unlike New Command, `commands-redesign` 04)
- [x] Edit opens the command's tab. Undo removes the command, and that line with it; ⌘Z does the same
- [x] The line about the result is not repeated in the status bar
- [x] A file that cannot be written is said in the row, which stays open
- [x] One row is open at a time. While it is open the other lines show no "Save as command"
- [x] A line that only changes the folder (`cd …`) has no "Save as command", nor has one the shell could not run (exit 126 or 127). Any other failed or stopped line keeps it: `grep` ends with 1 when it finds nothing, and `tail -f` is always stopped
- [x] Lines coming while the row is open, old ones dropped past the console's limit included, never move the row to another line. `/clear` closes it
- [x] The description stays "Saved from the Terminal"
- [x] Screen readers hear the field as "Command name", and what was saved
- [x] Headless tests: Enter alone, Esc, a taken and a bad name, Undo from the row and with ⌘Z, a `cd` line, exit 127 and exit 1, old lines dropped while the row is open

## Comments

2026-12-25. Frames 1, 2 and 4 of the design. In the design every failed line loses its link; settled here to 126 and 127 only, for the reason above.

`Cmds::saving` names the line by its index, which `keep` shifts when it drops old lines; `Term::moved` counts how far, as `caused` uses it. The exit status is in `terminal::shell::End::code`, but `run_steps` gives back only whether it went well.

The row pushes the output under it down, as in the accepted design. `ui-tokens-layout-shift` 24 asked for an overlay instead: this row is opened by a press, and an overlay would hide the output just read.

2026-12-25. Done, in `live/console/save_row.rs`. The row names its line by number (`Typed::id`), not by place. Undo takes only the command out of the file (`Undo::Saved`), so the row's Undo is right even when something else was changed since. While the field has the focus the console does not scroll to new lines. ⌘Z reaches the app from the prompt only while the prompt is empty: with text in it, the field keeps the key.
