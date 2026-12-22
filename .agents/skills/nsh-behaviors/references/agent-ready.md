# Agent-ready widgets in nsh

ui-sdk makes a page agent-ready with a bridge in the browser: `snapshot()` lists components, `act(steps)` runs named actions, `query()` finds items. log_nsh does not run in a browser and already has its own bridge, the MCP Server inside the app (ADR-0023, ADR-0025, tickets `.scratch/mcp-parity/01–16`). So this page is a checklist of what ui-sdk requires that the MCP Server should also hold, not a plan to add a second bridge.

## Mapping

| ui-sdk | MCP Server in log_nsh |
|---|---|
| `snapshot()`: components with `ref`, `label`, `value`, `actions` | `get_state` (+ `include` parts): Log Spaces, tabs, View, Filter, Search, docks, Devices, settings. State is read by meaning (Filter values, Bookmarks), not by widget |
| `act({steps})`: named actions, run in order, a failed step stops and earlier ones stay | `run_command` by `id` with arguments; `list_commands` gives each Command's arguments |
| `query({text, within, kind})` | `list_commands`, `get_state` includes, `read_rows`, `search_hits` |
| Every control has a unique name | Every Keymap command has a Command an agent runs, or is listed with why not (ticket 16); a test fails for a Command that opens a dialog and declares no arguments (ADR-0025) |
| `data-agent-confirm`: needs a person | Three permission levels: MCP Server on, "Allow control", "Allow devices" (+ "Agents may use this Device"). User-only things: plugin install, Port Forwards, Terminal Command steps, Highlight Template rules (ADR-0025, memory MCP parity) |
| `data-agent-secret` / `data-agent-hidden` | No Sign-in Prompt answer, password, token, key file or Server id is ever in `get_state`; Variable names only, never values |
| `details.source === "agent"`, `details.cancel()` | Status bar names the agent and what it did, with Undo; Bookmarks and Markers say which agent made them |
| Agent can only act through the component's API, not key or pointer handlers | An agent changes state through Commands, never by simulating keys; any check that matters must live in the Command or the state change, not in a key handler |

## Checklist for a new or changed widget

1. **It has a Command.** Anything the user can do with it, an agent can do through a Command (with arguments if it asks something). If it is user-only on purpose, list it with the reason (the list test in ticket 16).
2. **Its state is in `get_state`.** Name the `include` part or the existing field. Same words as `CONTEXT.md` terms.
3. **Validation lives in the state change.** A limit checked only in a key handler (a max length, "only digits") does not stop a Command. Put it where both paths pass.
4. **Mark what needs the user.** Delete without Undo, anything that runs on a Device, anything that installs: gate by a permission level or keep it user-only. Never rely on a confirm dialog the agent could press.
5. **Never expose secrets.** Passwords, tokens, key files, answers to prompts, Variable values.
6. **Name the source of a change.** A change from an agent carries its group and shows in the status bar; Undo exists where the change is reversible.
7. **Test.** The Command is in the golden Command order; a test reads the widget's state back through `get_state` after running the Command (run only the related test: `cargo test --test <name>`).

## Ideas from ui-sdk not in the MCP Server yet (candidates, not decisions)

- A **change stream** (ui-sdk `subscribe`/`observe`: every change with ref, previous value, reason, source). Today an agent polls `get_state`. Worth a ticket only if agents need to react to the user's changes.
- **Undo only the agent's changes** (`createHistory` with `undoSource`). Today ⌘Z undoes the last change whatever its source.
- **Stable refs per control** with unique labels. Not needed while agents work by Command and state; revisit if an agent must press an arbitrary widget.
- **Steps in one call** that stop on the first failure with earlier steps kept. `run_command` is one Command per call; a batch would cut round trips but needs a rule for partial failure.

Each belongs in `.scratch/` as a ticket if the user wants it; none is a change to make while building a widget.
