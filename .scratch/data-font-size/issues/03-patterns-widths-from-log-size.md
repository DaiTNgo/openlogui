# 03: Patterns widths are worked out from the log size, its text is 12 pt

Status: resolved

The Patterns texts are `mono(..).text_xs()`, but widths use `data_font::char_w()` (the log size):

- `focus/patterns/list.rs:21,27`: Pattern and place column widths
- `focus/patterns/list.rs:212`, `details.rs:323`: the space between words (about 19 pt at size 32)
- `focus/patterns/head.rs:208`: width of the Find field

Fix: use `font::MONO_CHAR_W * data_font::scale()`.

## Answer

Widths use `data_font::ui_char_w()`.
