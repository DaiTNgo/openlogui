# 15: Search compile in one place

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

log_nsh search.rs:91-118 and log_core view_settings.rs:1119-1140 both build the same `RegexBuilder` (case-insensitive, size `1 << 20`, DFA `4 << 20`) and run `search_expr::parse` + `Matcher::compile`. log_core already has `REGEX_SIZE_LIMIT`/`REGEX_DFA_LIMIT` ("Search's own", view_settings.rs:44-46); log_nsh hard-codes the numbers.

- [ ] `log_core::search_expr::compile(text, regex)` (or similar) used by both; log_nsh adds only the colours
- [ ] Related search tests green
