# Kit API for tickets 10-18 (the contract; code follows it)

All in `crates/log_nsh/src/kit/`, `pub(crate)`, from tokens (`theme()`, `size`, `sp`, `alpha`) and nsh builders, on nsh-base for behaviour.
Every pressable has `focus_visible`, a name for screen readers, and says disabled / selected / expanded by nsh-base, not by paint only.
Features give values, state and what a press does. They never set height, padding, border, radius, ground, text size or color of a control.

## buttons.rs (10, 13)
```rust
pub(crate) enum BtnTone { Primary, Secondary, Danger, Accent }          // Accent: accent text and border on the ground
pub(crate) enum BtnSize { Xs, Small, Regular, Row, Bar }                // BTN_XS, BTN_SM, BTN, ROW_H, SMALL_BAR_H
pub(crate) fn btn(label: impl IntoReactive<SharedString>, id: impl AsRef<str>) -> Btn   // text button, Secondary, Regular
impl Btn {  // each takes and gives self
  primary(bool)  tone(BtnTone)  size(BtnSize)
  enabled(impl Fn() -> bool + 'static)       // off: nsh-base disabled, dimmed, no press
  icon(Icon)  key(&'static str)              // icon before, key hint after ("⏎")
  width(f32)  min_w(f32)  tip(impl Into<SharedString>)  name(impl Into<SharedString>)  // name: for screen readers
  no_focus()                                 // Terminal's Stop
  popup(impl Fn() -> bool + 'static)         // has_popup, expanded
  on_press(impl Fn() + 'static) -> View
  face() -> View                             // no press: the trigger given to a Menu
}
pub(crate) fn ibtn(icon: Icon, label: impl Into<SharedString>, id: impl AsRef<str>) -> IconBtn   // Small (BTN_SM), tooltip = label
impl IconBtn {
  size(BtnSize)  glyph(f32)  color(impl Into<AdaptiveColor>)
  on(impl Fn() -> bool + 'static)            // accent on soft accent ground, `selected`
  enabled(..)  popup(..)  in_row()           // in_row: the stronger hover, for a button in a row or field
  round()  no_tip()  word(impl IntoReactive<SharedString>)   // word: text after the icon
  on_press(impl Fn() + 'static) -> View
  on_press_at(impl Fn(Point<Points>) + 'static) -> View      // the pointer's page position, to place a menu
}
pub(crate) fn mark_btn(mark: &'static str, label, id, on: impl Fn() -> bool + 'static, press) -> View   // ".*", "Aa": a toggle with a mono mark
```
`action_btn`, `action_btn_state`, `icon_btn`, `small_icon_btn`, `text_btn*` stay as short forms, on the same code.

## chips.rs (14)
```rust
pub(crate) fn chip(..)                       // moved from shapes.rs: a status or tag
pub(crate) fn choice_chip(label: impl Into<SharedString>, id: impl AsRef<str>, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View  // pill, nsh-base Toggle; on = primary_border + primary_soft + primary
pub(crate) fn action_pill(label: impl Into<SharedString>, id: impl AsRef<str>, press: impl Fn() + 'static) -> View     // accent pill
pub(crate) fn removable_chip(content: impl IntoElement, remove_label: impl Into<SharedString>, remove_id: impl AsRef<str>, remove: impl Fn() + 'static) -> View
pub(crate) fn pill(content: impl IntoElement) -> View      // the muted pill alone
```

