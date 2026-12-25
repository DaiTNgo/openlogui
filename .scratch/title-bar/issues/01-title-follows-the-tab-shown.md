# 01: The title follows the tab shown

Status: done
Type: task
Blocked by: none

**Problem:** `title` (`shell/title.rs`) names `w.file`. `show_page` (`ws/ids.rs`) changes only `w.page`, so with Settings or a Device open the title bar should still name the log behind it. Read in the code, not seen in the app: reproduce it first in a headless test.
Also, a file in no Project shows the app's name, which says nothing about where the user is, and `static` repeats the status bar's "Static · 1 file".

**What to build:**

| Tab shown | Title bar |
|---|---|
| A Log Space, in a Project | `payments / api-prod` |
| A Log Space, in no Project | `api-prod` |
| One file of a Log Space alone (File View) | the Log Space's name, then the file's |
| Settings, a Log Format, a Device, a Command, a Compare | the name its tab has, alone |
| No tab | the Project when the app was started in one, else nothing |

- The app's name is never shown here. The window's own title (`main.rs`: Dock, window list) keeps `APP_NAME`.
- `static` and `live` go. The status bar says both.
- The Project is plain text: it loses its hover ground, since a press does nothing.
- The page's name comes from the same place as its tab's, not a second list (a Compare's is `compare::label`).
- The name's tooltip gives the whole name when it is cut, and the path: the full path for one file, "3 files in ~/logs/payments" for several (`common_dir` in `left_dock.rs`), `prod-2:/var/log/api/app.log` for a Remote File.

**Watch out:**
- `project_name` returns `APP_NAME` when there is no Project, and its unit tests say so: it becomes an `Option`.
- It asks the disk, so it stays a memo on `w.build`: a Live batch must not run it again.
- With an Agent Tab shown, the title is that tab's Log Space.

- [x] Headless: open a log, then Settings, then a Device: the title names each, and the log again after closing them
- [x] Headless: a log in no Project shows only its name; `openlogui` is nowhere in the title bar
- [x] Headless: a rename of the Log Space shows at once
- [x] A name of 200 characters is cut with "…" at 720 pt and pushes nothing off
- [x] The doc comment of `APP_NAME` (`lib.rs`) no longer says it is the title bar's first crumb

## Comments

2026-12-25. In main (cbb13d3a). Tests: `views/title_bar.rs`. In a File View the title is `project / space / file`. The tooltip always gives the name and the path.
