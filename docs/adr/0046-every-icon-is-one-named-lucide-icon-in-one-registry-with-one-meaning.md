# 0046. Every Icon Is One Named Lucide Icon In One Registry, With One Meaning

> **Status: accepted (2026-12-20).** Decided with the icon review `.scratch/icon-vocabulary/`.

## Context

A review on 2026-12-20 found about 70 icons drawn by hand in six places (`kit::ic`, the Files toolbar, the connection kinds, the Live strips, the Bottom View and one-offs). Two were the same path (Log Space and folder; Telnet and "Files follows the Shell's folder"), one picture meant three things (the sliders: Commands, Command Palette, Options; the eye: Scope, Watch, hidden files), one meaning had several pictures (two play triangles, two trashes, two Backs), and five text characters (`▾ ▸ ✓ × ›`) acted as icons.

nsh has an icon set as crates: `nsh-icon` draws an `Icon` in the text color, and `nsh-icon-lucide` holds Lucide, one constant per icon, compiled in only when used.

## Decision

1. **One registry.** Every icon of the app is a constant of `kit::ic`, grouped by role (Objects, Connection kinds, Docks and panels, Actions, Navigation and state, Live strips). A new icon is added there, never as a constant, path or string in a screen's own file.
2. **From Lucide.** A constant is `pub const NAME: Icon = Lucide::Xxx;` from `nsh-icon-lucide`. An app-drawn icon is allowed only where Lucide has no fitting one, with `// own` and a reason.
3. **One meaning, one Icon.** Two names may not be one Lucide icon, and one name does not stand for two meanings. If a meaning needs a picture another meaning has, the second takes the next-best Lucide icon. CONTEXT.md (Icons) lists the meaning of each.
4. **No text characters as icons.** `▾ ▸ ✓ ×` are `CHEV_DOWN`, `CHEV_RIGHT`, `CHECK` and `CLOSE`. Key names (`↵ ⌘ ⇧`) and the Terminal's typed `›` stay text.
5. **The test is the guard.** `kit::registry_has_no_duplicate_paths` fails on two names with one `Lucide::` icon; `every_registry_icon_is_used_outside_the_registry` fails on a dead one.
6. **Functions take `Icon`.** Builders (`icon`, `icon_btn`, `bar_btn`, `checkbox`, the Files tools) take `nsh_icon::Icon`, not a string.

## Consequences

- The picture of an icon is changed by naming another `Lucide::`; no path is edited.
- Lucide's lines are 2 of 24 units; `ICON_BEARING` is derived for that grid. At the smallest size (`ICON_XS`) a fine icon may read badly; check there when choosing.
- Open: `RIGHT_DOCK` (PanelRight) and `FILES_DOCK` (PanelRightOpen) are close in Lucide; `SPLIT_ICON` is a split, not the "back into the box" drawn on paper. Look at them in the app and change the name if they confuse.
