//! Switches, checkboxes and color swatches.

use crate::kit::row_focus::Held;
use crate::kit::rows::{RowSize, control_row};
use nsh_base::{checkbox as base_checkbox, color_swatch, switch as base_switch, theme};
use nsh_core::element::ComponentBuilder;
use nsh_core::{AccessibilityState, Checked};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_icon::Icon;
use nsh_icon_lucide::Lucide;
use std::rc::Rc;
use crate::kit::alpha;
use crate::kit::colors;
use crate::kit::focus_ring;
use crate::kit::icon;
use crate::kit::no_ground;
use crate::kit::sp;
use crate::size;

/// A `size`-point square tick box, paint only: ticked, it is filled with `color` and
/// shows `mark` (an icon) in the ground color; unticked, an empty box.
pub(crate) fn tick_box(ticked: bool, size: f32, color: impl Into<AdaptiveColor>, mark: Icon) -> View {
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
// `tick_box(..)` above stays the bare look (not pressable). [`switch`] and [`checkbox`] render the nsh-base
// `Switch` / `Checkbox` with the same look: focusable, Space/Return toggle it, screen readers hear its
// checked state.
//
// Who takes the press (it must never be both, or one click toggles twice):
//  * without `label`: the component owns the press and the test id.
//  * with `label`: the whole row is pressable (the label toggles too), so the ROW has the test id and keeps
//    the pointer press, and the component is inert to the pointer (`PointerEvents::None`: a click lands on
//    the row, never on the component). Keyboard focus and Space/Return stay on the component, and its change
//    calls the very same `Press` the row calls. One path per input device, so no double toggle.

/// A press shared by a row and the component inside it (see above).
type Press = Rc<dyn Fn()>;

/// The press as a plain closure, for `.on_press(...)` of the row.
fn run_of(p: &Press) -> impl Fn() + 'static {
    let p = p.clone();
    move || p()
}

fn switch_track(s: nsh_core::element::StyleRefinement) -> nsh_core::element::StyleRefinement {
    s.size_full().rounded_full().relative().bg(theme().track_off()).checked(|s| s.bg(theme().primary))
}

fn switch_thumb(s: nsh_core::element::StyleRefinement) -> nsh_core::element::StyleRefinement {
    let thumb_on_x = size::SWITCH_W - size::SWITCH_THUMB - sp::XXS;
    s.absolute()
        .top_0p5()
        .left(px(sp::XXS))
        .checked(move |s| s.left(px(thumb_on_x)))
        .w(px(size::SWITCH_THUMB))
        .h(px(size::SWITCH_THUMB))
        .rounded_full()
        .bg(theme().background)
}

/// The group whose press darkens a control: the control itself, or the row of its label where that row has no
/// ground of its own.
const PRESS: &str = "kit-control";

/// Over a control while it is pressed: its own ground is opaque. `disabled`: never.
fn press_cover(disabled: Option<Reactive<bool>>) -> View {
    view().absolute().inset_0().pointer_events(PointerEvents::None).group_active_named(PRESS, move |s| {
        s.bg(move || if disabled.as_ref().is_some_and(|d| d.get()) { no_ground() } else { colors::fg_over(alpha::PRESSED_OVERLAY) })
    })
}

/// The cursor of a control that may be disabled.
fn cursor_of(disabled: Reactive<bool>) -> impl Fn() -> Cursor + 'static {
    move || if disabled.get() { Cursor::Default } else { Cursor::Pointer }
}

/// The nsh-base `Switch` in a box of the switch's size. `checked` is a binding, so it stays mounted and keeps
/// the keyboard focus while its value changes.
fn switch_component(checked: Reactive<bool>, disabled: Option<Reactive<bool>>, name: Reactive<SharedString>, id: Option<&str>, inert: bool, press: impl Fn() + 'static) -> View {
    let mut sw = ComponentBuilder::accessibility_label(
        base_switch()
            .checked(checked)
            .size_full()
            .rounded_full()
            .cursor_pointer()
            .focus_visible(focus_ring)
            .track_style(switch_track)
            .thumb_style(switch_thumb)
            .on_change(move |_: &bool| press()),
        name,
    );
    if let Some(id) = id {
        sw = sw.test_id(id);
    }
    if inert {
        sw = sw.pointer_events(PointerEvents::None);
    }
    let mut out = view().relative().w(px(size::SWITCH_W)).h(px(size::SWITCH_H)).flex_none();
    if !inert {
        out = out.group_named(PRESS);
    }
    let cover = press_cover(disabled.clone()).rounded_full();
    if let Some(disabled) = disabled {
        sw = sw.disabled(disabled.clone()).cursor(cursor_of(disabled.clone()));
        // In a row, the row is dimmed.
        if !inert {
            out = out.disabled(disabled).disabled_style(|s| s.opacity(alpha::DISABLED));
        }
    }
    out.child(sw).child(cover)
}

