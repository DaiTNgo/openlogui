# 06: Focus on a value inside a word

**What to build:** Focus on this value works for `user=∅` and `∅/∅` as it does for a `∅` that is a whole word. These are the values users ask for most: `user=`, `status=`, `id=`.

Today `Template::fixed` returns `None` for `SlotKind::Inner`, so there is nothing to put in the Filter.

**Blocked by:** None (can start immediately).

**Status:** done, tests not run

- [x] A token can hold its masked text and the values some of its `∅` are fixed to; the others still take anything
- [x] `user=∅` fixed to `u41` takes `user=u41` and not `user=u4` or `user=u410`
- [x] `∅/∅` with the first fixed to `3` takes `3/5` and `3/4`, not `4/5`; the second can then be fixed too
- [x] `matches`, `relation`, `slots`, `text` and `fixed` know the new token. `relation` answers Some where only the line can tell
- [x] The text says the value: `request user=u41 path=∅`, in the Patterns card and in `focused_on`
- [x] Conditions already saved are read as before (test with a saved Filter and a Saved Scope); an unknown token in a saved file drops that condition, not the whole Filter
- [x] `patterns.values` says `focusable: true` for them, and `patterns.focus` takes them by `slot` and `value`; the error "sits inside a word" goes away
- [x] The test `a_value_inside_a_token_is_listed_but_cannot_be_fixed` is changed to the new behavior

## Comments

2026-12-24. `Token::Exact` on the whole word would be enough for `user=∅`, but for `∅/∅` it would fix both values, so it is not used. Spec scenario to add: `request user=∅ path=∅`, Focus on `u41`.

2026-12-25. Done with `Token::Inner { masked, fixed }`. The tests were written but not run (parallel agents commit only), and nothing was compiled. The "from the line" matching is `Analyzed::original_wild`. A quoted value is compared with its quotes, spaces and any `∅` in it. `patterns.focus` and the values list build on the pattern's own template, so one action fixes one value; fixing a second on the same condition is in `Template::fixed` only, and two actions give two conditions (either passes).

2026-12-25. Merged into `claude/patterns-ux`; the related tests pass there (log_nsh lib and views, log_core pattern). Looked at in the app: the details beside the list, a log with and one without times and levels, light theme only. Boxes still open were not checked.
