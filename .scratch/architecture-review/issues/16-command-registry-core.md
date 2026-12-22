# 16: Command registry lives in `palette_ui`; some shortcuts bypass the Keymap

**Type:** task

**Status:** needs-triage

**Blocked by:** `.scratch/maintainability/issues/04` (feature folders) if it lands first, to avoid a double move.

## Problem

- `Command`, `Run`, `Scope` are defined in `log_nsh/src/palette_ui.rs:41-98`, a 1,262-line UI file. 40 files import `palette_ui`, among them `mcp/cmds` and every `*_cmds.rs`. Cycle: `palette_ui` imports `mcp::Level` and `mcp` imports `palette_ui`.
- Shortcuts bound with raw `on_key` outside the Keymap: `devices/tab.rs:74-76` (`mod+alt+1/2/b`), `marks.rs:1312-1313` (`mod+z`, `mod+c`), `view_share.rs:479`. Context-menu items in `actions.rs` call functions directly instead of Commands. Users cannot rebind these, collisions are not detected, agents cannot reach them.

## What to build

- A small `commands` module (no UI imports) with `Command`, `Ctx`, the registry and `Level`. Palette, Keymap and MCP become three consumers.
- Register the raw shortcuts and context-menu actions as Commands (`Scope::Window` or a view scope where needed).

- [ ] No module outside the palette imports `palette_ui`
- [ ] Every shortcut is a Command in the Keymap