/// Which side of the control its label stands on.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum LabelPosition {
    Before,
    After,
}

/// The pressable row of a control with a label. It is not a Tab stop and has no role of its own: the
/// component inside is both.
fn labelled_control(id: &str, control: View, label: AnyElement, position: LabelPosition, disabled: Option<Reactive<bool>>, size: Option<(RowSize, Option<Reactive<bool>>)>, press: &Press) -> View {
    let mut row = view()
        .flex_row()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .focusable(false)
        .test_id(id)
        .on_press(run_of(press));
    row = match size {
        Some((size, chosen)) => control_row(row, size, chosen, disabled.clone()),
        None => row.group_named(PRESS),
    };
    if let Some(disabled) = disabled {
        row = row.disabled(disabled.clone()).cursor(cursor_of(disabled)).disabled_style(|s| s.opacity(alpha::DISABLED));
    }
    match position {
        LabelPosition::Before => row.child(label).child(control),
        LabelPosition::After => row.child(control).child(label),
    }
}

/// The press of a control: asks for the other value of `checked`.
fn flip(checked: Reactive<bool>, on_change: impl Fn(bool) + 'static) -> Press {
    Rc::new(move || on_change(!untracked(|| checked.get())))
}

/// A switch not yet built: see [`switch`].
pub(crate) struct Switch {
    name: Reactive<SharedString>,
    id: String,
    checked: Reactive<bool>,
    disabled: Option<Reactive<bool>>,
    label: Option<AnyElement>,
    position: LabelPosition,
    row: Option<RowSize>,
}

/// A switch, off until told otherwise; `name` is what screen readers say.
pub(crate) fn switch(name: impl IntoReactive<SharedString>, id: impl AsRef<str>) -> Switch {
    Switch { name: name.into_reactive(), id: id.as_ref().to_string(), checked: false.into_reactive(), disabled: None, label: None, position: LabelPosition::After, row: None }
}

impl Switch {
    pub(crate) fn checked(mut self, checked: impl IntoReactive<bool>) -> Self {
        self.checked = checked.into_reactive();
        self
    }

    /// Dimmed, no press, and screen readers hear it.
    pub(crate) fn disabled(mut self, disabled: impl IntoReactive<bool>) -> Self {
        self.disabled = Some(disabled.into_reactive());
        self
    }

    /// What stands beside it: the whole row is then pressed, and has the test id.
    pub(crate) fn label(mut self, label: impl IntoElement) -> Self {
        self.label = Some(label.into_element());
        self
    }

    pub(crate) fn label_position(mut self, position: LabelPosition) -> Self {
        self.position = position;
        self
    }

    /// With a label: a whole row of that height, with a list row's padding, corner and hover.
    pub(crate) fn row(mut self, size: RowSize) -> Self {
        self.row = Some(size);
        self
    }

