# 08: The title can name the wrong Project; its crumbs are built twice

Status: done
Type: bug
Blocked by: none

**1. Wrong Project.** `project` (`shell/title.rs`) falls back to the folder the app was started in whenever no file is read. An Agent Tab on a Log Space not read yet has none (`view/tab_view.rs`, `follow`), so with the app started inside Project P the title says `P / name` for a log outside P. The fallback is for "no tab" only (01).
Fix: the fallback only for `Shown::Nothing`; else no Project until the file is known, or the Project of the Log Space's first source, which is known before it is read. Found by reading: reproduce it first.

**2. Crumbs.** `crumb` and `project_crumb` differ in weight and color only, and the box that shrinks a name is written four times. One `crumb` that takes its text, one box.

**3. Tests that prove less than 01 and 02 ask:**
- [x] A long name: the ▾ is still whole on screen
- [x] The tooltip: "3 files in …" and `prod-2:/…`
- [x] `Project / name` in the running app; an Agent Tab, read and not read; a Compare
- [x] Right click on the name; Space; the menu opens under the name

## Comments

2026-12-25. Built in main (cbb13d3a). Tests: `views/title_bar.rs`. A Log Space not read takes its Project from its first source on this computer, else none is named.
