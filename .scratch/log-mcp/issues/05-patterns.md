# 05: patterns

**Type:** AFK. **Status:** done (2026-12-23). **Blocked by:** 04 (must pass).

An overview of a large log without reading its lines. Mining is in `log_core::pattern` (`PatternScan`, `PatternTable`); arranging the list and Values are in `crates/log_nsh/src/focus/patterns*` beside the UI.

- [x] Tool `patterns`: `log`, `where`, `time_from`, `time_to`, `sort` (count, level, first, last), `find`, `since`, `limit` (default 20).
- [x] Text table: id, count, level, first time, last time, pattern. No share, rhythm or flags as `patterns.list` gives.
- [x] `read` and `search` take `pattern` (an id) to give the lines of one.
- [x] The call waits for the scan. If the time limit comes first, the answer says what part was read and is not given as complete.
- [x] When the table is full (`capped`), the answer says so.
- [x] Pure logic both servers need moves to `log_core`; the tab's own state stays.
- [x] Descriptions stay in the 6,000 character limit of 03, or the limit is raised on purpose in ADR-0051.

**Done when:** tests cover counts, `since`, `where`, a pattern's lines and a scan cut by time, and `patterns.list` in the app gives what it gave before.
