# 0046. Every Icon Is One Named Lucide Icon, With One Meaning

> **Status: accepted (2026-12-20).** Decided with the icon review `.scratch/icon-vocabulary/`.

## Context

A review on 2026-12-20 found about 70 icons drawn by hand in six places (`kit::ic`, the Files toolbar, the connection kinds, the Live strips, the Bottom View and one-offs). Two were the same path (Log Space and folder; Telnet and "Files follows the Shell's folder"), one picture meant three things (the sliders: Commands, Command Palette, Options; the eye: Scope, Watch, hidden files), one meaning had several pictures (two play triangles, two trashes, two Backs), and five text characters (`▾ ▸ ✓ × ›`) acted as icons.

nsh has an icon set as crates: `nsh-icon` draws an `Icon` in the text color, and `nsh-icon-lucide` holds Lucide, one constant per icon, compiled in only when used.

## Decision

1. **No registry.** Screens name the Lucide icon directly (`Lucide::Funnel`); the meaning of each is in CONTEXT.md (Icons), and a test fails when a used icon is not listed there. An icon is never a path or string in a screen's own file.
2. **From Lucide.** An icon is a `Lucide::Xxx` constant of `nsh-icon-lucide`. An app-drawn icon is allowed only where Lucide has no fitting one, with `// own` and a reason.
3. **One meaning, one Icon.** Two meanings may not share one Lucide icon, and one icon does not stand for two meanings. If a meaning needs a picture another meaning has, the second takes the next-best Lucide icon. CONTEXT.md (Icons) lists the meaning of each.
4. **No text characters as icons.** `▾ ▸ ✓ ×` are `Lucide::ChevronDown`, `ChevronRight`, `Check` and `X`. Key names (`↵ ⌘ ⇧`) and the Terminal's typed `›` stay text.
5. **Functions take `Icon`.** Builders (`icon`, `icon_btn`, `bar_btn`, `checkbox`, the Files tools) take `nsh_icon::Icon`, not a string.

## Consequences

- The picture of an icon is changed by naming another `Lucide::`; no path is edited.
- Lucide's lines are 2 of 24 units; `ICON_BEARING` is derived for that grid. At the smallest size (`ICON_XS`) a fine icon may read badly; check there when choosing.
- Open: `Lucide::SquareSplitHorizontal` is a split, not the "back into the box" drawn on paper. Look at it in the app and change the name if it confuses.
- The same part in two places has the same icon: the right sidebar of a Log Space and of a Device tab are both `Lucide::PanelRight`.
