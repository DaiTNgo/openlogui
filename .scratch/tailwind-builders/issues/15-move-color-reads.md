# 15: Move the `pal::X.get()` reads to the tokens, file by file

**What to build:** Replace the ~1,900 `pal::X.get()` reads (69 files; 1,134 are plain build-time reads, ~105 per-property closures, ~12 in `.hover(|s| ..)`) by the token read of ticket 14, one pattern per kind, one file group per commit, each leaving the app working (both stores are set until ticket 18). Build-time reads stay build-time reads: the root rebuild repaints them. Do NOT turn them into per-element reactive closures (ticket 03: ~1.3 KB and one effect each; a full recolor of 70,000 bindings is 48–100 ms).

**Blocked by:** 14

**Status:** ready-for-agent

Rule (owner, 2026-12-20): nsh-core's own `Tokens` + `set_tokens` are the one color store. Evidence: ticket 03 `## Prototype result` and `## Isolation result` (branch `claude/tokens-prototype-a6a4bc`, throwaway code in `crates/log_nsh/src/proto.rs`, do not merge it as is). Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] Order: `tab_bar.rs`, `grid.rs`, `file.rs` (done in the prototype, redo cleanly), then shell and bars, then pages and dialogs, then the rest
- [ ] `pal::ANSI[..]`, `FIELD_BG/FG[..]` (18 uses) become the indexed names
- [ ] Reads inside `.hover(|s| ..)` and closures follow the theme through the rebuild; check none is kept in a cache across a switch
- [ ] Reads off the UI thread (`file::level_color` from `mcp/rows.rs` 164/197/234 in `spawn_blocking`, `term_shell.rs` 531, `ansi::strip` 383 used by `mcp/term.rs` 332) take the snapshot or get the colors passed in; none calls `tokens()`
- [ ] `grid.rs` row `Cache` (`ParsedRow.level_color: u32`) is dropped on a switch (it is created in `row_list`, which the root rebuild rebuilds; add a test that a Level cell follows a switch)
- [ ] Add the guard test: no `pal::` outside `kit.rs` once a file group is moved (counts per file, ceilings only go down, as `no_literals`)
