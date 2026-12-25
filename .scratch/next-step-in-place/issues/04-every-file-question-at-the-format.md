# 04: "Use ‹format› for every file?" opens far from the format menu

**What to build:** the question opens at the place the format was chosen from.

**Severity:** high: from the status bar's Log Format button at the bottom of the window, the question opens at its top. **Blocked by:** none.

**Status:** done, on branch `claude/next-step-in-place`

`live/format_apply.rs` `set_space_format` applies the format, then `spaces/ask.rs` `every_file` opens a centered modal. The same choice is also in the Log Space's menu in the left dock.

The format is already applied, so this is an offer, not a gate: it need not be modal.

- [x] A popover at the Log Format button, or at the Log Space's row when chosen from its menu; a centered dialog only when there is no such place
- [x] Same words, the same list of files, "Keep their formats" stays the default
- [x] Esc and a press outside keep the files' formats
- [x] One ⌘Z still takes back both
- [x] The status bar does not say the first change while the question is open
- [x] Tests: `devices_files/source_file_set_format`, `mcp_otel/mcp_set_format_every`

## Comments

2026-12-25. The owner approved the mockup of 03, 04, 05 and 06. Order: 04, 05, 06, then 01 and 03.

2026-12-25. Done. From Patterns' "Choose log format…" the question is still a dialog: that button goes away once a format is set. Checked by the tests; not looked at in the running app.
