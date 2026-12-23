# 09: One definition per setting, several surfaces, one global value

**What to build:** A setting is defined once (`prefs::Def`) and its value is global. Every control for it, in Settings or inline (view bar, Inspector header, Palette), is built from that Def and reads and writes the same `Prefs` value. See `research-shared-settings.md`; decision: global only (user, 2026-12-21).

**Blocked by:** 04 (the final list of rows)

**Status:** ready-for-human

Replaces the first draft of this ticket (default + override per Log Space/Device), dropped by the user.

- `Def` gains `also_at: &[Surface]` (the inline places that edit it). A test lists every Def with its surfaces.
- `setting_control(def)` builds the inline control from the Def; surfaces that exist today (Density, Search Highlight, Time Gap if it gets one) move onto it. No local copy of the value.
- An inline control carries a short hint "All Log Spaces" and a link "Change in Settings" that opens the page on the row.
- Rows whose `place` says "per Device" / "per Remote File" are reworded (each Device, each file): the value is global.
- Not here: overrides, Project layer, "Overridden in N". A Path or Command kind is never read from a pasted View Settings Text.

- [ ] `also_at` on `Def`; every inline control built by `setting_control`
- [ ] The hint and the link on inline controls; the link opens Settings on that row
- [ ] Test: changing the value in one surface changes it in all, and in `settings.tsv`
- [ ] `place` of Files copied at once and Live Window reworded
- [ ] CONTEXT.md **Setting**: one value for the whole app; what differs per Log Space is view state

## Comments

2026-12-22: implemented on branch `claude/settings-organization`; not compiled, not tested, not merged into main.

2026-12-23 (user): the hint "All Log Spaces" and the link "Change in Settings" are dropped from inline controls; the tooltip says the value applies to all Log Spaces.
