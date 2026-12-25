# 02: A Bookmark's lines overlap "More above / More below" at a large size

Status: resolved

`marks/bookmarks.rs:188-199`: the line is drawn at `data_font::size()` inside a row of fixed `h(size::BTN_XS)` (20 pt). Above about 14 pt the text runs out of the row. `gone_line` below it has the same fixed height.

Fix: the height is `BTN_XS * data_font::row_scale(data_font::drawn_size())`, as `view::grid::row_h` does.

## Answer

A card's line grows with the log text (`line_h`).
