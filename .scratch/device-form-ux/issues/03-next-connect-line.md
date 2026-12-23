# 03: "Changes apply on the next connect" only when it matters

**What to build:** in Device Settings the line shows only while the Device is connected and has changes not yet in effect: unsaved ones, or ones saved since it connected.

**Blocked by:** None (can start immediately).

**Status:** done — the line shows only while a change waits for a connect (cc83525b) [code read 2026-12-23, not built or tested]

- [ ] Not shown for a Device that is not connected
- [ ] Not shown for a connected Device with nothing changed
- [ ] Shown after an edit and after Save, until the Device connects again
