# 0047. Widgets Come From nsh-base, the Kit Keeps the Look

> **Status: accepted (2026-12-20).** Decided with the review `.scratch/nsh-base-components/`.

## Context

The review found that `log_nsh` takes only `theme()`, the scroll bar and `Terminal` from `nsh-base`. Buttons, switches, checkboxes, tabs, tooltips, popups and dialogs are hand-written from `nsh_core` elements in `kit.rs` and the screens (323 `.on_press`, 17 lines about accessibility). No earlier record gave a reason: the kit grew before nsh-base 0.10, and the 2026-12-20 token decision (one token system, nsh-core's) was never applied to widgets.

nsh-base components are headless: no look of their own, but focus, arrow keys, disabled/selected/busy/expanded state for screen readers, tooltip timing and `hit_slop`.

## Decision

1. **A widget is an nsh-base component** (`Button`, `Switch`, `Checkbox`, `Toggle`, `Tabs`, `Tooltip`, `Popover`, `Menu`, `AlertDialog`, `Select`, `Tree`…) unless a ticket names what nsh-base cannot do.
2. **The kit keeps the look**: tokens, sizes, Lucide icons. `kit.rs` builders stay as thin wrappers, so call sites do not change.
3. **A hand-written widget is an exception with a named gap**, written where it lives. Known: the log grid, Column Header and resize guide line (scale, progressive index), the overview ruler, Syntax and Value Colors. The tab bar, sidebar tree, selects, docks and Bottom View (ADR-0034) are decided one by one in `.scratch/nsh-base-components/issues/03`.
4. **A gap is asked of nsh**, not rebuilt here, as for tokens.

## Consequences

- Tickets 01 and 02 of the review are unblocked; 03 decides each remaining widget as adopt, wrap or keep.
- Looks and layout must not change (no shift on hover, `no_literals` green); screenshots compare before and after.
- Keyboard focus and screen-reader state arrive with the move, not as a separate task.

## Exceptions (kept hand-written, 2026-12-20, ticket `nsh-base-components/03`)

| Thing | Gap in nsh-base |
|---|---|
| Sidebar tree (Log Spaces, files), Remote browse picker | `Tree` has one `selected`, no ticks, no drag source/target on rows |
| Bottom View (ADR-0034) | `DockArea` is a free pane tree; no "row of equal columns, a group dropped on a column joins it", no long-press lift |
| Column Header resize (`view/columns.rs`) | `ResizeHandle` resizes live; the decided UX is a guide line and the width on release |
| Column splitters of the Bottom View | `ResizeHandle` has no double-press event (needed for "equal widths") |
| Log grid | `DataTable` cells hold number/bool/text: no per-cell spans (Syntax Color, Value Colors), selection is rows/columns/cells, not Line Selection; resize is live |

## Amendment 2026-12-22: a look is written once, in `kit/`

A feature builds its screens from `kit/` and draws no control, field, note, chip, card or heading of its own, and no size of its own for them (tickets `nsh-base-components/10`-`19`). The builders and when to use each: `docs/agents/add-a-feature.md`, "Widgets". When the kit lacks a look, the look is added there first.

Kept by hand in a feature, because it is a row with its own content or a drawing of the domain: list rows (Devices, files, Palette, themes, fonts, history, patterns), the log grid, Column Header, Overview ruler, Ruler Lens, the Trace waterfall, `spark`, the QR code, the Terminal, the sidebar tree, the tab bar and Bottom View tabs, and fields with paint under their text (Search, Focus Find).

`tests/views/no_own_looks.rs` counts what is left per file; a count can only go down.

## Amendment 2026-12-22: a kit component is set by props only

The kit holds the style. A screen sets a component's props and says only where it stands (`flex_1`, `flex_none`, `flex_grow`, `flex_shrink`, `min_w(px(0.0))`, `max_w`, `w_full`, `self_*`, margins, `absolute` and its sides, `overflow_hidden`, `truncate`); it sets no size, padding, color, corner or font on it. A missing variant is a new prop. `tests/views/props_only.rs` counts the style calls left per file (a count can only go down); a one-off says why with `// style-ok: reason`. `row_btn`, `pressable`, `btn_face` and `bare_field` are raw parts, not components.

## Amendment 2026-12-23: one drag behind every resize handle

Every handle that resizes something (the docks' inner edges, the Bottom View's top edge and columns, the Column Header, the Traces tab's splitters, the Log Terminal's title bar and corners) is a `kit::Drag`; those on `nsh_base::ResizeHandle` feed it too. The drag owns when it starts, whether it moved, the pointer over the window, Esc, a drag the system takes over, and a handle that goes away while held: in each of the last three nothing is kept. A feature says only what is taken, what a move changes and how it ends.

What is kept is what the user set; what is drawn fits the window (`Layout::docks_in`, `Layout::height_in`): in a small window the right dock gives way first, then the left, and a bigger window gives the sizes back.

## Amendment 2026-12-25: a height that holds text grows with it

nsh draws text larger when the system's text size or the Interface Text Size says so. A fixed height of a box with text (a bar, a row, a field, a button, a chip) grows by the same factor, through one function, `size::text_h`; it never gets smaller, and at the usual size nothing changes. This is WCAG 1.4.4 (text up to 200% with nothing lost). A number worked out from such a height (`estimated_item_size`, the rows of a page, where a drop lands, where a popup stands) goes through it too. Boxes with no text keep their size: icons and their buttons, dots, rules, swatches, scroll bars. So does `line_height`, which nsh grows itself.

`tests/views/text_fits.rs` walks the main screens at 150% (width and height) and at 200% (height).

## Amendment 2026-12-25: the pointing hand is for links to outside the app

A control keeps the arrow: buttons, tabs, rows, switches, ticks, menu items, and text that goes to a line or a page of the app. The hand says "a link that leaves the app", as in Apple's Human Interface Guidelines and the Windows guidelines; what can be pressed says so by its hover and pressed grounds, which stay. The cursors that tell of something else stay too: resize, grab, text. The app has no such link today. One would be nsh-base's `Link`, or be named in `HANDS` of `tests/views/no_own_looks.rs`, which allows the hand nowhere else.
