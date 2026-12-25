# Moving through a log with the keyboard, and a fast wheel

2026-12-25. Asked: would hot keys that speed up scrolling help, and what of VS Code carries over?

**Found (read in the code, not tried in the running app):** the Main View and the Focus Tabs have no key that scrolls or moves the current line: no ↑↓, PageUp/PageDown or Home/End. The ways to go far are the wheel, the scroll bar, the jumps (E, W, R, V) and Go to Time (⌃G). The Devices and Files lists do have these keys (`devices/list.rs`, `devices/files/panel.rs`). nsh-core 0.11's `virtual_list` handles no keys and has no wheel multiplier.

## What VS Code has

| VS Code | Here |
|---|---|
| Alt + wheel scrolls 5× (`editor.fastScrollSensitivity`, default 5) | 03 |
| PageUp/PageDown, Home/End, ↑↓ | 01, 02 |
| ⌘↑ / ⌘↓ (Ctrl+Home / Ctrl+End): top and bottom | 01, 02 |
| Scroll without moving the cursor (`scrollLineUp`, `scrollPageUp`) | 04 |

Sources: https://code.visualstudio.com/docs/reference/default-keybindings, `src/vs/editor/common/config/editorOptions.ts`.

Not carried over: the minimap (the ruler at the right does this job), smooth scrolling (NSH already glides a wheel notch), sticky scroll (needs nested structure), middle-click scroll (off by default in VS Code too).

## Order

01, then 02 and 03 (independent of each other). 04 waits for the maintainer.
