# 03: Text glyphs that act as icons become icons

Parent: `.scratch/icon-vocabulary/PRD.md`

**Status:** needs-triage

**Blocked by:** 01.

**What to build:** Replace the text glyphs used as icons with registry icons, so they follow icon size, stroke and color:

- `patterns_tab.rs` `▾` / `▸` → `CHEV_DOWN` / `CHEV_RIGHT`.
- `picker_ui.rs` `✓` → `CHECK`.
- `terminal.rs` `×` → `CLOSE`.
- The Terminal's `›` prompt stays text: it is part of the typed line, not an icon.

Key labels (`↵ ⌘ ⇧ ⌥ ↑↓`) stay text: they name keys.

- [ ] The four places draw the same icon as their siblings (compare the Patterns fold with the Filter fold).
- [ ] No row grows or shifts when the glyph becomes an icon (CONTEXT: no layout shift).
- [ ] Run only the tests of those three files.
