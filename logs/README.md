# Sample logs

Log files for opening in the app by hand and for probes; no test reads this folder (tests write their own files).

- Tracked: `otel-demo.jsonl` and `otel-big-trace.jsonl` (OpenTelemetry JSON lines), `tslog.log` (a short text log). Also used by the measurements of `openspec/changes/archive/2026-12-20-line-patterns/`.
- Git-ignored: `big-*`, the large files a probe keeps with `LOG_PROBE_KEEP=logs/big-5m.log` (see `crates/log_nsh/src/filter_hl.rs`). Diagnostics saved from the app can be dropped here too; do not commit them.
