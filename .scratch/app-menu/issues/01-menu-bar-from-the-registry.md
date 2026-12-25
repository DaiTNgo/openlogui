# 01: The menu bar holds the app's commands

Status: ready-for-agent
Type: task
Blocked by: None

**Problem:** on macOS people look in the menu bar for what an app can do and for its shortcuts. Ours has none of the app's commands: `set_application_menu` is never called.

**What to build:** a menu bar made from the registry, macOS only. Read it from `Palette`'s commands, not from `shell/registry.rs`: `focus/tabs.rs` and `live/cmds.rs` add theirs when the window starts. A menu lists ids; the action, the shortcut and whether it can run come from the `Command`, so nothing is written twice.

| Menu | Items (registry ids), `-` a separator |
|---|---|
| log_nsh | About (role) - Settings… `workspace.open_settings`, Keymap `workspace.open_keymap` - Hide, Hide Others, Show All (roles) - Quit (role) |
| File | `workspace.open`, `workspace.quick_connect`, `devices.follow_logcat`, `workspace.follow_browser` - `log_space.rename`, `log_space.add_files`, `log_space.reload` - `workspace.close_tab`, `workspace.close_other_tabs`, `workspace.close_all_tabs` |
| Edit | the standard roles, then Find: `search.find`, `focus_pane.find`, `search.next_match`, `search.prev_match`, `search.regex` |
| View | `command_palette.toggle` - `sidebar.toggle_left`, `sidebar.toggle_right`, `focus_pane.toggle`, `terminal.toggle`, `inspector.toggle` - Appearance (submenu): `appearance.system`, `appearance.light`, `appearance.dark`, `theme.select` - `view.zoom_in`, `view.zoom_out`, `view.zoom_reset` - Enter Full Screen (role) |
| Go | `navigate.go_to_time` - next and previous Error, Warning, Bookmark, Marker, Break - `workspace.next_tab`, `workspace.prev_tab` |
| Log | `panel.scope`, `panel.filter`, `panel.columns`, `panel.highlights` - `bookmark.add_lines`, `marker.add`, `highlight.color` - `filter.pause`, `filter.clear_all` - `live.follow`, `live.pause`, `live.clear` |
| Window | the standard roles |
| Help | `diagnostics.save` |

Every Command with a Keymap Shortcut is in a menu or in the test's short list of exceptions, each with its reason.

- **Labels** are the menu's own where the palette's title leans on its group ("Dock: Left Sidebar" is "Left Sidebar" here, "Inspector: Show / Hide" is "Inspector"). The rest use `Command::title`. A command that opens a dialog ends in `…`.
- **On/off commands** show a check from `Command::on`; the Appearance in use is checked.
- **What cannot run now is dimmed, not hidden**: `palette::available` on the View shown. A Command that `refuses` stays enabled and does what its Shortcut does now.
- **Shortcuts** are the first of `Palette::strokes`, so a change on the Keymap page changes the menu.
- **Where:** a new `shell/app_menu.rs`, added to the list at the top of `shell/mod.rs`. Both the menu and the Shortcut run `Command::call(&Ctx::shown(w))` through one function (today it is inside `palette_keys`).

**Watch out:**
- **Single letters (E, W, R, V, Q, B, M, H, U) must not become menu shortcuts.** AppKit may take a menu's key before a text field does, and `MenuItem::shortcut_when` works only on NSH's GPUI backend. Only strokes with ⌘ or ⌃ and function keys go to `MenuItem::shortcut`; the others are left out of the item.
- **One press, one run.** The same stroke is bound by `palette_keys` and by the menu. Find out in the app which one hears it; `sidebar.toggle_left` run twice looks like nothing happened.
- **While the Keymap page records a Shortcut** (`Palette::hold_keys`), the menu has no shortcuts, or the key runs its command instead of being recorded.
- `MenuItem::shortcut` panics on a stroke it cannot read, and the system keeps some: skip them as `palette_keys` does (`Keystroke::parse_with`, `reserved`).
- `palette::here` reads signals that change while a log is live. Set the menu from a memo of what it shows (label, stroke, enabled, checked), so new lines do not make it again.
- `edit.undo` is the app's own Undo, not the text field's. Leave it out, so ⌘Z in a field stays the role's.
- `MenuItem::role(Close)` and Close Tab both want ⌘W: ⌘W stays Close Tab (ADR-0053), the window's Close has none or ⇧⌘W.

- [ ] Headless: every id in the menu is among the palette's commands once the window has started
- [ ] Headless: every Command with a Keymap Shortcut is in a menu or in the exceptions
- [ ] Headless: no item has a shortcut without ⌘ or ⌃, function keys aside
- [ ] Headless: a Shortcut changed on the Keymap page changes the item; while one is recorded no item has any
- [ ] Headless: on Settings the log commands are dimmed; back on a log tab they are not
- [ ] Headless: lines arriving in a Live Log Space do not make the menu again
- [ ] In the app: ⌘B from the keyboard toggles once; typing "e", "b", "q" in Search types them; Help's search finds "Next Error"
- [ ] ADR-0053 says the menu bar reads the Keymap too
