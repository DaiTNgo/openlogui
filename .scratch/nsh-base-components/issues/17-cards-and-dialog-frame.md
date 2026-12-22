# 17: Cards, popover surfaces and one dialog frame

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/kit-components`). **Blocked by:** 10, 16. From the review of 2026-12-22 (source read, not run).

`dialog_surface(width)` gives the ground only, so each dialog brings its own padding, place, title and foot.

- `CARD_PAD = 18` is written in 6 files (`spaces/ask.rs`, `live/{edit,ui,logcat_edit,follow_browser}.rs`, `devices/tab.rs`), and as `SHEET_PAD` in `view/share.rs`. Top 120 is in 5 of them. Every one has "token-ok: the card's own", though they are all the same number.
- Widths: 300, 380, 400, 420 (3 times), 520 (3 times), 560, 680.
- Surfaces drawn by hand: `devices/tab.rs` `card`, `formats/plugins_page.rs` `card`, `live/picker.rs` (`pk-connecting`), `commands/tab.rs`; popover cards in `search/history.rs`, `devices/ssh_fill.rs`, `devices/settings/test_foot.rs`, `live/sources.rs`; `devices/files/dialogs.rs` `ask_box`, `float`. The border is `border` in some and `sep()` in `dialog_surface`.

- [x] `kit`: size tokens for dialogs (small, medium, large; padding; top) in `sizes.rs`; `card()`; `popover_card(width)`; `dialog_frame(title, body, foot)` with the buttons at the end in one order
- [x] The dialogs above use them; their constants and `token-ok` marks are gone
- [x] A width that is not one of the sizes says why (the picker, Add Device)
- [x] Confirm questions are left to `reuse-review/03` (`AlertDialog`), which uses this frame
- [x] Test ids unchanged; the related tests pass. The look stays, except where a box above picks one of several

## Result, 2026-12-22

The frame is `dialog_card` + `dialog_foot`, not one `dialog_frame`.
