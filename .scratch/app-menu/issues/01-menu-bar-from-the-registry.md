# 01: The menu bar holds the app's commands

Status: ready-for-human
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

- [x] Headless: every id in the menu is among the palette's commands once the window has started
- [x] Headless: every Command with a Keymap Shortcut is in a menu or in the exceptions
- [x] Headless: no item has a shortcut without ⌘ or ⌃, function keys aside
- [x] Headless: a Shortcut changed on the Keymap page changes the item; while one is recorded no item has any
- [x] Headless: on Settings the log commands are dimmed; back on a log tab they are not
- [x] Headless: lines arriving in a Live Log Space do not make the menu again
- [ ] In the app: ⌘B from the keyboard toggles once; typing "e", "b", "q" in Search types them; Help's search finds "Next Error"
- [x] ADR-0053 says the menu bar reads the Keymap too

## Comments

**2026-12-25: code and headless tests written, nothing compiled or run.** Branch `claude/app-menu-c826ee`.

**Who hears a key first** (read in nsh-platform-macos 0.11.0, `src/keymap.rs` and `src/keyboard.rs`; not yet seen in the app). One key monitor gets every key before AppKit does:

1. The app's keymap (`on_key`, so `palette_keys`). A key it takes is consumed, the repeats of a held key too.
2. A view that captures keys: the recorder of the Keymap page.
3. Only then AppKit, which asks the menu's shortcuts.

So a bound key runs its Command once and never reaches the menu. The menu hears only what the keymap lets through: a key the focused text field uses itself (letters, arrows, ⌘A/C/V/X/Y/Z), a key pressed in a detached Bottom View window, and any key while no window is open. Hence `palette::menu_stroke` gives the menu no key that a text field uses.

**What was written**

- `src/shell/app_menu.rs`: the menus as a list of ids; the rest comes from `Palette`'s commands. A memo of what the bar shows sets it again only when that changes.
- `src/palette/keys.rs`: `run_on_shown`, the one function the Shortcut and the menu item both run, and `menu_stroke`. Both use the same check of what nsh can read and the system keeps.
- `tests/views/app_menu.rs`: one test or more for each headless box above.
- ADR-0053: the macOS menu bar reads the Keymap too.

**Where it differs from the table**

- Next and Previous Marker show no shortcut: theirs are ⌥⌘↓ and ⌥⌘↑, which a text field uses. The keys work as before.
- Find is a submenu of Edit.
- The window's Close is "Close Window", ⇧⌘W. Without a key of its own, nsh gives the role ⌘W.
- Command Palette… is always enabled: `available` refuses it, since the palette does not list itself.

**Still to run**

- `cargo nextest run --test views app_menu` and the tests of what was touched: `shortcuts`, `settings`, and the palette's own.
- In the app: the open box above; also that a Shortcut recorded on the Keymap page is recorded and does not run.

**Changed with ticket 02:** the menu knows where the window is, since it goes on hearing keys without it. While a Bottom View window of its own has the keyboard, no item has a shortcut and ⌘W is that window's Close, as before. While the main window is closed or minimized, only what opens something can run (Open Files…, Quick Connect…, Follow…, Settings…, Keymap), and it shows the window first.

**2026-12-25, after the merge of the four branches:** compiled, and the headless tests pass. Two were wrong, not the app: nsh's Close role has ⌘W by itself, and a followed file of this computer is saved as a `RemoteFile` of "This Mac". Left: the box in the app.
