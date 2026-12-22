# 14: MCP trust boundary

**Type:** task

**Status:** needs-triage

**Blocked by:** None. Related: `.scratch/agent-group-mcp/`.

## Problem

Log text is attacker-controlled; an agent that reads it can be prompt-injected. The levels should limit what such an agent can do.

- **Read level changes the view.** `apply_view_settings` "Needs no Allow control" (`log_nsh/src/mcp/view_settings.rs:28`) and calls no `gate` (`:113-116`). It can change the Scope (drops lines from the Main View), Filter, Time Range and Highlights. It is one Undo step with a note, which limits the harm, but a user who only allowed reading does not expect the view to change, and a Scope change can hide the line that matters.
- **Control reads any file.** `log_space.open_files` takes any absolute or `~/` path (`space_cmds.rs:24-25`) and `read_rows` then returns its content: `~/.ssh/id_*`, `.env`, browser profiles.
- **Token never rotates.** Created once and kept (`mcp/mod.rs:224-240`); no Reset anywhere.

## What to build

Following least privilege (OWASP LLM guidance on excessive agency):
- `apply_view_settings` requires `Level::Control`; at Read level `dry_run` stays allowed.
- `open_files` from an agent: only paths under folders the user opened in this session or listed in Settings › Agents, else refused with a message the agent can relay. Files under `~/.ssh`, keychains and the app's own config dir are always refused.
- Settings › Agents gets "Reset token".

- [ ] Read level changes nothing the user sees
- [ ] An agent cannot open a file outside allowed folders
- [ ] Token can be reset
