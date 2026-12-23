# 06: Live: move live/held, add wait

**Type:** AFK. **Status:** done (2026-12-23). **Blocked by:** 04 (must pass).

An agent waits for a line to appear without asking again and again.

## Move

- [ ] `crates/log_nsh/src/live/held/` to `log_core`. Ties to cut: `kit::os_words` (`file.rs:411`, `433`, `555`, `973`: labels, and `LOCAL_DEVICE`) and `kit::grouped` (`limits.rs:18`). The words the app shows stay in `log_nsh`.
- [ ] `live/pump.rs` stays: it is the window's tick. `log_mcp` gets a small loop of its own that pumps a `LiveSpace` off the async threads and wakes the waiting calls. Local files only; Devices are 08.

## Tool

- [x] `open` takes `follow: true`: starts at the end of the files and gives a `cursor`.
- [x] `wait`: `log`, `cursor`, `query`/`regex`, `where`, `columns`, `limit`, `fold`, `timeout_s`. Returns as soon as a matching line is there, with a short pause to gather lines that come together, or when the time is up with no rows (not an error). Always gives the next `cursor`.
- [x] `timeout_s` defaults to 30. Set the maximum below the request timeout of the MCP clients used, and write down how that was checked.

  Maximum 50 s (a larger value is taken as 50): common MCP clients give up on a request after 60 s by default (the TypeScript SDK's `DEFAULT_REQUEST_TIMEOUT_MSEC`, 60000). Taken from that SDK default, not measured against each client. The 30 s limit of `read`, `search` and `count` does not apply to `wait`.

## Cursor

- [x] Opaque text, holding for each file its id and the place of the next line, from `Space::row_key`. Not a row number.
- [x] It moves past lines that were looked at and did not match, so they are not looked at again; with `limit` reached, it stops right after the last line given.
- [x] Lines that left the Live Window unread: the answer gives `missed`, how many.
- [x] A cursor of another log or an earlier run of the server is refused with a clear error.
- [x] Rotation, truncation and a deleted file made again: no line given twice, and the break is said.
- [x] A last line without its line break is given once, when it is whole.

## Done when

- [x] Tests: a line that comes during the wait, one written between two calls, no match until the time is up, a burst over `limit`, a window that slid, rotation, two files, a cancelled call that leaves nothing running.
- [x] Following stops when the log is closed or the client goes.
- [ ] The app's Live tests pass unchanged.
