//! Text fields, the box of a field, the spin button and the trigger of a dropdown.

use nsh_base::theme;
use nsh_core::element::input;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use std::ops::RangeInclusive;
use std::rc::Rc;
use crate::kit::tokens::AppTheme;
use crate::kit::alpha;
use crate::kit::btn_face;
use crate::kit::icon;
use crate::kit::mono_family;
use crate::kit::sans;
use crate::kit::size;
use crate::kit::sp;

/// The height of a field, of a dropdown's box and of a box around a field: `BTN_SM` (panel heads and filters),
/// `ROW_H` (a form) and `FIELD_H` (pickers and search overlays).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum FieldSize {
    Small,
    Medium,
    Large,
}

impl FieldSize {
    fn height(self) -> f32 {
        size::text_h(match self {
            FieldSize::Small => size::BTN_SM,
            FieldSize::Medium => size::ROW_H,
            FieldSize::Large => size::FIELD_H,
        })
    }
}

/// A bare text input, with the system's corrections off: on Windows, macOS and iOS they would
/// rewrite a path, a regex, a command or a name as it is typed. Every text field starts here.
pub(crate) fn text_input() -> Input {
    input().auto_correct(false)
}

/// A text field of a form, in mono, `Medium` until [`FieldLook::sized`] says otherwise.
pub(crate) fn field() -> Input {
    framed(text_input()).h(px(FieldSize::Medium.height()))
}

/// The filter over a dock's list, the same in every dock: the search mark and a small field. `label` is its
/// placeholder and what screen readers say.
pub(crate) fn dock_filter(id: impl AsRef<str>, label: &'static str, typed: Signal<String>) -> View {
    let field = field()
        .sized(FieldSize::Small)
        .words()
        .flex_1()
        .min_w(px(0.0))
        .placeholder(label)
        .label(label)
        .value(typed)
        .on_change(move |s: &str| typed.set(s.to_string()))
        .test_id(id.as_ref());
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_1p5()
        .px_2()
        .pt_2()
        .pb_1()
        .test_id("dock-filter")
        .child(icon(Lucide::Search, size::ICON_SM).text_color(theme().faint()))
        .child(field)
}

/// A field of several lines, `rows` high at first; it grows with its text.
pub(crate) fn text_area(rows: u32) -> Input {
    // Padding and both edges around the lines.
    let min = rows as f32 * size::text_h(size::LINE_MONO) + 2.0 * sp::SM + 2.0;
    framed(text_input()).multiline(true).min_h(px(min)).py_1p5().line_height(px(size::LINE_MONO))
}

/// The ground and type of a field, and its edge: `primary` while it has the focus.
fn framed(field: Input) -> Input {
    field
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .font_family(mono_family())
        .text_xs()
        .focus(|s| s.border_color(theme().primary))
}

/// A field inside a box that draws the edge.
pub(crate) fn bare_field() -> Input {
    text_input().flex_1().min_w(px(0.0)).font_family(sans()).text_xs()
}

/// What a form says about a [`field`].
pub(crate) trait FieldLook {
    fn sized(self, size: FieldSize) -> Self;
    /// A page's name in its head: the title's size, semibold.
    fn title(self) -> Self;
    /// A width that follows what is typed (a port, a name); without it the caller's box decides.
    fn width(self, width: f32) -> Self;
    /// The edge in the error color while `bad`, focused or not.
    fn error_when(self, bad: impl Fn() -> bool + 'static) -> Self;
    /// For words, not code: the sans font.
    fn words(self) -> Self;
    /// Dimmed, not typed in and not a Tab stop, and screen readers hear it: the field keeps its place in the form.
    fn off(self) -> Self;
}

impl FieldLook for Input {
    fn sized(self, size: FieldSize) -> Self {
        let v = self.h(px(size.height()));
        if size == FieldSize::Large { v.text_sm() } else { v.text_xs() }
    }

    fn title(self) -> Self {
        self.text_sm().font_weight(FontWeight::SEMIBOLD)
    }

    fn width(self, width: f32) -> Self {
        self.w(px(width))
    }

