# 04: Write the icon vocabulary down

Parent: `.scratch/icon-vocabulary/PRD.md`

**Status:** needs-triage

**Blocked by:** 02 (merged), 05 (so the names are final).

**What to build:** The PRD's tables, as they stand after ticket 02, go into CONTEXT.md as a short "Icons" section (meaning → name), and the rules (one meaning one icon; all in `kit::ic`; no glyph icons) into an ADR. Fix the sentence about Search History ("the clock icon in the field") to say the history icon, and the sentence calling the place icon "a maximize sign".

- [ ] CONTEXT.md names every icon of the registry once, with its meaning.
- [ ] The ADR says where a new icon is added and that the uniqueness test is the guard.
- [ ] `kit.rs` doc comment of `ic` points to the ADR.
