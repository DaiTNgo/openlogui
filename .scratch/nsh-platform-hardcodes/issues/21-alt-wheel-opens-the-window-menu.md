# 21: Alt + wheel leaves the window in menu mode on Windows

Status: needs-triage
Priority: medium

**Problem:** Two gestures hold Alt and turn the wheel: a list scrolls five times as far (`view/grid/fast_wheel.rs`) and the Ruler Lens zooms (`view/ruler_lens.rs`, `Lens::attach`). On Windows, letting Alt go with no other key pressed makes `DefWindowProc` enter menu mode (the window menu, `SC_KEYMENU`). The window has `WS_SYSMENU`, so the next key goes to the menu and not to the app.

nsh 0.11.0 prevents this only after Alt + a key: `input.rs` `key` sets `alt_combo` for a handled key and swallows Alt's release. `window.rs` `WM_MOUSEWHEEL` never sets it, so nothing stops the menu after a wheel. macOS has no such mode.

**What to build:** After Alt + wheel, Alt's release does nothing. The right place is nsh (`alt_combo` set by a wheel with Alt); report it there. Find out first whether the app can do it alone. Alt pressed and let go with nothing else keeps the Windows behavior.

- [ ] On Windows: Alt + wheel over the log, let Alt go, press a Shortcut (`Ctrl+F`): it works the first time
- [ ] The same after zooming the Ruler Lens
- [ ] Alt+Space still opens the window menu, Alt+F4 still closes

Found by reading the source on 2026-12-26. That menu mode follows is Windows' documented default, not seen in the app.
