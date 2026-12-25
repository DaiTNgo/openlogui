# 09: Rename… from the title bar edits the name in place

Status: done
Type: enhancement
Blocked by: none

ADR 0054: a new name is typed in place of the name. The sidebar's rows do that; the title bar's menu asks in a dialog, as its row in the sidebar may be out of sight (left dock closed).

**What to do:** a third place for `spaces::ask`: the name in the title bar turns into the field. Enter and a press elsewhere keep it, Esc puts the old one back, the bar keeps its height. "Use ‹format› for every file?" asked from there hangs under the name (`Place::At` hangs above its control today, which has no room at the top of the window).

- [x] Headless: Rename… from the title with the left dock closed: the field is in the title bar; Enter keeps, Esc restores
- [x] Headless: the same in a File View renames the file's name here
- [x] The palette's Rename still asks in a dialog

## Comments

2026-12-25. In main (3639cd6d). `Place::Title` in `spaces/ask.rs`; the rows of the sidebar and the title share `rename_field`. Found on the way and fixed: renaming a file of a Static Log Space in its File View went to the whole Log Space; the File View stays now, from the sidebar too. Tests: `views/title_bar.rs`, `devices_files/source_file_set_format.rs`. Unit tests and the related tests pass with main 76b5bdf0 merged in.
