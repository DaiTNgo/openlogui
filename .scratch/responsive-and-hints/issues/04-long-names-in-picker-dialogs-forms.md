# 04: Long names in the picker, dialogs and forms

**Type:** AFK. **Status:** needs-info. **Blocked by:** None.

The width of the window is not the cause: a name from the user has no bound.

| Where | Seen |
|---|---|
| `live/picker.rs:891` `pk-live-into`, `live/open_picker/local.rs` `pk-into` | "into …" target cut hard by 27-272, by 716 with a long command, even at 1280. The menu's item overflows by 782 |
| `devices/settings/route.rs:210` `set-route` | A long host is cut hard by 342 |
| `devices/settings/adb.rs` found Device rows | Overflow by 123-190 (measured at 187ef464; the file changed since, check again) |
| Device form foot | "Not tested yet" over Save by 25 |
| `devices/settings/meta.rs:108` `set-agents-line` | Overflows by 37 |
| Delete dialog | "… cannot be undone" overflows by 17 |
| `commands/tab.rs:827` `cmd-saved` | 149 past the edge; the Result pane goes off the window |

**Do:** names shrink with "…" and a tooltip; paths and hosts keep their end where that tells them apart. A sentence wraps. Menus get a maximum width. Command page: Result goes under the form when narrow.

- [ ] Each row above tested with a name of 120 characters, at 720 and 1280

## Comments

2026-12-23, implemented without cargo (parallel sessions): nothing is compiled or run.
- Picker: the "into" Log Space and the Device in the sentence (`name_tok`) and the file (`name_word`) give way with a tooltip; a long menu choice is cut inside the menu's fixed width, with a tooltip (`kit::menu_choice_row`); Options' Into segments cut a name in its middle at 20.
- Route line: a hop is cut in its middle, the whole path in a wrapping tooltip. Found adb rows, the foot's Test words and error, the Agents line, the Remove question and Files' Delete question: shrink, cut or wrap.
- Command page: there is no side-by-side Result pane in the current code (Edit and Result are one view each); what left the window was the Result button. The head's name, Set and "saved as you type" now give way.
- The checkbox stays open: `tests/devices_files/long_names.rs` has the 720 / 1280 cases for the picker, Device Settings and the command page, but was not run. No case for Files' Delete question (it needs a connected Device's file list).

2026-12-23, after the merge (`claude/resp-integration`): tests pass. The new test found that Run, Result and More left the window at 720 with a long Set name: fixed. Open: no test has the Files delete question.
