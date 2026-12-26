# Design system of log_nsh

How the app looks, and why. This page says what the code cannot; for the rest it points at the code, which is right where the two differ. It holds no color values and no tables of sizes, because those go stale here.

Read it before you change anything the user sees. The general rules are NSH's Design Guides (the skill `nsh-design-guides`); this page is our own style on top, and wins where they differ ([below](#where-we-differ-from-the-design-guides)).

## Principles

1. **The log comes first.** The space, the contrast and the strong colors belong to the lines. Everything around them is quiet.
2. **A color means something.** Red is for errors only, amber for warnings only. Blue (`primary`) is what can be pressed or is chosen. The rest is neutral; INFO and DEBUG are too, so that errors and warnings stand out. Never by color alone: a word or an icon says it as well.
3. **Nothing moves by itself.** Hover, focus, a message, or a ticking number does not shift what is around it. Room is kept for what comes and goes. Going to another kind of tab may move a bar's items once (ADR-0050).
4. **MESSAGE is never cut for speed.** A line is drawn whole and scrolls sideways.
5. **Dense, not cramped.** Rows and controls are small, because people compare many of them. Groups are told apart by space and one thin line, not by boxes in boxes.
6. **It works without a GPU.** Some users run it on a Windows Cloud PC. No blur, no glass, no shaders.

## Where things live

| What | Where |
|---|---|
| Colors: their names, how to add one | `crates/log_nsh/src/kit/tokens.rs` |
| Theme files, light and dark | `crates/log_nsh/assets/themes/README.md` |
| Grounds worked out from tokens (hover, tint) | `kit/colors.rs` |
| Lengths, heights, opacities | `kit/sizes.rs` (`sp`, `size`, `alpha`) |
| Fonts | `kit/families.rs` |
| Components, to look at | `log_nsh --widget-book [group]` (debug build) |
| Which component for what | `docs/agents/add-a-feature.md`, "Widgets" |
| Icons and the meaning of each | `CONTEXT.md`, "Icons"; ADR-0046 |
| Words used in the UI | `CONTEXT.md` |
| Shortcuts | ADR-0053; drawn with `key_caps`, plain text in menus and tooltips |
| Questions, notes, the next step | ADR-0054 |
| How a bar gives way when narrow | ADR-0050 |
| Why widgets come from nsh-base | ADR-0047 |

`kit/` is short for `crates/log_nsh/src/kit/`.

## Color

- Read colors as `theme().muted_foreground` or `theme().primary_soft()`. A hex value belongs in a theme file.
- Pick a token by what it means, not by how it looks today. When none fits, add one.
- Every built-in Theme has to work, light and dark, not only ours.
- Text to be read needs 4.5:1 on its ground; an edge or mark that carries meaning needs 3:1. `ghost` is fainter than either: only for what may be missed, such as a separator or something off.
- Where a hue only tells things apart (fields of a Log Format, Agent Groups), it is none of the three that mean something. Highlight colors are the user's own choice.

## Text

- IBM Plex Sans for the interface. IBM Plex Mono for log lines, paths, commands, keys and numbers that tick. The user can change the data font and both sizes, so a width worked out from text takes the text scale into account.
- `text_xs()` for almost everything, `text_sm()` for titles and Search, `text_lg()` for the heading of a page.
- Weight, then the muted color, makes hierarchy; a bigger size comes last. One weight in every state, so choosing something does not move its neighbours.
- *Italics* mean one thing: the name of the Preview Tab, which the next thing looked at replaces (ADR-0056). Its tooltip and its accessible name say it in words.
- A grey hint has to earn its place: "Hints" in `docs/agents/add-a-feature.md`.

## Space, corners, layers

- The gap says how close two things are: 2 to 4 pt inside a control, 6 to 8 between related controls, 12 between groups, 16 and more between sections. Use the step builders (`gap_1p5()`, `px_2()`); `sp` is for sums.
- The padding belongs to the component, the gap to its parent.
- `rounded_md` for buttons, chips and rows; `rounded_lg` for cards, menus and dialogs; `rounded_full` for pills, dots and switches.
- Layers are told apart by a 1 pt edge and the ground, with no shadow. A dialog has a scrim as well.
- A line between two regions is drawn once, by one of them.

## States

Written in the kit, once. A screen does not style them.

| State | Look |
|---|---|
| Hover | the text color laid thinly over the ground (`hover_bg`; `hover_soft` in dense lists). Never another size, weight or text color |
| Selected row | its own ground (`primary_row`); it keeps that color under the pointer |
| On (a toggle) | `primary_soft` ground. In the status bar and dock heads only the icon turns blue |
| Its menu is open | the hover ground, until the menu closes |
| Disabled | dimmed, no hover; its tooltip says why where that is not plain |
| Error in a field | red edge, and the reason under it in a line whose height is kept (`message_slot`) |
| Keyboard focus | a 2 pt ring in `primary`, 1 pt outside the control (`focus_ring`); inside a list's row, whose neighbours touch it (`focus_ring_inside`). The ground stays. A field has its own edge in `primary` instead |
| Pressed | the hover ground, about twice as strong, at once and without scaling; over the ground of a chosen row. It comes with `hover_bg`, `hover_soft` and the controls of the kit |

## Which surface

The smallest that does the job:

- a tooltip for a name, a shortcut or a text that is cut; never for something the user must know;
- a menu for actions, a popover for a few controls;
- `question_at` or `note_at` at the control for a short question, or for why a press did nothing;
- a dialog for a form of many fields, a preview or a sign-in;
- the status bar for Undo, and for what the user did not start.

Prefer Undo to a question when it can be undone.

A tab in a window of its own (ADR-0057) keeps its look: the window's head is the tab strip with that one tab, and Back to Tab at its end. Its status bar is always there, so a note that comes moves nothing.

## Where we differ from the Design Guides

On purpose. Do not "fix" these.

| The guides | Here | Why |
|---|---|---|
| Buttons of 32 pt | 20 to 24 pt | many controls beside a dense log |
| No bar at the edge of the current item | a blue bar in the sidebars | as in VS Code, which our users work in |
| Popups and dialogs that grow in | they show at once | speed, and Cloud PCs without a GPU |
| Shadows on what floats | an edge only | same |
| Liquid Glass, sound | none | dense text; a tool people keep open all day |

## Checks

These tests in `crates/log_nsh/tests/views/` hold the rules above: `no_literals` (sizes, weights and colors written by hand), `no_ghost_words` (words in `ghost`), `kit_themes_contrast` (what `faint` and `hint` reach in each theme), `focus_and_press` (the ring and the pressed ground), `props_only` and `no_own_looks` (looks made outside the kit), `widget_book` (each builder is in the book), `text_fits` and `bottom_no_shift`. An exception says why on its line: `// token-ok: reason`, `// style-ok: reason` or `// ghost-ok: reason`.
