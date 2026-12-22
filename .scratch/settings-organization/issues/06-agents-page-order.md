# 06: Agents page: Port beside the switch, the address under it, permissions as a chain

**What to build:** The Agents page reads top to bottom as the steps of setting it up: switch the server on, see where it listens, then decide what the agent may do.

**Blocked by:** None

**Status:** ready-for-human

Found by reading `prefs.rs` `DEFS` (order MCP Server, Allow control, Allow devices, Port), `settings/row.rs:313` `mcp_server`, `settings/page.rs` (the Agents body: rows, then `mcp_server` block).

- **Port** is the last row, after the permissions, but it belongs to the server (the line right under MCP Server's switch). Changing it is rare; seeing the address is common.
- The server's address, "Copy connection config" and the failure text are in a block **under all four rows**. The user who turns the switch on looks at the switch and sees nothing happen; the address appears a screen below.
- **Dependencies are shown only for one pair.** Allow devices is dimmed while Allow control is off (`row.rs` `blocked`). Allow control is **not** dimmed while MCP Server is off, so it can be on with nothing listening. Same rule for both, as `mcp/gate.rs` already treats them.
- `place` carries the parent ("MCP Server") for Allow control, Allow devices and Port: a parent, not a place (see 05). A chain is shown by indent and dimming (macOS System Settings does it for dependent switches), and the place goes back to scope.
- Settings › Agents is also where Device Settings links to (`devices/settings/meta.rs:132`) and where `mcp/gate.rs:120` takes the keys agents can never change: keys do not change here.

- [ ] Order: MCP Server → (address, Copy connection config, failure text, Port) → Allow control → Allow devices (+ its "N Devices marked for agents")
- [ ] Allow control and Allow devices are indented one step; dimmed and not pressable while their parent is off (Allow control: MCP Server; Allow devices: Allow control, as now)
- [ ] Turning a parent off turns the children off (already true for Devices: "turns off with it"); the help says it once
- [ ] `place` of the three rows is empty or "this computer only"; no parent names
- [ ] Tests: switching MCP Server on shows the address in the same section; Allow control is blocked while the server is off

## Comments

2026-12-22: implemented on branch `claude/settings-organization`; not compiled, not tested, not merged into main.
