# 06: Focus on a value inside a word

**What to build:** Focus on this value works for `user=∅` and `∅/∅` as it does for a `∅` that is a whole word. These are the values users ask for most: `user=`, `status=`, `id=`.

Today `Template::fixed` returns `None` for `SlotKind::Inner`, so there is nothing to put in the Filter.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] A token can hold its masked text and the values some of its `∅` are fixed to; the others still take anything
- [ ] `user=∅` fixed to `u41` takes `user=u41` and not `user=u4` or `user=u410`
- [ ] `∅/∅` with the first fixed to `3` takes `3/5` and `3/4`, not `4/5`; the second can then be fixed too
- [ ] `matches`, `relation`, `slots`, `text` and `fixed` know the new token. `relation` answers Some where only the line can tell
- [ ] The text says the value: `request user=u41 path=∅`, in the Patterns card and in `focused_on`
- [ ] Conditions already saved are read as before (test with a saved Filter and a Saved Scope); an unknown token in a saved file drops that condition, not the whole Filter
- [ ] `patterns.values` says `focusable: true` for them, and `patterns.focus` takes them by `slot` and `value`; the error "sits inside a word" goes away
- [ ] The test `a_value_inside_a_token_is_listed_but_cannot_be_fixed` is changed to the new behavior

## Comments

2026-12-24. `Token::Exact` on the whole word would be enough for `user=∅`, but for `∅/∅` it would fix both values, so it is not used. Spec scenario to add: `request user=∅ path=∅`, Focus on `u41`.
