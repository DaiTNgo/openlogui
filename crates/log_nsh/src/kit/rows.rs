//! A row of a list: of a dock, a picker, a popup. Its height, padding, corner and grounds are here, and the
//! same box is what a `checkbox` or `switch` row stands in.

use crate::kit::tokens::AppTheme;
use crate::kit::{Says, alpha, colors, focus_ring_inside, no_ground, size};
use nsh_base::theme;
use nsh_core::AccessibilityState;
use nsh_core::prelude::*;

/// The bar at the left of a `Sidebar` row: the chosen one, or where the keyboard cursor is.
const EDGE_W: f32 = 2.0; // token-ok: the width of the edge bar

/// How high a row is: 22, 26 (a list, a popup) or 30 (a picker, a search overlay).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum RowSize {
    Small,
    Medium,
    Large,
}

impl RowSize {
    pub(crate) fn height(self) -> f32 {
        size::text_h(match self {
            RowSize::Small => size::BTN_SM,
            RowSize::Medium => size::ROW_H,
            RowSize::Large => size::FIELD_H,
        })
    }
}

/// `Sidebar`: on the dock's ground, with a bar at its left edge when chosen.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum RowAppearance {
    Default,
    Sidebar,
}

/// The side padding and the gap of a row of `size`.
fn padded(v: View, size: RowSize) -> View {
    match size {
        RowSize::Small => v.px_2().gap_1p5(),
        RowSize::Medium => v.px_2p5().gap_2(),
        RowSize::Large => v.px_3p5().gap_2(),
    }
}

/// The ground under the pointer: a chosen row keeps its tint, one step darker.
fn hover_ground(chosen: bool) -> AdaptiveColor {
    if chosen { colors::hovered(theme().primary_row()) } else { colors::fg_over(alpha::HOVER_OVERLAY) }
}

/// The ground while pressed: over a chosen row's tint.
fn press_ground(chosen: bool) -> AdaptiveColor {
    if chosen { colors::pressed(theme().primary_row()) } else { colors::fg_over(alpha::PRESSED_OVERLAY) }
}

/// The box of a `checkbox` or `switch` row. `chosen`: it takes the chosen ground while that is true. `disabled`: it
/// keeps its ground at rest.
pub(super) fn control_row(v: View, size: RowSize, chosen: Option<Reactive<bool>>, disabled: Option<Reactive<bool>>) -> View {
    let on = move |c: &Option<Reactive<bool>>| c.as_ref().is_some_and(|c| c.get());
    let rest = move |chosen: bool| if chosen { theme().primary_row() } else { no_ground() };
    let (at_rest, under, held) = (chosen.clone(), chosen.clone(), chosen);
    let (off_under, off_held) = (disabled.clone(), disabled);
    let v = padded(v.h(px(size.height())).flex_none(), size)
        .bg(move || rest(on(&at_rest)))
        .hover(move |s| s.bg(move || if on(&off_under) { rest(on(&under)) } else { hover_ground(on(&under)) }))
        .active(move |s| s.bg(move || if on(&off_held) { rest(on(&held)) } else { press_ground(on(&held)) }));
    // A picker's rows run from edge to edge.
    if size == RowSize::Large { v } else { v.rounded_md() }
}

/// A list row not yet built: see [`list_row`].
pub(crate) struct ListRow {
    id: Option<String>,
    size: RowSize,
    appearance: RowAppearance,
    selected: Option<Reactive<bool>>,
    current: Option<Reactive<bool>>,
    popup: Option<Reactive<bool>>,
    disabled: Option<Reactive<bool>>,
    dimmed: Reactive<bool>,
    inert: bool,
    passive: bool,
    grows: bool,
    rounded: bool,
    indent: Option<f32>,
}

/// A row of a list, `Medium` and `Default`. End with `on_press`, or with `face` where the row needs more than
/// a press (the pointer's position, a context menu, the focus) or something around it is pressed. The
/// children follow.
pub(crate) fn list_row(id: impl AsRef<str>) -> ListRow {
    ListRow::new(Some(id.as_ref().to_string()))
}

