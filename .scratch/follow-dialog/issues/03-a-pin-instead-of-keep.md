# 03: A pin instead of Keep

Status: done
Type: task
Blocked by: none (not at the same time as 06: both edit `live/kept.rs`)

**What to build:** the "Keep" / "Default" button at the end of a file row becomes an icon button, `Lucide::Pin`. What it stores does not change (`default_logs`).

| State | Look | Tooltip |
|---|---|---|
| Not pinned | the icon, quiet | Tick syslog every time |
| Pinned | the icon on, `primary` | Stop ticking syslog every time |
| Pinned through its folder | on, off to press | Ticked with its folder /var/log/ |
| Cannot be pinned (a space or comma in the path) | dimmed | the reason, as now |

- The group "Default logs of <device>" becomes "Pinned on <device>". With none, the group is not there: the pin's tooltip says what it does.
- An entry unpinned stays in the group until the dialog is opened again, as now: no row moves under a press.

- [ ] The four states, each with an accessible name that says the file and the state
- [ ] The pin is always drawn, not only under the pointer; it is reached with Tab
- [ ] No row moves when a pin is pressed; sizes stay in one column for rows with and without a pin
- [ ] `CONTEXT.md` says that a Default Log is shown as "pinned"; MCP words stay
- [ ] `tests/devices_files/open_picker_kept.rs` follows

**Watch out:** an ADB Device shows the group only to take entries out (`group(.., false)`). `PIN_W` was made as wide as the word.

## Comments

2026-12-26: Tab order is the kit button's; not tried by hand.
