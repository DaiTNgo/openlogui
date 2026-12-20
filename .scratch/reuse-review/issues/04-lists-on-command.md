# 04: Palette, Theme and Data Font lists on `Command`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** 01 (the card).

`font_ui.rs:171-230` and `theme_ui.rs:333-380` have the same hand-made shape (open/q/sel signals, Up/Down with clamp, live preview, Esc puts back `before`, grouped rows); `history.rs:316-345` repeats the keys. `palette_ui.rs` (1262 lines) hand-writes the Command Palette. The "every typed word is in the text" filter exists 4 times (font_ui:98, theme_ui:267, device/mod.rs:636, palette_ui `words_of`/`hits` 576/590).

`nsh_base::Command` (command.rs:65 item, :422 props, :440 `filterable`, :504-510 header/footer/empty, :519 `render_item`, :536 `HighlightChange` for the live preview).

- [ ] Theme and Data Font lists on `Command`; preview on `HighlightChange`; Esc restores
- [ ] Palette on `Command` with `filterable(false)` (the app ranks); sections = groups, On/Off = checked, shortcut field
- [ ] Check first: the keyboard button inside a palette row (`cmd_row`) needs a press target in a row; Esc clears the query before closing (keep or accept the change, say which)
- [ ] One word-filter helper for what stays (device/mod.rs, history)
- Not here: Open picker, live/picker, compare/picker (multi-select, path nav; compare is a form → 01).
