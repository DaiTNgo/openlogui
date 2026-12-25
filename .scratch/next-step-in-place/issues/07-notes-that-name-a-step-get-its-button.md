# 07: Notes that name a next step but give no button

**What to build:** a note that tells the user to do something has the button that does it.

**Severity:** medium: the user reads the note, then has to find the control by its name. **Blocked by:** none (`say_with` exists; use the piece of 01 where there is a control pressed).

**Status:** done

| Note | Button |
|---|---|
| "Could not open …. Set an Editor in Settings › Devices." (`devices/edit.rs:377`) | Open Settings |
| "… holds the Full Read Limit — Open in full reads the whole file" (`live/files.rs:141`) | Open in full… |
| "n more files of … wait — Files per Live Glob is n" (`live/picker.rs:417`, `:560`) | Change the limit |
| "An archive opens in a Static Log Space only: switch to Open" (`live/open_picker/into.rs:66`) | Open it |
| "Changes to … were not uploaded … Edit… the file again" (`devices/edit.rs:289`, `:720`) | Show the copy. It is about unsaved work: it must not go after 6 s |
| "Saved the lines to …", "Saved the bookmarks to …" (`focus/tabs.rs:1605`, `marks/actions.rs:350`) | Show in Finder (`ToastAction::Reveal`), as a finished download has |

- [x] Each row above has its button, and it does the step itself
- [x] Labels come from `kit::os_words` where the OS differs
- [x] An agent's call keeps its text
- [x] Tests for the unsaved changes and one export

## Comments

2026-12-25. Done, on branch `claude/next-step-in-place`. Several files at the Full Read Limit open a menu of them. "Changes … were not uploaded" stays until its button or × is pressed (`Ws::say_until`); a note said over it shows for its six seconds, then it is back. Tests cover the unsaved changes and both exports; the buttons of the Editor, Files per Live Glob, the Full Read Limit and the archive are not covered by a test. Not looked at in the running app.
