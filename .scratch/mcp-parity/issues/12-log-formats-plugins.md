# 12: Log Formats and Plugins

**Type:** AFK. **Status:** done but for the box left open, in local main (2026-12-25). **Blocked by:** None.

Only `log_format.edit_this` (opens the page) and `log_space.set_format` exist.

Decided 2026-12-21 (user): agents read the plugin list and choose an installed reader; Install, Attach, Reload and Remove of a plugin are user-only (gate.rs, USER_ONLY), like Path/Command prefs.


- [x] `log_format.new {name, globs, template}`, `log_format.edit {id, name?, globs?, template?}` (settings.rs:993, log_format_ui.rs:1218/:1222/:1251), with the editor's checks; Save/Revert happen in the call (no half-edited state for agents).
- [ ] `log_format.delete {id}`: the app has no Delete for a Log Format, so an agent gets none.
- [x] `log_format.preview {id, file}`: parsed fields of the first lines (log_format_ui.rs:1476).
- [x] `log_format.set_reader {id, reader: none|otlp|plugin, settings?}` (:2137/:2174/:2211/:2238).
- [x] Read: which format each file uses, which spaces use a format, auto-detect result, compiled fields (log_core log_format.rs:138).
- [x] Read: plugins list (name, version, kind, formats using it, last read, why unusable; plugins_ui.rs:58/:118/:128).
- [x] Plugin Install/Attach/Reload/Remove refused over MCP with USER_ONLY; a test sees to it (plugins_ui.rs:212–:350).

## Comments

2026-12-25: everything but Delete was already in the code (`formats/editor/agent.rs`, `state_lists::file_formats`, `agent_gate::USER_ONLY_COMMANDS`); `format` takes a name or an id. Added a test over HTTP: `mcp_agent_group::an_agent_edits_log_formats_and_reads_the_lists_it_picks_from`. Left: `log_format.delete`, its own box now: the user cannot delete a Log Format in the app either, so there is nothing to match.
