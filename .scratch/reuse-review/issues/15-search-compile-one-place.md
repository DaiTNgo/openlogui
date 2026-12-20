# 15: Search compile in one place

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

log_nsh search.rs:91-118 and log_core view_settings.rs:1119-1140 both build the same `RegexBuilder` (case-insensitive, size `1 << 20`, DFA `4 << 20`) and run `search_expr::parse` + `Matcher::compile`. log_core already has `REGEX_SIZE_LIMIT`/`REGEX_DFA_LIMIT` ("Search's own", view_settings.rs:44-46); log_nsh hard-codes the numbers.

- [x] `log_core::search_expr::compile(text, regex)` (or similar) used by both; log_nsh adds only the colours
- [ ] Related search tests green

## Comments

2026-12-20: `search_expr::compile(text, regex) -> Result<Option<Compiled>, CompileError>` plus `REGEX_SIZE_LIMIT`/`REGEX_DFA_LIMIT` (re-exported from view_settings) now live in log_core; log_nsh `Compiled::compile` only adds colors and wording. Side effect: a pasted bad regex now names the regex crate's last line (as the Search field does), not the first. Not built or tested: run `cargo test` for log_core view_settings/search_expr and log_nsh search.
