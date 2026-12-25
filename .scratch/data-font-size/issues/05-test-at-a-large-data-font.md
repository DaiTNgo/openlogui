# 05: No test looks at the screens with a large Data Font Size

Status: resolved
Blocked by: 01, 02, 03, 04

`tests/views/text_fits.rs` runs only at the default size, so none of 01-04 fail it. No test under `tests/` sets `dataFontSize`.

Add a pass at 24 pt over the same screens, plus the Columns panel, Bookmarks, Patterns and a command's output. It must also catch text taller than its box, which `faults()` checks only sideways today.

## Answer

`text_fits` also runs at 24 pt and checks heights. A command's output is not walked by it.
