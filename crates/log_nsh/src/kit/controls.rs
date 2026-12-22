//! Switches, checkboxes, soft toggles and segmented choices.

use crate::kit::row_focus::Held;
use nsh_base::{checkbox as base_checkbox, color_swatch, radio, radio_group, switch as base_switch, theme, toggle};
use nsh_core::element::ComponentBuilder;
use nsh_core::geometry::Axis;
use nsh_core::{AccessibilityState, Checked};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_icon::Icon;
use std::rc::Rc;
use crate::kit::alpha;
use crate::kit::colors;
use crate::kit::icon;
use crate::kit::no_ground;
use crate::kit::soft_ground;
use crate::kit::sp;
use crate::kit::ui;
use crate::size;

/// A `size`-point square checkbox: ticked, it is filled with `color` and
/// shows `mark` (an icon) in the ground color; unticked, an empty box.
pub(crate) fn checkbox(ticked: bool, size: f32, color: impl Into<AdaptiveColor>, mark: Icon) -> View {
    let color = color.into();
    view()
        // Only the look: the row or button around it takes the press. Screen readers hear its value.
        .role(AccessibilityRole::Checkbox)
        .accessibility_state(move || AccessibilityState {
            checked: Some(if ticked { Checked::True } else { Checked::False }),
            ..AccessibilityState::default()
        })
        .w(px(size))
        .h(px(size))
        .flex_none()
        .rounded_sm()
        .border_1()
        .border_color(if ticked { color } else { theme().input })
        .bg(if ticked { color } else { theme().background })
        .items_center()
        .justify_center()
        .child(icon(mark, (size - sp::XS).max(0.0)).text_color(theme().background).opacity(if ticked { 1.0 } else { 0.0 }))
}

// ----- switch and checkbox as nsh-base components (ADR-0047, ticket nsh-base 08) --------------------
//
// `checkbox(..)` above stays the bare look (a box that is not pressable: a dimmed or fixed row). The builders below render the nsh-base `Switch` / `Checkbox` with the same look: focusable,
// Space/Return toggle it, screen readers hear its checked state.
//
// Who takes the press (it must never be both, or one click toggles twice):
//  * `switch_btn` / `checkbox_btn`: the component owns the press and the test id. For a control that
//    stands alone, or whose wrapper row was only there to carry the press.
//  * `switch_in_row` / `checkbox_in_row`: the whole row stays pressable (the label toggles too), so the ROW
//    keeps the pointer press and the component is inert to the pointer (`PointerEvents::None`: a click
//    lands on the row, never on the component). Keyboard focus and Space/Return stay on the component,
//    and its change calls the very same `Press` the row calls. One path per input device, so no double toggle.

/// A press shared by a row and the component inside it (see above).
pub(crate) type Press = Rc<dyn Fn()>;

/// A `Press` from a closure.
pub(crate) fn press_of(f: impl Fn() + 'static) -> Press {
    Rc::new(f)
}

/// The press as a plain closure, for `.on_press(...)` of the row.
pub(crate) fn run_of(p: &Press) -> impl Fn() + 'static {
    let p = p.clone();
    move || p()
}

fn switch_track(on: bool, s: nsh_core::element::StyleRefinement) -> nsh_core::element::StyleRefinement {
    s.size_full().rounded_full().relative().bg(if on { theme().primary } else { theme().track_off() })
}

fn switch_thumb(on: bool, s: nsh_core::element::StyleRefinement) -> nsh_core::element::StyleRefinement {
    let thumb_on_x = size::SWITCH_W - size::SWITCH_THUMB - sp::XXS;
    s.absolute()
        .top_0p5()
        .left(px(if on { thumb_on_x } else { sp::XXS }))
        .w(px(size::SWITCH_THUMB))
        .h(px(size::SWITCH_THUMB))
        .rounded_full()
        .bg(theme().background)
}

