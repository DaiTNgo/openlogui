# The Gutter takes only the room it needs (2026-12-24)

The Gutter is 80 pt wide in every Log Space (`COL_GUTTER`, `view/grid/widths.rs`), whatever its line numbers are. Line numbers matter when a line is named to someone, compared with `grep -n` or an editor, or when the Scope dropped lines; they matter little on a one-way stream such as logcat, where they only count the lines kept.

The user asked for both tickets on 2026-12-24.

| Ticket | What | Blocked by |
|---|---|---|
| 01 | The Gutter is as wide as its line numbers need | none |
| 02 | "Line numbers" switch, on by default | 01 |

01 goes first: it turns the constant width into a value both views read, which 02 then sets without numbers.

Not in these tickets: hiding the whole Gutter (it holds line selection, Bookmarks, the Error / Warn triangle and the Scope's notch), and hiding numbers by kind of log (tabs would differ with no visible reason).
