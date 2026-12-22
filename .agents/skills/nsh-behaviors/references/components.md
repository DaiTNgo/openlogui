# Building with nsh-base in log_nsh

The API, the component model and the Rust recipes are in the official **`nsh`** skill (installed in `.agents/skills/nsh/`). Read it for anything about *how nsh works*; this page only holds what is specific to log_nsh. Do not copy API text from the official skill into this one: it drifts.

## Where to read what

| Need | Read |
|---|---|
| How a component runs (once, bindings, signals), state ownership, theme, events, focus, lists, testing, the finishing checklist | `nsh` skill: `references/coding-guides.md` (sections named in its `SKILL.md`) |
| Setters, events and a worked example of a base component | `nsh` skill: `references/rust-ui.md`: Rules for all of nsh_base, Buttons and links, Inputs, Select and combobox, Dialogs/sheets/popovers/menus/toasts, Tabs, Lists, Scrolling, Tables, Editor, Text view |
| Headless tests (`nsh_testing::Headless`, selectors, steps) | `nsh` skill: `references/rust-testing.md` |
| Commands, platforms, packaging | `nsh` skill: `references/tooling.md` |
| Look, spacing, hierarchy, motion, overlays, interface copy | skill `nsh-design-guides`, plus this repo's own rules (CONTEXT.md, ADR-0021/0027/0034, "no layout shift") |
| What a base component does underneath (keys, state machine, cost) | the `//!` block of `~/.cargo/registry/src/*/nsh-base-<version>/src/<component>.rs`; version from `crates/log_nsh/Cargo.toml` |
| A page of the docs | the `nsh` MCP `docs` tool, or `https://nsh.dev/elements/<name>.md`. The MCP answers for NSH 0.8.0, older than the crate (0.10.1): the crate source wins on a name |

Rule from the official skill that applies here: **never invent an API**; look the name up in the crate source before writing it.

## How log_nsh maps the official model

| Official skill | log_nsh |
|---|---|
| The app's `src/ui/` layer wraps each base component; features import `ui`, never base controls | `crates/log_nsh/src/kit/` is that layer (ADR-0047, 0048 R13: a closed list of what goes in). Screens use kit builders. A look the kit lacks becomes a kit variant first |
| Theme tokens, no raw colors | `theme()` and `AppTheme` (`primary_soft()`, `faint()`), `kit/tokens.rs`; the `no_literals` test fails on a literal color |
| Icons: SVG from one family through `Icon` | `Lucide::Name` through `icon(..)` (ADR-0046); a text character is never an icon |
| Design Guides "Finishing checklist" on screenshots in light and dark | Same, plus: no layout shift on hover or tab switch; compare screenshots before and after a look change |
| A motion inventory in `DESIGN.md` for each screen | log_nsh has no `DESIGN.md` for this; put the motion list in the ticket or ADR of the change. Decide with the user before adding motion to a screen that has none |
| Test every overlay and control by pressing it by label | Same; see Testing below |

## What the kit teaches (the log_nsh part the official skill cannot)

These are read from `kit/` and `spaces/tab_bar.rs`; follow them when adding a builder.

1. **One owner of the press.** If a row and the component inside it both take a pointer press, one click toggles twice. `switch_btn`/`checkbox_btn`: the component owns press and test id. `switch_in_row`/`checkbox_in_row`: the row keeps the pointer press, the component is inert to the pointer (`PointerEvents::None`), keyboard focus and Space/Return stay on the component, and its change calls the same `Press` (`Rc<dyn Fn()>`). One path per input device.
2. **The box keeps the look, the base component fills it.** `icon_btn` draws a sized, rounded, hover-grounded `view()` and puts a base `button()` inside it, which owns press, focus and the screen reader state (`.selected(..)`, `.accessibility_label(..)`, and for a button that opens a popup `.has_popup(true).expanded(|| Some(open()))`).
3. **Popups through the kit.** `popover_at(anchor, placement, align, offset, close, card)` is a base `Popover` open while mounted: build the card inside `when(open, ..)`; `close` runs when the user leaves it (Escape, press outside). Tooltips: `tip`, `tip_live`, `tip_bubble`. Menus: `menu_list`, `menu_row`, `menu_check_row`, `menu_sep`, `menu_popup_style`. Dialogs: `dialog_surface`, `dialog`, `dialog_with`.
4. **A wrapped component may forward less than you expect.** `nsh_base::Tab` forwards no context menu, tooltip, element ref or test id, so the view *inside* the tab keeps them, with the look (`spaces/tab_bar.rs`: `base_tab().selected(on).on_press(..).child(look_view)`; the list is `base_tabs().orientation(..).accessibility_label("Tabs")` inside a `scroll().horizontal().scrollbar(false)`). Check what a component forwards before putting a test id on it.
5. **Select example** with every setter in use: `devices/settings/route.rs` (`select().items(..).value(SelectValue::Controlled(..)).open(..).searchable(..).trigger(..).render_item(..).popup_class(..).item_class(..).on_open_change(..).on_change(..)`).
6. **Keys:** a control's own keys bind only while it is focused and no text input is editing (`When::NotEditing`, crate-private in nsh-base). log_nsh's global keys go through the Keymap, not through a component.

## Where log_nsh does not use nsh-base, on purpose (ADR-0047)

Sidebar tree and Remote browse picker (Tree has no ticks or drag), Bottom View (DockArea cannot do a row of equal columns), Column Header resize (guide line, width on release) and Bottom View splitters (double press), the log grid (per-cell spans, Line Selection). Do not "fix" these by moving them to base; ask nsh for the gap (ADR-0047 item 4).

## Testing

Headless tests on the real engine with `nsh_testing::Headless`; press by **label** (proves a screen reader can find the control) and by **id** for structure; wait for the result. Cover each overlay and control the change adds: press the trigger, press the item by its label, wait for the effect. Run only the related test (`cargo test --test <name>`); never `cargo build`/`check` (AGENTS.md).

## Checklist before adding a widget

1. Find the behavior rows in [behaviors.md](behaviors.md); find the base component and read its `//!` block and the official `rust-ui.md` section.
2. Is it in ADR-0047's exceptions? If yes, name the gap you rely on.
3. Build the look in `kit/` with tokens, sizes and Lucide icons. Decide who owns the press.
4. Set accessibility label, state and role on the component.
5. Add the Command and the `get_state` field ([agent-ready.md](agent-ready.md)).
6. Test headless by label and id, run only those tests, run `scripts/check_layout.sh`.