/// The look of [`switch`] on an nsh-base `Switch`, in a box of the switch's size.
fn switch_component(on: bool, label: impl Into<SharedString>, id: Option<&str>, inert: bool, press: impl Fn() + 'static) -> View {
    let mut sw = ComponentBuilder::accessibility_label(
        base_switch()
            .checked(on)
            .size_full()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .track_style(move |s| switch_track(on, s))
            .thumb_style(move |s| switch_thumb(on, s))
            .on_change(move |_: &bool| press()),
        label.into(),
    );
    if let Some(id) = id {
        sw = sw.test_id(id);
    }
    if inert {
        sw = sw.pointer_events(PointerEvents::None);
    }
    view().w(px(size::SWITCH_W)).h(px(size::SWITCH_H)).flex_none().child(sw)
}

/// A switch that owns its press and `id`: Space/Return and a click both call `press`. `label` is what screen readers say.
pub(crate) fn switch_btn(on: bool, label: impl Into<SharedString>, id: &str, press: impl Fn() + 'static) -> View {
    switch_component(on, label, Some(id), false, press)
}

/// A switch inside a row that keeps the pointer press: only the keyboard reaches the component (see above).
pub(crate) fn switch_in_row(on: bool, label: impl Into<SharedString>, press: &Press) -> View {
    switch_component(on, label, None, true, run_of(press))
}

/// A row of color swatches on nsh-base `ColorSwatch` (no `ColorPicker` around: it reports the press).
/// `colors` are `0xRRGGBB`, `names` what screen readers say of each; `selected` says which is outlined
/// (read where the border paints, so a signal it reads repaints it); `press` gets the color pressed.
/// Swatch `i` has the test id `{id_prefix}-{i}`. The caller adds the row's own padding and test id.
pub(crate) fn swatch_row(colors: &[u32], names: &[&str], side: f32, selected: impl Fn() -> Option<u32> + Clone + 'static, id_prefix: &str, press: impl Fn(u32) + Clone + 'static) -> View {
    let mut row = view().flex_row().items_center().gap_1p5();
    for (i, c) in colors.iter().copied().enumerate() {
        let selected = selected.clone();
        let press = press.clone();
        row = row.child(
            color_swatch()
                .color(Some(rgb(c).into()))
                .accessibility_label(SharedString::from(names.get(i).copied().unwrap_or_default().to_string()))
                .w(px(side))
                .h(px(side))
                .flex_none()
                .rounded_md()
                .cursor_pointer()
                .border_2()
                .border_color(move || if selected() == Some(c) { theme().fg_2() } else { theme().background })
                .test_id(&format!("{id_prefix}-{i}"))
                .on_press(move |_: &Hsla| press(c)),
        );
    }
    row
}

/// Whether a box is ticked, its color while it is, and its mark.
pub(crate) type Tick = (bool, AdaptiveColor, Icon);

/// The look of [`checkbox`] on an nsh-base `Checkbox`. `look` is a binding: a tick paints the same box again, so
/// it keeps the keyboard focus.
fn checkbox_component(look: Rc<dyn Fn() -> Tick>, size: f32, label: impl Into<SharedString>, id: Option<&str>, inert: bool, held: Option<Held>, press: impl Fn() + 'static) -> View {
    let (l_on, l_edge, l_bg, l_mark, l_show) = (look.clone(), look.clone(), look.clone(), look.clone(), look);
    let mut cb = ComponentBuilder::accessibility_label(
        base_checkbox()
            .checked(move || l_on().0)
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .indicator_style(move |s| s.w(px(size)).h(px(size)).flex_none())
            .indicator(
                view()
                    .w(px(size))
                    .h(px(size))
                    .flex_none()
                    .rounded_sm()
                    .border_1()
                    .border_color(move || match l_edge() {
                        (true, color, _) => color,
                        _ => theme().input,
                    })
                    .bg(move || match l_bg() {
                        (true, color, _) => color,
                        _ => theme().background,
                    })
                    .items_center()
                    .justify_center()
                    .child(icon(move || l_mark().2, (size - sp::XS).max(0.0)).text_color(theme().background).opacity(move || if l_show().0 { 1.0_f32 } else { 0.0 })),
            )
            .on_change(move |_: &bool| press()),
        label.into(),
    );
    if let Some(id) = id {
        cb = cb.test_id(id);
    }
    if inert {
        cb = cb.pointer_events(PointerEvents::None);
    }
    let mut out = view().w(px(size)).h(px(size)).flex_none();
    if let Some(held) = held {
        // `Checkbox` has no focus events: the box hears them.
        cb = cb.element_ref(&held.target);
        out = out.on_focus(held.on_focus).on_blur(held.on_blur);
    }
    out.child(cb)
}

