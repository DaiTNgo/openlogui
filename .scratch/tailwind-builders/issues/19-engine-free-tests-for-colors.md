# 19: Tests that read `pal` without an engine

**What to build:** `probe::use_theme` (= `pal::apply`, used by `tests/syntax_kept.rs` with no engine) and the unit tests in `kit.rs` (~90 lines), `ansi.rs`, `file.rs` (e.g. `mark_color == pal::ERROR`), `marks.rs`, `filter_hl.rs` read colors with no engine, where `tokens()` panics. Give them an engine-free way: the snapshot of ticket 14 (a test helper `use_theme(name)` that fills it from the Catalog), or colors passed in where the code can take them.

**Blocked by:** 14 (done together with 15 per file)

**Status:** ready-for-agent

Rule (owner, 2026-12-20): nsh-core's own `Tokens` + `set_tokens` are the one color store. Evidence: ticket 03 `## Prototype result` and `## Isolation result` (branch `claude/tokens-prototype-a6a4bc`, throwaway code in `crates/log_nsh/src/proto.rs`, do not merge it as is). Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] `probe::use_theme` fills the snapshot; `tests/syntax_kept.rs` passes unchanged in meaning
- [ ] Each listed unit test is moved to the snapshot or to passed-in colors, none calls `tokens()`
- [ ] `tests/themes.rs` (headless engine) passes
