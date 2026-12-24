# 01: Each log of a batched OTLP line shows its own body

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

One OTLP line may hold many `logRecords` (the Collector batches them). `LogRef` keeps only the line (`Src`), and `Model::full_log`
(`crates/log_nsh/src/otel/model.rs:260`) returns the first Log Record of that line. So every log of the line shows the first one's body, in the span
details (`traces/detail.rs:94`) and on the waterfall's log marks (`traces/waterfall.rs:144`). The fixtures have one log per line, so no test sees it.

- [ ] Failing test first: one `resourceLogs` line with two logs of different bodies on one span; both bodies show in the details.
- [ ] A log's reference says which record of its line it is, and reading it whole returns that record.
- [ ] Two logs with the same time and span id are still told apart.
- [ ] Holds for Reader Plugins too: `ReadOut::check` drops logs with no time, so a position counted after it would not match the reread.
- [ ] Memory per log does not grow by more than a few bytes (see the memory note in `assemble.rs`).

Tests: `log_nsh` `mcp_otel` (`otel_model.rs`, `otel_tab.rs`), `log_core` `telemetry_assemble`.
