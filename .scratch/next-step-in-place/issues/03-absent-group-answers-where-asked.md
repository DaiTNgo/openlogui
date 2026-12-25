# 03: "Show Traces" and ⌃` answer in the status bar when there is nothing to show

**What to build:** the reason, and its button, show where the user asked.

**Severity:** medium: the command seems to do nothing, and for Traces the next step is a button that goes after 6 s. **Blocked by:** 01.

**Status:** done, on branch `claude/next-step-in-place`

The OpenTelemetry and Terminal tabs are not drawn while their group is absent (`bottom/actions.rs` `cols`), so nobody presses them. `open_on` is reached with an absent group from:

- "OpenTelemetry: Show Traces" in the palette (it has no key) → `otel/traces/detail.rs` `say_no_telemetry`: the reason with "Choose a Reader Plugin…", in the status bar. The user was looking at the palette, at the top of the window.
- ⌃` or "Terminal: Show / Hide" → `absent_text`, in the status bar.
- "Move Terminal to…" in the palette (`bottom/cmds.rs` `move_command`) → the same text.
- With no Log Format, the note says "it reads with no Log Format …" and has no button.

- [x] From the palette: it stays open and shows the reason in its card, with the button; Esc closes it
- [x] The button is "Choose a Reader Plugin…"; with no Log Format, "Choose log format…" (`choose_shown_format`, as Patterns has)
- [x] From ⌃`: the note of 01 at the Bottom View's edge, where the Terminal would open
- [x] An agent's call: as today
- [x] Tests: `mcp_otel` or `views`

## Comments

2026-12-25. First written as "a press on a dimmed tab". That was wrong: there is no such tab. Severity lowered from high to medium.

2026-12-25. The owner approved the mockup of 03, 04, 05 and 06. Order: 04, 05, 06, then 01 and 03.

2026-12-25. Done. A Command says why it has nothing to do through `Command::refuses`; the palette shows it under the row. "Move Terminal to…" is not listed in the palette when there is no Device, so only its Shortcut can reach the note. While a page (Settings, a Device) covers the log, ⌃` still answers in the status bar: the edge is not in sight. Checked by the tests; not looked at in the running app.
