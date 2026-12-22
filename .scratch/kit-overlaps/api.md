# API of the four components (2026-12-22, names after Fluent UI)

**Status:** accepted by the user, 2026-12-22. For tickets 01-04. Prop names follow Fluent UI React v9 (user's choice); read from its `*.types.ts` on `microsoft/fluentui` `master`.
Where Fluent has no such prop, the name is ours and marked so. nsh-base says `checked` and `disabled` too. Built 2026-12-22 in
`kit/buttons.rs`, `kit/controls.rs`, `kit/segments.rs`; the source is the truth now.

## Rules for every component

- Constructor: what it always needs. Everything else is a prop with a default. The event comes last and builds the `View`.
- A look with several values is an enum, never two bools.
- `checked` and `disabled` take `impl IntoReactive<bool>`: a value or a closure. No `_live` twins, no `move || value`.
- `label` is what is read on screen. `name` (ours; Fluent uses `aria-label`) is what screen readers say.
- Same idea, same name in all four.

## Button

Fluent has `Button`, `ToggleButton` (`ButtonProps` plus `checked`), `MenuButton` and `Link`. Here one `Btn` is all of them: the extra props
are few, and one box paints every look.

```rust
btn(label, id) -> Btn          // text; Secondary, Row
ibtn(icon, name, id) -> Btn    // icon alone; Subtle, Small; the name is its tooltip too
```

| Prop | Type | Default | Meaning | From |
|---|---|---|---|---|
| `appearance` | `Primary` `Secondary` `Subtle` `Transparent` | by constructor | see below | Fluent (`Outline` left out: our `Secondary` is that) |
| `tone` | `Neutral` `Accent` `Danger` | `Primary`: `Accent`; else `Neutral` | what it says, not a color | ours |
| `size` | `Xs` `Small` `Medium` `Row` `Bar` | by constructor | height; an icon alone is that square | Fluent; `Xs`, `Row`, `Bar` ours |
| `shape` | `Rounded` `Circular` | `Rounded` | `Circular`: round ends, or a round icon button | Fluent |
| `icon` | `Icon` | | beside the label | Fluent |
| `icon_position` | `Before` `After` | `Before` | | Fluent |
| `flush` | flag | | no side padding: a link in a line of text | ours |
| `disabled` | bool or closure | `false` | dimmed, no press | Fluent |
| `checked` | bool or closure | not a toggle | makes it a toggle; screen readers hear `pressed` | Fluent `ToggleButton` |
| `popup` | closure: is it open | | "has popup" and expanded | ours (Fluent: `MenuButton`) |
| `expanded` | bool or closure | | folds a part, no popup | ours |
| `primary` | `bool` | | short for `appearance`: `Primary` or `Secondary` | ours, 55 calls |
| `icon_size`, `icon_color` | `f32`, color | by `size`, `tone` | | ours |
| `box_size`, `width`, `min_w` | `f32` | | `box_size`: a square outside the scale | ours |
| `key`, `mono` | text, flag | | key hint after the label; label in the data font (`.*`) | ours |
| `name`, `tip`, `no_tip` | text | `ibtn`: tooltip is its name | | ours (Fluent: `Tooltip` around it) |
| `in_row`, `no_focus`, `held` | | | hover over a row's own; Tab skips it; focus recovery (`row_focus` is its short form) | ours |

| `appearance` | At rest | Under the pointer | `checked` |
|---|---|---|---|
| `Primary` | filled in the tone | darker | not used |
| `Secondary` | page ground, edge | soft ground | soft accent ground, accent edge and text |
| `Subtle` | nothing, small text | soft ground | soft accent ground, accent text |
| `Transparent` | nothing | soft ground (Fluent: none) | no ground, only icon and text in accent |

A small link is `Subtle` + `Accent`: `text_btn` already is that (no ground, a hover ground, small accent text), so it needs no look of its own.

End with one: `on_press(|| ..)`, `on_press_at(|point| ..)`, `face()` (trigger of a `Menu`). Presets that return `Btn`: `link_btn`, `more_btn`, `chevron_btn`, `remove_btn` (the × of a row), `dock_btn` (status bar and docks).

| Today | Becomes |
|---|---|
| `.tone(BtnTone::Primary)` / `Secondary` | `.primary(true)` / `.primary(false)` |
| `.tone(BtnTone::Danger)` | `.appearance(Primary).tone(Danger)` |
| `.tone(BtnTone::Accent)` | `.tone(Accent)` |
| `.enabled(f)` | `.disabled(move \|\| !f())` |
| `.on(f)` | `.checked(f)` |
| `BtnSize::Regular` | `BtnSize::Medium` |
| `.edge()` / `.round()` | `.appearance(Secondary)` / `.shape(Circular)` |
| `.square(x)` | `.box_size(x)` (Fluent's `square` means square corners) |
| `.glyph(x)` / `.color(c)` | `.icon_size(x)` / `.icon_color(c)` |
| `ibtn(i, tip, id).word(text)` | `btn(text, id).icon(i).name(tip).tip(tip).appearance(Subtle)` |
| `text_btn(label, id, f)` | `btn(label, id).appearance(Subtle).tone(Accent).size(Small).on_press(f)` |
| `bar_btn(i, name, id, on, f)` | `ibtn(i, name, id).size(Medium).appearance(Transparent).checked(on).on_press(f)` |
| `soft_toggle(label, id, on, f)` | `btn(label, id).appearance(Subtle).size(Small).checked(on).on_press(f)` |
| `choice_chip(label, id, on, f)` | `btn(label, id).shape(Circular).size(Small).checked(on).on_press(f)` |
| `mark_btn(".*", name, id, on, f)` | `btn(".*", id).mono().appearance(Subtle).box_size(BTN_SM).name(name).checked(on).on_press(f)` |
| `action_pill(label, id, f)` | `btn(label, id).tone(Accent).shape(Circular).size(Small).on_press(f)`; its soft ground goes (one caller) |

47 `text_btn` calls would each say four things: keep `link_btn(label, id)` as a preset that returns `Btn`, like `ibtn`.

## Segments

Fluent v9 has no segmented control. The behavior is that of its `RadioGroup` (`value`, `onChange`), so the group holds the value and exactly
one segment is on. Today each segment says for itself whether it is on.

```rust
segments(name, vec![
    segment(Auth::Password, "Password", "auth-pw"),
    segment(Auth::Agent, "Agent", "auth-agent").disabled_because("No agent is running"),
])
.value(auth).size(SegSize::Small).on_change(|v| ..)
```

| Prop | On | Type | Meaning | From |
|---|---|---|---|---|
| `value` | group | `T: Clone + PartialEq`, value or closure | the chosen one | Fluent `RadioGroup` |
| `on_change` | group | `Fn(T)` | | Fluent |
| `size` | group | `Small` `Medium` | | Fluent `TabList` |
| `shape` | group | `Rounded` `Circular` | Circular: separate pills that wrap (added with ticket 03) | Fluent Button `shape` |
| `disabled_because` | segment | text | dimmed; tooltip and screen readers say why | ours: Fluent's `disabled` gives no reason |

`dropdown(name, id, items)` takes the same segments, `value` and `on_change`, and a `width`: exactly one of many (added with ticket 03).

Screen readers hear "not built yet" for every disabled segment today, whatever the reason is: this fixes it.

## Switch and Checkbox

```rust
switch(name, id).checked(on).on_change(|checked| ..)                                     // alone
switch(name, id).checked(on).label(row).label_position(Before).on_change(|checked| ..)   // the whole row is pressed
checkbox(name, id).checked(on).label(row).on_change(|checked| ..)
```

| Prop | Type | Default | Meaning | From |
|---|---|---|---|---|
| `checked` | bool or closure | `false` | | Fluent |
| `disabled` | bool or closure | `false` | | Fluent |
| `label` | element | none | what stands beside it; the row takes the pointer, the control the keyboard | Fluent |
| `label_position` | `Before` `After` | `After` | | Fluent |
| `indicator` (Checkbox) | closure to `(Icon, color)` | `Check`, accent | the filter's third state, a grey `X` for "hide these" | Fluent slot |
| `row` | `Small` `Medium` `Large` | none | with a label: a whole list row of that height, with its hover | ours |
| `tinted`, `grows` (Checkbox) | flag | | the chosen ground while ticked; at least that high, for two lines | ours |
| `held` (Checkbox) | `Held` | | focus recovery, where a press can remove the row | ours |
| `on_change` | `Fn(bool)` | | the value asked for; the filter steps through three and does not read it | Fluent |

Fluent's `checked: 'mixed'` is not taken: "hide these" is a choice of its own, not "some of them".

## One size per place (tickets 09, 10)

| Place | Height | Button | Field, select | Row |
|---|---|---|---|---|
| Dense rows, status bar | 20 | `Xs` | | |
| Panel heads, filters | 22 | `Small` | `Small` | `Small` |
| Toolbars | 24 | `Medium` | | |
| Forms, dialogs, cards, lists, menus | 26 | `Row` (default) | `Medium` (default) | `Medium` (default) |
| A page's head | 28 | `Bar` | | |
| The Open picker, search overlays | 30 | | `Large` | `Large` |

Fields: `field()` with `.sized` `.title` `.width` `.error_when` `.words`; `field_box(size)`, `select_trigger(size, ..)`, `text_area(rows)`,
`spin_button(name, id, value)`. Rows: `list_row(id)` with `.size` `.appearance` `.selected` `.current` `.popup` `.disabled` `.dimmed` `.inert`
`.grows` `.rounded`. Surfaces: `compact_card`, `accordion_card`, `dialog_foot`, `dialog_foot_bar`, `message_bar`, `overlay_*`. All of them are
in the Widget Book.

## Not taken from Fluent

`defaultChecked` (the app owns every value), `disabledFocusable`, `CompoundButton`: nothing here needs them today. If one is needed, use
Fluent's name.

## Added 2026-12-22 (tickets 18-22)

| On | Prop | From |
|---|---|---|
| Button | `badge`, `badge_dot` | Fluent `CounterBadge` |
| Button | `secondary` | Fluent `CompoundButton` |
| Button | `media` (an element in the icon's place) | Fluent `icon` slot |
| Button | `attention`, `dimmed`, `cut`, `folds` | ours |
| `split_btn(action, name, id)` | `on_press(press, more)` | Fluent `SplitButton` |
| Field | `off` | Fluent `Input` `disabled` |
| `list_row`, `checkbox`, `switch` | `indent` | Fluent `Tree` |
| `list_row` | `passive` | Fluent `ListItem` without `onAction` |
| `dialog_head(title, what)` | | Fluent `DialogTitle` |
