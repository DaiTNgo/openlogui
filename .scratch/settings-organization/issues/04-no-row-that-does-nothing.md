# 04: No row for a setting the build does not use; Warm Tab Budget is wrongly marked unused

**What to build:** A setting appears on its page only when the app acts on it. The wrong `live: false` of Warm Tab Budget is fixed; "Time histogram" leaves the page until the histogram is built.

**Blocked by:** None

**Status:** ready-for-human

Found by reading `prefs.rs` `DEFS`, `settings/row.rs:51`, `spaces/warm.rs`.

- `row.rs:51`: a row with `!d.live` shows an amber line "Kept now; this build does not use it yet." The page still offers a control that changes nothing, and tells the user so after they tried it.
- **Warm Tab Budget** is `live: false`, but `spaces/warm.rs:38` reads `warmBudget` (and `:89` subscribes to it); tests set it (`live_watch.rs:71`, `live_dormant_cache.rs:76`). The user sees "does not use it" on a working setting. The flag is stale.
- **Time histogram** (`timeHistogram`, `live: false`) is read by nothing in `src/`: `filter/compute.rs` mentions a histogram, but no code reads the key. Only `tests/terminal_commands/agent_commands.rs:142` maps the Command `view.toggle_histogram` to it.
- The "Kept for later" idea made sense while features were planned; in a finished list it is noise, and a row that can be flipped with no effect breaks the rule "one place per function".

- [ ] `warmBudget` → `live: true` (check the help text still says what `warm.rs` does)
- [ ] Rows with `live: false` are not drawn and not found by Search; the value is still kept if present in `settings.tsv`
- [ ] `timeHistogram` stays in `DEFS` (agent test) but hidden; or the Command and the key are removed with it, if the histogram is not planned — decide in triage
- [ ] The amber line in `row.rs` and its style are removed if no row can reach it
- [ ] Test: no drawn row carries the "does not use it yet" text

## Comments

Amended 2026-12-21: Time histogram is removed by ticket 10 (hidden meanwhile). The Warm Tab Budget flag fix stays here.

## Comments

2026-12-22: implemented on branch `claude/settings-organization`; not compiled, not tested, not merged into main.