## notes.rs (15)
```rust
pub(crate) enum NoteTone { Hint, Muted, Warn, Error, Ok }      // Hint = theme().hint(): the one hint color
impl NoteTone { pub(crate) fn color(self) -> AdaptiveColor }
pub(crate) fn note(t: impl IntoReactive<SharedString>, tone: NoteTone) -> Text        // text_xs, sans, wraps
pub(crate) fn note_line(t: impl IntoReactive<SharedString>, tone: NoteTone) -> Text   // one line, cut with …
pub(crate) type Hint = Option<(String, AdaptiveColor, Option<&'static str>)>;
pub(crate) fn message_slot(id: &str, error: impl Fn() -> Option<String> + 'static, hint: impl Fn() -> Hint + 'static) -> View  // fields.rs `slot_with`, moved; test id `<id>-error`
pub(crate) fn empty_state(t: impl IntoReactive<SharedString>, tone: NoteTone, id: &str, buttons: Vec<View>) -> View   // centered in what is left
```
`size::NOTE_LINE_H` (17): a line of `text_xs` with its leading.

## headings.rs (16)
```rust
pub(crate) fn heading(t: impl IntoReactive<SharedString>) -> Text         // text_sm, SEMIBOLD, foreground: a form's section
pub(crate) fn dialog_title(t: impl IntoReactive<SharedString>) -> Text    // the same look, a dialog's title
pub(crate) fn section_head(title: impl IntoReactive<SharedString>, action: Option<View>) -> View   // heading, action at the end
pub(crate) fn labelled_row(label: impl IntoReactive<SharedString>, label_w: f32, control: impl IntoElement) -> View  // label left
pub(crate) fn labelled(label: impl IntoReactive<SharedString>, control: impl IntoElement) -> View   // label over field; flex_1
```
`cap` stays for small caps headings; `section_cap` goes.

## fields.rs (11, 18)
```rust
pub(crate) fn field() -> Input               // SMALL_BAR_H, px_2, rounded_md, border, ground, mono, text_xs
pub(crate) fn field_sm() -> Input            // ROW_H, the same look (Settings rows)
pub(crate) fn bare_field() -> Input          // inside a box that draws the edge: flex_1, min_w 0, sans, text_xs
pub(crate) trait FieldLook { fn error_when(self, bad: impl Fn() -> bool + 'static) -> Self; fn words(self) -> Self; }  // for Input; words = sans
pub(crate) fn field_box_on(..)               // moved from shapes.rs
pub(crate) fn select_trigger(value: impl IntoElement, id: impl AsRef<str>, width: Option<f32>, bad: impl Fn() -> bool + 'static) -> View  // box + ChevronDown ICON_SM; no press of its own
```

## cards.rs (17)
```rust
pub(crate) fn card() -> View                 // p_3, gap_2, rounded_lg, border, background: a card in a page
pub(crate) fn popover_card(width: f32) -> View   // py_1, rounded_lg, border, background
pub(crate) fn dialog_card(width: f32) -> View    // dialog_surface + DIALOG_PAD + gap_2p5, max_w 90%
pub(crate) fn dialog_foot(buttons: Vec<View>) -> View   // at the end, gap_2
```
In `size`: `DIALOG_SM` 380, `DIALOG_MD` 420, `DIALOG_LG` 520, `DIALOG_PAD` 18, `DIALOG_TOP` 120.

## check_rows.rs (ui-behaviors/03)
```rust
pub(crate) fn switch_row(on: bool, label: impl Into<SharedString>, id: &str, press: impl Fn() + 'static, content: impl IntoElement) -> View
pub(crate) fn tick_row(on: bool, label: impl Into<SharedString>, id: &str, press: impl Fn() + 'static, content: impl IntoElement) -> View
pub(crate) fn tick_row_in(on: bool, color: impl Into<AdaptiveColor>, mark: Icon, label, id: &str, press, content) -> View   // Filter's Hide
```
Row: flex_row, items_center, gap_2, pointer cursor, `.focusable(false)`, `.on_press`, no role or state of its own; the component first, then `content`. One Tab stop: the component.

## overlay.rs (18)
```rust
pub(crate) fn menu_choice_row(label: impl Into<SharedString>, hint: impl Into<SharedString>, on: bool, enabled: bool, id: &str, go: impl Fn() + 'static) -> MenuItemElement  // tick, label, hint
```