/// A checkbox that owns its press and `id`, in the look of [`checkbox`].
#[allow(dead_code)] // kept as kit API; tests read its source
pub(crate) fn checkbox_btn(ticked: bool, size: f32, color: impl Into<AdaptiveColor>, mark: Icon, label: impl Into<SharedString>, id: &str, press: impl Fn() + 'static) -> View {
    let color = color.into();
    checkbox_component(Rc::new(move || (ticked, color, mark)), size, label, Some(id), false, None, press)
}

/// A checkbox inside a row that keeps the pointer press: only the keyboard reaches the component (see above).
pub(crate) fn checkbox_in_row(ticked: bool, size: f32, color: impl Into<AdaptiveColor>, mark: Icon, label: impl Into<SharedString>, press: &Press) -> View {
    let color = color.into();
    checkbox_component(Rc::new(move || (ticked, color, mark)), size, label, None, true, None, run_of(press))
}

/// [`checkbox_in_row`] whose look follows a signal, held by its list's focus recovery.
pub(crate) fn tick_in_row(look: Rc<dyn Fn() -> Tick>, label: impl Into<SharedString>, held: Option<Held>, press: &Press) -> View {
    checkbox_component(look, crate::size::ICON, label, None, true, held, run_of(press))
}

// ----- repeated controls (tickets 03, 04, 25) --------------------------------

/// The box of a soft-accent toggle (size, ground, hover) around an nsh-base `Toggle` that owns the press,
/// the keyboard focus and `pressed` for screen readers. `inner` is what the toggle shows: `px_1p5()` and the
/// label, or nothing.
fn soft_toggle_base(id: impl AsRef<str>, on: Rc<dyn Fn() -> bool>, press: impl Fn() + 'static, inner: Option<Text>) -> View {
    let (on_bg, on_hover, on_pressed) = (on.clone(), on.clone(), on);
    let mut t = toggle()
        .flex_row()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .focus_visible(|s| s.bg(theme().accent))
        .pressed(move || on_pressed())
        .test_id(id.as_ref())
        .on_change(move |_: &bool| press());
    t = match inner {
        Some(label) => t.px_1p5().child(label),
        None => t.flex_1(),
    };
    view()
        .h(px(size::BTN_SM))
        .flex_none()
        .flex_row()
        .rounded_md()
        .bg(move || soft_ground(on_bg()))
        .hover(move |s| {
            s.bg(if on_hover() {
                colors::hovered(theme().primary_soft())
            } else {
                theme().accent
            })
        })
        .child(t)
}

/// A text toggle chip/button that paints `ACCENT_SOFT` ground and
/// `ACCENT` text when `on`, [`no_ground`] and `MUTED` text when
/// off, with fixed dimensions and a single font weight in both states.
pub(crate) fn soft_toggle(
    label: impl IntoReactive<SharedString>,
    id: impl AsRef<str>,
    on: impl Fn() -> bool + 'static,
    press: impl Fn() + 'static,
) -> View {
    let on: Rc<dyn Fn() -> bool> = Rc::new(on);
    let on_fg = on.clone();
    let label = ui(label)
        .text_xs()
        .text_color(move || if on_fg() { theme().primary } else { theme().muted_foreground });
    soft_toggle_base(id, on, press, Some(label))
}

