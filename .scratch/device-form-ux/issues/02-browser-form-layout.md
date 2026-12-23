# 02: Browser form: open under the address, Test in the foot

**What to build:** on the Browser form (Add and Settings), Host and a narrow Port come first with "Open a browser" and "About the profile" right under them; the browser program path follows. Test is the foot's button, as for SSH and ADB, instead of a section of its own.

**Blocked by:** None (needs branch `claude/adb-form-integ` in main first; shares the form and index with 01).

**Status:** done — Open a browser under the address, Test in the foot (76664f6d) [code read 2026-12-23, not built or tested]

- [ ] No "Test" or "Open a browser" section heading in the form
- [ ] The foot's Test checks the debugging port typed, saved or not, and says the result
- [ ] The index lists the address and the browser program, in that order
- [ ] A Port that is empty or out of range is refused with its message