    fn error_when(self, bad: impl Fn() -> bool + 'static) -> Self {
        let bad = Rc::new(bad);
        let focused = bad.clone();
        self.border_color(move || if bad() { theme().error_edge() } else { theme().border })
            .focus(move |s| s.border_color(move || if focused() { theme().error_edge() } else { theme().primary }))
    }

    fn words(self) -> Self {
        self.font_family(sans())
    }

    fn off(self) -> Self {
        self.readonly(true).focusable(false).disabled(true).cursor(Cursor::Default).opacity(alpha::DISABLED)
    }
}

/// The box around an icon, a [`bare_field`] and buttons; its edge is `primary` while the focus is inside it.
pub(crate) fn field_box(size: FieldSize) -> View {
    view()
        .h(px(size.height()))
        .flex_row()
        .items_center()
        .gap_1()
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(theme().border)
        .focus_within(|s| s.border_color(theme().primary))
        .bg(theme().background)
}

/// The box of a dropdown: `value` and a chevron. It takes no press of its own: it is the trigger
/// given to nsh-base `Select` or `Menu`.
pub(crate) fn select_trigger(size: FieldSize, value: impl IntoElement, id: impl AsRef<str>, width: Option<f32>, bad: impl Fn() -> bool + 'static) -> View {
    let bad = Rc::new(bad);
    let focused = bad.clone();
    let v = view()
        .flex_row()
        .items_center()
        .h(px(size.height()))
        .px_2()
        .gap_1p5()
        .rounded_md()
        .border_1()
        .border_color(move || if bad() { theme().error_edge() } else { theme().border })
        .focus_visible(move |s| s.border_color(move || if focused() { theme().error_edge() } else { theme().primary }))
        .bg(theme().background)
        .test_id(id.as_ref())
        .child(view().flex_grow(1.0).flex_shrink(1.0).min_w(px(0.0)).flex_row().items_center().gap_1p5().child(value))
        .child(icon(Lucide::ChevronDown, size::ICON_SM).text_color(theme().faint()));
    match width {
        Some(w) => v.w(px(w)),
        None => v,
    }
}

/// A box around a field that stands in something pressable (a list whose empty space is pressed).
pub(crate) trait KeepsPresses: Sized {
    /// Its presses go no further: one in the field is not one on what lies under it, which would take the keyboard.
    fn keeps_presses(self) -> Self;
}

impl KeepsPresses for View {
    fn keeps_presses(self) -> Self {
        self.focusable(false).on_press(|| {})
    }
}

/// The dropdown of a dock panel's head that picks a saved set (a Highlight Template, a Saved Scope): `title` says the
/// one in use, cut when the head is narrow with the whole of it in a tooltip. `label` is what screen readers call it,
/// `press` opens its menu. The title's test id is `{id}-title`.
pub(crate) fn head_picker(title: impl Fn() -> SharedString + 'static, label: &'static str, id: &str, press: impl Fn() + 'static) -> View {
    use crate::kit::buttons::Says;
    let title = Rc::new(title);
    let shown = title.clone();
    select_trigger(FieldSize::Small, crate::kit::ui(move || shown()).flex_shrink(1.0).min_w(px(0.0)).truncate().text_color(theme().foreground).test_id(&format!("{id}-title")), id, None, || false)
        .flex_shrink(100.0)
        .min_w(px(HEAD_PICKER_MIN_W))
        .max_w(px(HEAD_PICKER_W))
        .label(label)
        .says_popup()
        .tooltip(crate::kit::overlay::tip_wrapped(move || title()))
        .on_press(press)
}
/// The widest the title of a [`head_picker`] makes it.
const HEAD_PICKER_W: f32 = 150.0;  // token-ok: the widest the name takes
/// The least a [`head_picker`] is: its chevron and the start of the title.
const HEAD_PICKER_MIN_W: f32 = 46.0;  // token-ok: still a target to press

/// A touchpad's scroll that makes one step of a [`SpinButton`]; a notch of a mouse wheel is one too.
const WHEEL_STEP: f32 = 20.0; // token-ok: touchpad distance of one step

/// A spin button not yet built: see [`spin_button`].
pub(crate) struct SpinButton {
    name: SharedString,
    id: String,
    value: Rc<dyn Fn() -> u64>,
    step: u64,
    range: Option<RangeInclusive<u64>>,
    width: f32,
}

/// A whole number typed or stepped: − field +, the arrow and page keys, the wheel. `name` is what screen readers call
/// it; the test ids are `{id}-input`, `{id}-minus` and `{id}-plus`. `value` is read reactively.
pub(crate) fn spin_button(name: impl Into<SharedString>, id: impl AsRef<str>, value: impl Fn() -> u64 + 'static) -> SpinButton {
    SpinButton { name: name.into(), id: id.as_ref().to_string(), value: Rc::new(value), step: 1, range: None, width: size::NAME_SM_W / 2.0 }
}

impl SpinButton {
    pub(crate) fn step(mut self, step: u64) -> Self {
        self.step = step;
        self
    }

