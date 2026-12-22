# 03: A Performance page: Memory, Performance Monitor and Diagnostics together

**What to build:** One **Performance** page in place of Memory, holding what is about the cost of running the app and finding what is slow: Warm Tab Budget, Index Cache, Index Cache Limit, Performance Monitor, and the Diagnostics block. Appearance keeps only looks.

**Blocked by:** None

**Status:** ready-for-human

Found by reading `settings/page.rs` (Appearance body = rows + theme notes + `diagnostics::settings_block`), `prefs.rs` `DEFS`.

- Performance Monitor ("measure how fast the app draws") and Diagnostics ("save a text file with version, OS, renderer… attach it to a report") are tools for finding and reporting slowness, listed under Appearance. Nobody looking for "why is it slow" goes there; nobody changing the theme wants them.
- Memory has three rows (Warm Tab Budget, Index Cache, Index Cache Limit): too small for a page of its own; "Disk" is a caption inside it.
- Diagnostics' "Include full paths" switch is not a row of `DEFS`: it keeps its own signal (`diagnostics/save.rs:161` `full`, `set_include_full_paths`), so it has no blue dot, no ↺, and `Prefs::page_changed` does not see it. Either make it a `Def` (Switch(false)) or say why not.
- Other pointers to the old place must follow: `diagnostics/report.rs:32` and its test (`"Settings › Appearance › Performance Monitor"`), `diagnostics/perf_monitor.rs:1`, `diagnostics/save.rs:104` ("button of Settings › Appearance too"), `spaces/warm.rs:3`.

- [ ] `SetPage::Memory` becomes `SetPage::Performance` (id `perf`; old id `mem` still opens it)
- [ ] Performance Monitor row and `settings_block` move; captions "Memory", "Disk", "Measure", "Report"
- [ ] "Include full paths" becomes a row of `DEFS` (or a documented exception, with the reason in `copy.rs`)
- [ ] The report text and tests that name the old page say "Settings › Performance"
- [ ] Appearance page: Theme, Light/Dark, Data Font, Data Font Size, theme notes

## Comments

Amended 2026-12-21: no Performance page. Memory rows join Files and memory (see 02); Performance Monitor, the Diagnostics block and "Include full paths" are removed (10), the Palette commands stay. What is left to do here: take Performance Monitor and Diagnostics out of Appearance and fix the pointers that name the old page (`diagnostics/report.rs:32` and its test, `perf_monitor.rs:1`, `save.rs:104`, `spaces/warm.rs:3`).

## Comments

2026-12-22: implemented on branch `claude/settings-organization`; not compiled, not tested, not merged into main.
