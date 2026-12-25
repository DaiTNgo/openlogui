# 01: `docs/design-system.md` describes the app that is there

Status: done
Type: task
Blocked by: None (after `ui-behaviors/04` if both are near, so the states are written once)

**Problem:** the file still describes the GPUI app's Zed theme: `ZedTheme` tokens in hex, a 240 pt sidebar, ⌘K and ⌘P for things they no longer do, tabs that are gone. Its own note at the top says the tokens are historical. An agent that reads it to learn the look builds the wrong one. NSH's Design Guides ask for the app's standards to be kept in the repo.

**What to build:** replace the whole text with a short page (about 100 lines) that says what the code cannot say and points to the code for the rest.

- **Principles**, ours: the log comes first; colors carry meaning (red for errors only, amber for warnings only, blue for what is pressed or chosen, INFO neutral); nothing moves on hover or when a tab changes; MESSAGE is never cut.
- **Where each thing lives**, one line each: colors `kit/tokens.rs` and `assets/themes/README.md`; lengths, fonts, opacities `kit/sizes.rs`; components `kit/`, seen with `log_nsh --widget-book`; icons in `CONTEXT.md` (Icons, ADR-0046); shortcuts ADR-0053; next steps and notes ADR-0054; how bars give way ADR-0050; where files go ADR-0048.
- **Which one to use**: `Btn` appearance and tone, `popover_card` / `dialog` / `question_at` / `note_at`, spacing by relationship (2, 4, 6, 8, 12, 16).
- **States**: hover, pressed, keyboard focus, selected, disabled, and how they differ.
- **Where we differ from the Design Guides, on purpose**:
  - controls are 20 to 24 pt, not 32: the app is dense;
  - pressable things show the pointing hand;
  - a bar marks the current row of a sidebar, as in VS Code;
  - popups open at once, without motion;
  - no Liquid Glass and no sound: dense text, and Cloud PCs without a GPU.

No hex values, no copied tables of sizes, no picture of the layout: they are what went stale. Check each statement against the code before writing it.

- [x] No `ZedTheme`, `gpui` or hex color is left in the file
- [x] Every path, ADR and builder named exists
- [x] The root `AGENTS.md` points to it in one line, for UI work
- [x] No other doc says the old things: `docs/research/` and closed tickets stay as they are

## Comments

2026-12-25. Written, in the working tree, not committed. Which component to use was in `docs/agents/add-a-feature.md` already, so the page points there. Focus and pressed are described as they are today, with a pointer to `ui-behaviors/04`: that ticket updates the two rows of the States table.