    /// The buttons stop at its ends, and a typed number is held to it on Enter or blur.
    pub(crate) fn range(mut self, range: RangeInclusive<u64>) -> Self {
        self.range = Some(range);
        self
    }

    /// The width of the number's field.
    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// `on_change` hears each new number in the range.
    pub(crate) fn on_change(self, on_change: impl Fn(u64) + 'static) -> View {
        let SpinButton { name, id, value, step, range, width } = self;
        let on_change = Rc::new(on_change);
        let (now, held, set) = (value.clone(), range.clone(), on_change.clone());
        let bump = move |up: bool| {
            let at = untracked(|| now());
            let next = if up { at.saturating_add(step) } else { at.saturating_sub(step) };
            let next = held.as_ref().map_or(next, |r| next.clamp(*r.start(), *r.end()));
            if next != at {
                set(next);
            }
        };
        // The button itself is NumberInput's (it steps and is disabled at a limit); this is what is drawn in it.
        let face = |up: bool| {
            let (now, held) = (value.clone(), range.clone());
            let at_limit = move || {
                let at = now();
                held.as_ref().is_some_and(|r| if up { at >= *r.end() } else { at <= *r.start() })
            };
            btn_face(size::BTN_SM, size::BTN_SM)
                .rounded_md()
                .opacity(move || if at_limit() { alpha::DISABLED } else { 1.0 })
                .test_id(&format!("{id}-{}", if up { "plus" } else { "minus" }))
                .child(icon(if up { Lucide::Plus } else { Lucide::Minus }, size::ICON_SM).text_color(theme().fg_2()))
        };
        let shown = value.clone();
        let typed = range.clone();
        // nsh-base's root is a column until told: − field + would stand on top of each other.
        let mut number = nsh_base::number_input()
            .flex_row()
            .items_center()
            .gap_1p5()
            .value(move || Some(shown() as f64))
            .step(step as f64)
            .accessibility_label(Some(name))
            .decrement_button(face(false))
            .increment_button(face(true))
            // `focus:` is a class here: the typed style of a part has no states, and an edge set there would hide the focused one.
            .input_class("border-border bg-background focus:border-primary")
            .input_style(move |st| st.w(px(width)).h(px(FieldSize::Medium.height())).px_2().rounded_md().border_1().font_family(mono_family()).text_xs())
            // Typing reports numbers on the way (`1` on the way to `16`); only one in range is a value.
            .on_change(move |v: &Option<f64>| {
                let Some(n) = v.filter(|n| *n >= 0.0 && n.fract() == 0.0).map(|n| n as u64) else { return };
                if typed.as_ref().is_none_or(|r| r.contains(&n)) && n != untracked(|| value()) {
                    on_change(n);
                }
            });
        if let Some(r) = range {
            number = number.min(*r.start() as f64).max(*r.end() as f64);
        }
        let rest = signal(0.0_f32);
        view()
            .flex_row()
            .items_center()
            // `NumberInput` 0.10.1 has no wheel stepping.
            .on_wheel(move |e: &nsh_core::WheelEvent| {
                let mut acc = rest.get_untracked() + e.delta.points(Points(WHEEL_STEP)).y.0;
                // Up (negative) is more, as a spin box's.
                while acc <= -WHEEL_STEP {
                    bump(true);
                    acc += WHEEL_STEP;
                }
                while acc >= WHEEL_STEP {
                    bump(false);
                    acc -= WHEEL_STEP;
                }
                rest.set(acc);
            })
            .child(number.test_id(&format!("{id}-input")))
    }
}
