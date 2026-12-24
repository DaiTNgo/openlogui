# 08: No empty columns

**What to build:** a log whose lines have no level or no time gives the room of those columns to the pattern, and one line says why they are missing.

**Blocked by:** 07.

**Status:** ready-for-agent

- [ ] Check first, and write it here: why the user's OTLP JSON Lines file has neither. Does the record lack `timeUnixNano` and `severityText`, or are they there and not read? If they are not read, that is a bug of its own: open a ticket, do not cover it with the hint
- [ ] Level is not drawn when no pattern has a level, First and Last when none has a time. The sorts and the level control that need them go too
- [ ] The columns do not flicker: during the Scan a column that has appeared stays; whether one is missing is decided when the Scan is done
- [ ] The line reads "These lines have no time or level of their own." It names only what is missing
- [ ] "Choose log format…" is beside it only when another Log Format of the app would read them from this file; otherwise only the sentence
- [ ] The line can be closed, for this Log Space until the app restarts
- [ ] New since is not offered when no pattern has a time
- [ ] When, and the chart in the details, go by line number then, and say so
- [ ] First and Last leave the list while the details are beside it and below 660 pt
- [ ] Headless tests: a log with both, with neither, and with a level only

## Comments

2026-12-24. The mockup shows the button always. For an OTLP file another Log Format may lose the OpenTelemetry tab, so it must not be offered blindly.

2026-12-25. The box "First and Last leave the list while the details are beside it and below 660 pt" moved here from ticket 07.
