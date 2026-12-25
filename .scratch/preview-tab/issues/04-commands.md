# 04: Commands in the Preview Tab

Status: done
Type: task
Blocked by: 01, 05

**What to build:** a click on a Command in the Commands dock opens its editor in the Preview Tab. A double click, or ▷, runs it as today, and keeps the tab.

- It becomes a kept tab when anything in the form is typed or chosen, or when it runs.
- A Command just created, and one opened from a Log Terminal or a menu, opens kept.
- **Keep Tab** is in its tab's right-click menu (ticket 05) while it is a preview.

**Watch out:**
- A Command's text is written to its file 300 ms after the last key (`WRITE_AFTER`). Typing keeps the tab, so a replace should never meet a waiting write; the guard still checks (`waits`, `bad`), and a running command.
- What the last run printed is lost with the tab: a tab with output is kept.
- Tabs of Commands go by name, and two Sets may have the same name. `open_tab` then changes the draft of the tab that is there: a preview stays a preview, a kept tab stays kept, and a running one refuses as today.
- `open_tab` fills the draft before it shows the page; `commands/cmds.rs` writes what waits and stops the run by an Effect on `w.pages`. Check that a replace leaves the new draft as it is.

- [x] Three Commands clicked: one tab, on the third
- [x] One letter typed, then another Command clicked: both tabs there, the text written to its file
- [x] A double click runs in one kept tab; clicking elsewhere does not stop it or lose its output
- [x] Two Commands of one name in two Sets, clicked in turn: one tab, showing the second
- [x] A Command renamed while its tab is the preview: the tab follows the new name and is kept
- [x] Spec `terminal-command` and `CONTEXT.md` updated; the `terminal_commands` tests of the dock pass

## Comments

- `commands/tab_work.rs` compares the draft and the run; another Set's command of the same name is not a change.
- What a command printed stays by its name when its tab closes, so only a new run counts as work.
