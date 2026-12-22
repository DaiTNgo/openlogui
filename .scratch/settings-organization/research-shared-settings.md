# Research: how other apps let one setting live in several places (2026-12-21)

Question: log_nsh has app-wide preferences (Settings tab) and, next to them, things set per Log Space (view settings), per Device, per Project and per Log Format. Some values are asked for in two places already (Density, Pretty, Search Highlight, Source Column). How do other apps keep one setting reachable from several places without it becoming several settings?

Sources are vendor docs only; read through search summaries, not each page in full.

## What the others do

| App | Layers | One setting, several places | Sources |
|---|---|---|---|
| VS Code | User (all workspaces) → Workspace (overrides User) → Folder; language overrides win over non-language ones | A single Settings editor shows each setting once; a "Modified elsewhere" indicator (v1.69) says another scope changes it; the `@modified` filter lists changed ones | [Getting started](https://code.visualstudio.com/docs/editing/getting-started), [v1.69 notes](https://code.visualstudio.com/updates/v1_69) |
| Zed | User file, then project `.zed/settings.json` merged over it; some settings are project-only, some (theme, vim_mode) cannot be set per project | Project settings also reachable in the Settings Editor; project files that can run commands sit behind a trust (restricted mode) gate | [Configuring Zed](https://zed.dev/docs/configuring-zed), [Worktree Trust](https://zed.dev/blog/secure-by-default) |
| JetBrains IDEs | IDE (global) and Project; a page or row carries a "For current project" icon, anything without it is global | The scope is marked **on the setting**, not by two different dialogs; project values can be the defaults for new projects. Their forums show the pain when the icon lies (a project-marked setting that leaks to all projects) | [Configure the IDE](https://www.jetbrains.com/help/idea/configuring-project-and-ide-settings.html) |
| Chrome | Default for all sites + per-site exceptions; a per-site entry replaces the default | Site settings page holds the default; the address-bar lock holds the same choice for this site; "All sites" lists the exceptions | [Site settings](https://support.google.com/chrome/answer/114662) |

## What they share

1. **Few layers, fixed order.** Two or three, the narrower one wins. Nobody has five.
2. **A setting is defined once.** Name, type, default, scope are one record; every control for it (the full Settings page, a toolbar toggle, a popover) reads and writes that record. VS Code's `@modified`, Chrome's lock icon and JetBrains' project icon are views onto the same data.
3. **The scope is visible where the value is.** JetBrains' icon, VS Code's "modified elsewhere", Chrome's "all sites" list. A user who flips a value must be able to tell what else it changes.
4. **An override can always be dropped** (VS Code "Reset setting", Chrome "Reset permissions"): the narrower layer is removed, the default shows again.
5. **Not everything is overridable.** Zed: theme and vim mode are not per project. Anything that makes the app run a program is gated (Zed's trust mode).

## What log_nsh already has

- App layer: `settings.tsv` via `prefs::DEFS` (31 rows). Each Def has a page, a label, a default and a control; no scope, no list of other places.
- Narrower layers that exist as their own models: a Log Space's view (Filter, Search, hidden columns, Highlight Rules; ADR-0043 copies it as text), a Device's settings, a Log Format's Highlight Templates, a Remote File's Live Window (CONTEXT.md L13: one app-wide value applied to each file separately).
- Controls for one value in two places: Density (Settings + Palette), Pretty (Settings + Inspector header), Search Highlight (Settings + Keymap command), Source Column (Settings + Columns). Each was added by hand; nothing says they are the same setting except the help text.
- Rows marked "per Device" / "per Remote File" in `place` that are in fact app-wide (Files copied at once, Live Window): the place describes where it is applied, not where it is set.

## Decision (user, 2026-12-21): global only

The user chose one layer: every setting is global. No override per Log Space or Device, no Project layer, no "Overridden in N". The research above stays as the reason for the parts that still apply (2, 3 and 5 of "What they share").

1. **One layer.** A setting has one value for the whole app, kept in `settings.tsv`.
2. **One definition per setting, several surfaces.** `Def` gains `also_at`: the inline controls that edit the same global value (Density in the view bar and Palette, Search Highlight's Keymap command, Time Gap…). Every inline control is built from the Def (`setting_control(def)`), not written by hand, so they cannot drift.
3. **Inline control says it is global.** Beside it: "All Log Spaces" (a small hint) and "Change in Settings" link to the row. No chip that switches between states, no ↺ that drops an override (↺ stays on the Settings row: back to the default).
4. **What varies per Log Space or Device is not a setting.** Filter, Search, hidden columns, Highlight Rules, Scope (view state, ADR-0043) and a Device's connection details stay where they are; they are not rows of Settings and do not get a default.
5. **Rows that say "per Device" or "per Remote File"** (Files copied at once, Live Window) are global values applied to each one separately (CONTEXT.md L13); their `place` says "each Device" / "each file", not "per".
6. **Nothing that runs a program or opens access** (Editor, ADB program, MCP switches) is ever carried by a pasted View Settings Text (ADR-0043; Zed's trust gate).
7. **Removed instead of mirrored:** where a control already sits in the one place that uses it, the Settings row goes (Pretty, Source Column; ticket 04).

## Risks

- Two surfaces for one value need one write path; a surface that keeps its own copy (a local signal) shows a stale value. `setting_control` must read `Prefs` only.
- Global only means a user who wants Compact for one noisy Log Space cannot; accepted.
