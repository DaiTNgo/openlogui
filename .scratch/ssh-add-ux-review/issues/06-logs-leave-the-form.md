# 06: Default Logs and Variables leave Device (Add dialog and Settings)

**Status:** needs-triage — removal done (4efa7f7f), data and readers kept; a new home for Default Logs, Variables and ADB `package` is not decided (the adb error text still says "set the Variable adb") [code read 2026-12-23, not built or tested]

## Decision (2026-12-21)

A Device is only where the connection to a device is set up. Default Logs (default log paths/commands) and Variables (the Device Variables a Terminal Command fills `{name}` from; an ADB Device's `package` is one of them) are not connection settings, so they leave the Device form everywhere: the Add dialog and Device Settings.

## What to build

- Remove `default_logs` and `variables` from `body` in `settings/mod.rs`, their index entries and their tests.
- Saved Devices keep their values on disk until the new home exists; nothing is deleted.

## Needs a home before the values become unreachable

Each thing that reads them needs a place that is not the Device form (not decided, one ticket each when decided):

- Default Logs: where a log is opened (the Open picker / Files), per Device there as "recent" or "pinned", or per Log Space.
- Variables read by Terminal Commands: the Terminal Command's own variables (a Command already has arguments), or Project-level variables.
- ADB `package` (default app of a Logcat): the Logcat's own chooser already picks the app (the Device's `package` is only the default); drop the default or keep it on the Logcat.
- Agents over MCP that read or set variables (check `mcp/`) must keep working.

Until then: remove from the form, keep the data and the readers.

## Kept (decided 2026-12-21)

Tags (a dock filter) and Agents (may an agent use this Device) stay on the Device form, in the Device group, even though they are not connection settings.
