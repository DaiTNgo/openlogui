# 05: Log view in captioned groups; "Appearance" inside Appearance renamed; shorter help

**What to build:** The Log view page reads as three groups, not eight switches in a row; the Light/Dark row stops sharing its name with its page; help texts say one thing each.

**Blocked by:** 02, 03 (they edit the same `DEFS`)

**Status:** ready-for-human

Found by reading `prefs.rs` `DEFS` and `settings/page.rs` `rows` (a `group` caption draws only on the first row of a group).

- Log view today, in this order: Search Highlight (Bottom View), Syntax Color, Value Colors, Time histogram, Source Column, Density, Time Gap, Pretty (Inspector). Colors, row layout and an Inspector switch alternate with no caption. The first row's `place` says "Focus Pane" while CONTEXT.md and the memory call it the Bottom View's Focus group.
- Proposed groups: **Colors** (Syntax Color, Value Colors, Search Highlight) · **Rows** (Density, Time Gap, Source Column) · **Inspector** (Pretty).
- Appearance page: a row named **Appearance** (System / Light / Dark) under a page named Appearance, next to **Theme**. Rename the row "Light or dark" (macOS says "Appearance", VS Code "Color Theme"; here the page already has the first name, so the row names the choice).
- Help texts that run to three sentences: Data Font (name, empty fallback, list of names), Appearance, Performance Monitor, MCP Server, Follow from Files. A setting's row has a name, one help sentence, and the place; the rest (fallback, edge cases) goes into a tooltip on a ⓘ or the first sentence is kept and the rest removed. Decide per row; the aim is that no row's help needs scrolling in a 780 px column.
- `place` (the mono word after the name) is "where it applies" for most rows ("all windows", "Focus Pane") but names a **parent setting** for Agents ("MCP Server") — see 06. Keep it for scope only.
- Several rows duplicate a control already visible elsewhere (Density is a Command; Pretty is a switch in the Inspector header; Source Column is also a column switch in the Columns section). That was decided (2026-12-12, 2026-12-18); not reopened here. The row's help says so in a few words ("also in the Inspector header").

- [ ] `group` set on the first row of Colors, Rows, Inspector (drawn by `rows`)
- [ ] Row "Appearance" → "Light or dark"; test ids (`set-appearance-*`) keep the key
- [ ] Help of the five long rows cut to one sentence; what is cut goes to CONTEXT.md if it is a rule
- [ ] `place` of Search Highlight reads "Bottom View"

## Comments

2026-12-22: implemented on branch `claude/settings-organization`; not compiled, not tested, not merged into main.
