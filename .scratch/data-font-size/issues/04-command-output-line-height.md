# 04: Command and console output overlaps its lines at a large size

Status: resolved

`live/console/panel.rs:415` and `commands/tab.rs:52` fix a line at `size::LINE_MONO` (18 pt), while the text (`mono()` and `terminal/ansi.rs`) takes the log size. The Terminal (`live/terminal_panel.rs:464`) is fixed at 12 pt.

To decide: output stays 12 pt like the Terminal (recommended: the setting names log lines only), or follows Data Font Size with a line height that grows.

## Answer

Decided by the user: output stays 12 pt like the Terminal (follows from 01).