/// How big the segments of [`segments`] are: `Small` (`BTN_SM`, pickers, Settings, paste mode)
/// or `Regular` (`BTN`, Device Settings).
#[derive(Clone, Copy)]
pub(crate) enum SegSize {
    Small,
    Regular,
}

/// One segment of [`segments`].
pub(crate) struct Seg {
    pub(crate) label: String,
    pub(crate) id: String,
    pub(crate) on: Rc<dyn Fn() -> bool>,
    pub(crate) pick: Option<Rc<dyn Fn()>>,
    why_off: Option<SharedString>,
}

impl Seg {
    /// A segment whose state is known when the row is built.
    pub(crate) fn new(label: impl Into<String>, id: impl Into<String>, on: bool, pick: impl Fn() + 'static) -> Self {
        Self::live(label, id, move || on, pick)
    }

    /// A segment that reads its state when it draws (a preference).
    pub(crate) fn live(label: impl Into<String>, id: impl Into<String>, on: impl Fn() -> bool + 'static, pick: impl Fn() + 'static) -> Self {
        Self { label: label.into(), id: id.into(), on: Rc::new(on), pick: Some(Rc::new(pick)), why_off: None }
    }

    /// A segment that is seen but cannot be picked: dimmed, `why` in its tooltip.
    pub(crate) fn disabled(label: impl Into<String>, id: impl Into<String>, on: bool, why: impl Into<SharedString>) -> Self {
        Self { label: label.into(), id: id.into(), on: Rc::new(move || on), pick: None, why_off: Some(why.into()) }
    }
}

/// A segmented choice on nsh-base `RadioGroup`: one of the segments is on; Tab enters at the
/// chosen one and Left/Right move the choice (a disabled segment is skipped). `CHROME` track with
/// `sp::XXS` padding and gap; `BG` ground and `FG` text when on, [`no_ground`] and `MUTED` when
/// off, one font weight in both states so neighbours never shift (ticket 25). `label` is what
/// screen readers call the set.
pub(crate) fn segments(label: &'static str, size: SegSize, items: Vec<Seg>) -> View {
    let (height, pad_x) = match size {
        SegSize::Small => (size::BTN_SM, sp::LG),
        SegSize::Regular => (size::BTN, sp::XL),
    };
    let mut group = ComponentBuilder::accessibility_label(
        radio_group().axis(Axis::Horizontal).flex_row().p_0p5().gap_0p5().rounded_md().bg(theme().muted),
        label,
    );
    for item in items {
        let Seg { label, id, on, pick, why_off } = item;
        let (on_bg, on_fg, on_checked) = (on.clone(), on.clone(), on);
        let off = pick.is_none();
        let mut r = ComponentBuilder::accessibility_label(
            radio()
                .checked(move || on_checked())
                .disabled(off)
                .h_full()
                .flex_row()
                .items_center()
                .justify_center()
                .px(px(pad_x))
                .rounded_sm()
                .cursor_pointer()
                .focus_visible(|s| s.bg(theme().accent))
                .bg(move || if on_bg() { theme().background } else { no_ground() })
                .test_id(&id)
                .on_change(move |_: &bool| {
                    if let Some(p) = &pick {
                        p()
                    }
                })
                .child(
                    ui(label.clone())
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || if on_fg() { theme().foreground } else { theme().muted_foreground }),
                ),
            if off { format!("{label}, not built yet").into() } else { SharedString::from(label) },
        );
        if off {
            r = r.opacity(alpha::DISABLED);
        }
        let mut cell = view().h(px(height)).flex_none().flex_row().child(r);
        if let Some(why) = why_off {
            cell = cell.tooltip(crate::kit::overlay::tip(why));
        }
        group = group.child(cell);
    }
    view().flex_row().child(group)
}