    /// `on_change` gets the value asked for.
    pub(crate) fn on_change(self, on_change: impl Fn(bool) + 'static) -> View {
        let press = flip(self.checked.clone(), on_change);
        match self.label {
            Some(label) => {
                let control = switch_component(self.checked, self.disabled.clone(), self.name, None, true, run_of(&press));
                labelled_control(&self.id, control, label, self.position, self.disabled, self.row.map(|size| (size, None)), &press)
            }
            None => switch_component(self.checked, self.disabled, self.name, Some(&self.id), false, run_of(&press)),
        }
    }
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
                .focus_visible(focus_ring)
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

/// The look of [`tick_box`] on an nsh-base `Checkbox`. `look` is a binding: a tick paints the same box again, so
/// it keeps the keyboard focus.
#[allow(clippy::too_many_arguments)]
fn checkbox_component(look: Rc<dyn Fn() -> Tick>, size: f32, disabled: Option<Reactive<bool>>, name: Reactive<SharedString>, id: Option<&str>, inert: bool, held: Option<Held>, press: impl Fn() + 'static) -> View {
    let (l_on, l_edge, l_bg, l_mark, l_show) = (look.clone(), look.clone(), look.clone(), look.clone(), look);
    let mut cb = ComponentBuilder::accessibility_label(
        base_checkbox()
            .checked(move || l_on().0)
            .rounded_sm()
            .cursor_pointer()
            .focus_visible(focus_ring)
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
        name,
    );
    if let Some(id) = id {
        cb = cb.test_id(id);
    }
    if inert {
        cb = cb.pointer_events(PointerEvents::None);
    }
    let mut out = view().relative().w(px(size)).h(px(size)).flex_none();
    if !inert {
        out = out.group_named(PRESS);
    }
    let cover = press_cover(disabled.clone()).rounded_sm();
    if let Some(held) = held {
        // `Checkbox` has no focus events: the box hears them.
        cb = cb.element_ref(&held.target);
        out = out.on_focus(held.on_focus).on_blur(held.on_blur);
    }
    if let Some(disabled) = disabled {
        cb = cb.disabled(disabled.clone()).cursor(cursor_of(disabled.clone()));
        // In a row, the row is dimmed.
        if !inert {
            out = out.disabled(disabled).disabled_style(|s| s.opacity(alpha::DISABLED));
        }
    }
    out.child(cb).child(cover)
}

/// A checkbox not yet built: see [`checkbox`].
pub(crate) struct Checkbox {
    name: Reactive<SharedString>,
    id: String,
    checked: Reactive<bool>,
    disabled: Option<Reactive<bool>>,
    label: Option<AnyElement>,
    position: LabelPosition,
    indicator: Rc<dyn Fn() -> (Icon, AdaptiveColor)>,
    held: Option<Held>,
    row: Option<RowSize>,
    tinted: bool,
    grows: bool,
}

/// A checkbox, unticked until told otherwise, with an accent check; `name` is what screen readers say.
pub(crate) fn checkbox(name: impl IntoReactive<SharedString>, id: impl AsRef<str>) -> Checkbox {
    Checkbox {
        name: name.into_reactive(),
        id: id.as_ref().to_string(),
        checked: false.into_reactive(),
        disabled: None,
        label: None,
        position: LabelPosition::After,
        indicator: Rc::new(|| (Lucide::Check, theme().primary)),
        held: None,
        row: None,
        tinted: false,
        grows: false,
    }
}

impl Checkbox {
    pub(crate) fn checked(mut self, checked: impl IntoReactive<bool>) -> Self {
        self.checked = checked.into_reactive();
        self
    }

    /// Dimmed, no press, and screen readers hear it.
    pub(crate) fn disabled(mut self, disabled: impl IntoReactive<bool>) -> Self {
        self.disabled = Some(disabled.into_reactive());
        self
    }

    /// What stands beside it: the whole row is then pressed, and has the test id.
    pub(crate) fn label(mut self, label: impl IntoElement) -> Self {
        self.label = Some(label.into_element());
        self
    }

    pub(crate) fn label_position(mut self, position: LabelPosition) -> Self {
        self.position = position;
        self
    }

    /// The mark and its color while ticked, read where they paint.
    pub(crate) fn indicator(mut self, indicator: impl Fn() -> (Icon, AdaptiveColor) + 'static) -> Self {
        self.indicator = Rc::new(indicator);
        self
    }

    /// Its list's focus recovery (`RowFocus::hold`), where a press can remove the row.
    pub(crate) fn held(mut self, held: impl Into<Option<Held>>) -> Self {
        self.held = held.into();
        self
    }

    /// With a label: a whole row of that height, with a list row's padding, corner and hover.
    pub(crate) fn row(mut self, size: RowSize) -> Self {
        self.row = Some(size);
        self
    }

    /// Its row takes the chosen ground while ticked: a list of what will be taken.
    pub(crate) fn tinted(mut self) -> Self {
        self.tinted = true;
        self
    }

    /// With `row`: at least that high, for a label of two lines.
    pub(crate) fn grows(mut self) -> Self {
        self.grows = true;
        self
    }

    /// `on_change` gets the value asked for.
    pub(crate) fn on_change(self, on_change: impl Fn(bool) + 'static) -> View {
        let press = flip(self.checked.clone(), on_change);
        let (grows, min) = (self.grows, self.row.map_or(0.0, RowSize::height));
        let tint = self.tinted.then(|| self.checked.clone());
        let row = self.row.map(|size| (size, tint));
        let (checked, indicator) = (self.checked, self.indicator);
        let look: Rc<dyn Fn() -> Tick> = Rc::new(move || {
            let (mark, color) = indicator();
            (checked.get(), color, mark)
        });
        match self.label {
            Some(label) => {
                let control = checkbox_component(look, size::ICON, self.disabled.clone(), self.name, None, true, self.held, run_of(&press));
                let v = labelled_control(&self.id, control, label, self.position, self.disabled, row, &press);
                if grows { v.h(auto()).min_h(px(min)).py_1p5() } else { v }
            }
            None => checkbox_component(look, size::ICON, self.disabled, self.name, Some(&self.id), false, self.held, run_of(&press)),
        }
    }
}
