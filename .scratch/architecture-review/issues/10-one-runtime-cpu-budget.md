# 10: One background runtime and one CPU budget

**Type:** research

**Status:** needs-triage

**Blocked by:** None. Feeds 11, 12, 15.

## Question

Runtimes and thread pools are built in many places, each with its own lifetime:
- tokio: remote hub, 2 workers (`log_core/src/remote/hub.rs:118`); ADB (`log_nsh/src/device/adb.rs:74`); browser, a static (`devices/browser.rs:60`); MCP (`mcp/mod.rs:58`); a current-thread runtime per Log Terminal actor and source (`log_core/src/terminal/session.rs:232`, `terminal/source.rs:94`); a fresh runtime per call in `found_line` (`device/adb.rs:909`).
- OS threads: one per local live file (`live/local.rs:34`); raw spawns with tokio mpsc (`term_shell.rs:394, 704`).
- CPU: rayon global pool of cores−1 (`par.rs:11-17`), and each Indexing call spawns its own cores−2 workers (`indexing.rs:507-512`), plus scan, pattern, plugin-epoch, otel and index-cache threads. Indexing + a search + a pattern scan together oversubscribe the cores; the UI janks on low-core Cloud PCs.
- Sync over async: the `Remote` trait is blocking (`device/remote.rs:105`) and its impls `block_on` a runtime (`device/ssh.rs:436-440`, `AdbRemote::rt_block`); callers spawn std threads to call it from async code (`term_shell.rs:418`, `device/ssh.rs:302`, `device/adb.rs:401`, `commands/engine.rs:514`). `Handle::block_on` panics if reached from inside a tokio context (e.g. the MCP runtime).
- Polling: `set_interval` + `try_recv` at 150 ms (`live/mod.rs:1124`, `devices/forwards.rs:174`, `devices/tab.rs:99`); `mcp/NOTES.md:75` measured ~140 ms of latency from it.
- `.lock().unwrap()` on std mutexes in Indexing (`indexing.rs:538, 573`): a panic in a parser worker poisons the lock and propagates.

## To find out

1. One engine runtime owned by the app and passed as a `Handle` (an `Engine` context) vs. today: what moves, what nsh's own executor and `blocking` pool already cover.
2. One CPU budget: Indexing on rayon or one dedicated pool sized once; priorities (visible rows > indexing > background scans).
3. Which `Remote` methods become async (see 15).
4. Replace interval polling with channel-await where the latency matters.
5. `catch_unwind` per block mapping to `Outcome::Failed`.

## Answer to give

Under `## Answer`: the target model (runtimes, pools, priorities), the order of moves, and follow-up tickets.