impl ListRow {
    pub(super) fn new(id: Option<String>) -> Self {
        ListRow {
            id,
            size: RowSize::Medium,
            appearance: RowAppearance::Default,
            selected: None,
            current: None,
            popup: None,
            disabled: None,
            dimmed: false.into_reactive(),
            inert: false,
            passive: false,
            grows: false,
            rounded: false,
            indent: None,
        }
    }

    pub(crate) fn size(mut self, size: RowSize) -> Self {
        self.size = size;
        self
    }

    pub(crate) fn appearance(mut self, appearance: RowAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The chosen one of its list: tinted, and screen readers hear it.
    pub(crate) fn selected(mut self, selected: impl IntoReactive<bool>) -> Self {
        self.selected = Some(selected.into_reactive());
        self
    }

    /// The keyboard cursor, where it is not the selection: a `Sidebar` row's bar then follows this alone.
    pub(crate) fn current(mut self, current: impl IntoReactive<bool>) -> Self {
        self.current = Some(current.into_reactive());
        self
    }

    /// A press opens a menu: whether it is open, when the row holds the hover ground.
    pub(crate) fn popup(mut self, open: impl IntoReactive<bool>) -> Self {
        self.popup = Some(open.into_reactive());
        self
    }

    /// Dimmed, no press, and screen readers hear it.
    pub(crate) fn disabled(mut self, disabled: impl IntoReactive<bool>) -> Self {
        self.disabled = Some(disabled.into_reactive());
        self
    }

    /// Faint but still pressed: what a filter leaves out, what cannot run here and says why when pressed.
    pub(crate) fn dimmed(mut self, dimmed: impl IntoReactive<bool>) -> Self {
        self.dimmed = dimmed.into_reactive();
        self
    }

    /// Shown in a list of rows, and not pressed: no pointer, no hover.
    pub(crate) fn inert(mut self) -> Self {
        self.inert = true;
        self
    }

    /// Lights up under the pointer, and is not pressed itself: its controls are. Dimmed, it is one switched off.
    pub(crate) fn passive(mut self) -> Self {
        self.passive = true;
        self
    }

    /// Its content starts this far in, in place of the row's own padding: under the names of the rows above.
    pub(crate) fn indent(mut self, indent: f32) -> Self {
        self.indent = Some(indent);
        self
    }

    /// At least its height: a row of two lines.
    pub(crate) fn grows(mut self) -> Self {
        self.grows = true;
        self
    }

    /// Corners, for a row that does not run from edge to edge.
    pub(crate) fn rounded(mut self) -> Self {
        self.rounded = true;
        self
    }

    /// The row without a press.
    pub(crate) fn face(self) -> View {
        let is = |f: &Option<Reactive<bool>>| f.as_ref().is_some_and(|f| f.get());
        let sidebar = self.appearance == RowAppearance::Sidebar;
        let base = move || if sidebar { theme().sidebar } else { no_ground() };
        let (selected, popup) = (self.selected.clone(), self.popup.clone());
        let ground: std::rc::Rc<dyn Fn() -> AdaptiveColor> = std::rc::Rc::new(move || {
            if is(&selected) {
                theme().primary_row()
            } else if is(&popup) {
                colors::fg_over(alpha::HOVER_OVERLAY)
            } else {
                base()
            }
        });

        let mut row = view().flex_none().flex_row().items_center();
        row = if self.grows { row.min_h(px(self.size.height())).py_1() } else { row.h(px(self.size.height())) };
        row = padded(row, self.size);
        let at_rest = ground.clone();
        row = row.bg(move || at_rest());
        if sidebar {
            // Where a list's titles stand over these rows, they line up with this padding and gap.
            let bar = self.current.clone().or_else(|| self.selected.clone());
            let under_bar = ground.clone();
            row = row
                .pl_2p5()
                .pr_1p5()
                .gap_1p5()
                .border_l(px(EDGE_W))
                .border_color(move || if is(&bar) { theme().primary } else { under_bar() });
        }
        if let Some(indent) = self.indent {
            row = row.pl(px(indent));
        }
        if self.rounded {
            row = row.rounded_md();
        }
        if self.passive {
            row = row.hover(|s| s.bg(hover_ground(false)));
        } else if !self.inert {
            let (selected, disabled) = (self.selected.clone(), self.disabled.clone());
            let (held_ground, held, held_off) = (ground.clone(), selected.clone(), disabled.clone());
            row = row
                .cursor_pointer()
                .hover(move |s| s.bg(move || if is(&disabled) { ground() } else { hover_ground(is(&selected)) }))
                .active(move |s| s.bg(move || if is(&held_off) { held_ground() } else { press_ground(is(&held)) }))
                .focus_visible(focus_ring_inside);
        }
        let (dimmed, faint) = (self.dimmed, if self.passive { alpha::INACTIVE } else { alpha::DIM });
        row = row.opacity(move || if dimmed.get() { faint } else { 1.0_f32 });
        if let Some(disabled) = self.disabled {
            let cursor = disabled.clone();
            row = row
                .disabled(disabled)
                .cursor(move || if cursor.get() { Cursor::Default } else { Cursor::Pointer })
                .disabled_style(|s| s.opacity(alpha::DISABLED));
        }
        if self.selected.is_some() || self.popup.is_some() {
            let (selected, popup) = (self.selected, self.popup);
            row = row.accessibility_state(move || AccessibilityState {
                selected: is(&selected),
                has_popup: popup.is_some(),
                expanded: popup.as_ref().map(|p| p.get()),
                ..AccessibilityState::default()
            });
        }
        if let Some(id) = &self.id {
            row = row.test_id(id);
        }
        row
    }

    pub(crate) fn on_press(self, press: impl Fn() + 'static) -> View {
        self.face().on_press(press)
    }
}

/// The end of a list row that turns into its buttons: `rest` while not `hot` (the pointer or the keyboard focus is not
/// on the row), `actions` while it is, in one slot, so nothing in the row moves. Both are always there: the keyboard and
/// screen readers reach the buttons of a row at rest.
pub(crate) fn row_end(hot: impl Fn() -> bool + Clone + 'static, rest: View, actions: View) -> View {
    let resting = hot.clone();
    view()
        .relative()
        .flex_none()
        .flex_row()
        .items_center()
        .justify_end()
        .h(px(size::text_h(size::BTN_XS)))
        .min_w(px(size::BTN_XS * 2.0))
        .child(rest.opacity(move || if resting() { 0.0_f32 } else { 1.0_f32 }))
        .child(actions.absolute().top(px(0.0)).right(px(0.0)).opacity(move || if hot() { 1.0_f32 } else { 0.0_f32 }))
}

/// A value of many lines with its share of them (0 to 1) as a bar behind it; `on` while what pressing it
/// does is in force, when it is edged and screen readers hear it chosen. It takes no press of its own: a
/// row that can be pressed adds `on_press`. Its children stand in a row, over the bar.
pub(crate) fn share_row(id: impl AsRef<str>, share: f32, on: impl Fn() -> bool + Clone + 'static) -> View {
    let edged = on.clone();
    let bar = view()
        .absolute()
        .left(px(0.0))
        .top(px(1.0))
        .bottom(px(1.0))
        .w(relative(share.clamp(0.005, 1.0)))
        .rounded_sm()
        .bg(theme().primary_soft());
    view()
        .relative()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(px(size::text_h(size::BTN_SM)))
        .px_1p5()
        .rounded_sm()
        .border_1()
        .border_color(move || if edged() { theme().primary } else { no_ground() })
        .says_selected(on)
        .test_id(id.as_ref())
        .child(bar)
}
