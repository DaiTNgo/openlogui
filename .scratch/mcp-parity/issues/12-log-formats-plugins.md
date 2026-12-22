# 12: Log Formats and Plugins

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Only `log_format.edit_this` (opens the page) and `log_space.set_format` exist.

Decided 2026-12-21 (user): agents read the plugin list and choose an installed reader; Install, Attach, Reload and Remove of a plugin are user-only (gate.rs, USER_ONLY), like Path/Command prefs.


- [ ] `log_format.new {name, globs, template}`, `log_format.edit {id, name?, globs?, template?}`, `log_format.delete {id}` (settings.rs:993, log_format_ui.rs:1218/:1222/:1251), with the editor's checks; Save/Revert happen in the call (no half-edited state for agents).
- [ ] `log_format.preview {id, file}`: parsed fields of the first lines (log_format_ui.rs:1476).
- [ ] `log_format.set_reader {id, reader: none|otlp|plugin, settings?}` (:2137/:2174/:2211/:2238).
- [ ] Read: which format each file uses, which spaces use a format, auto-detect result, compiled fields (log_core log_format.rs:138).
- [ ] Read: plugins list (name, version, kind, formats using it, last read, why unusable; plugins_ui.rs:58/:118/:128).
- [ ] Plugin Install/Attach/Reload/Remove refused over MCP with USER_ONLY; a test sees to it (plugins_ui.rs:212–:350).
