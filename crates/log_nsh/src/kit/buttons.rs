//! Button builders on the nsh-base `Button`: text ([`btn`]) and icon ([`ibtn`]) buttons, the bar, note and
//! mark buttons, and the hover grounds.

use nsh_base::{ButtonElement, button, theme};
use nsh_core::element::ComponentBuilder;
use nsh_core::AccessibilityState;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_icon::Icon;
use std::cell::Cell;
use std::rc::Rc;
use crate::kit::alpha;
use crate::kit::colors;
use crate::kit::icon;
use crate::kit::mono;
use crate::kit::more_dots;
use crate::kit::soft_ground;
use crate::kit::ui;
use crate::size;

/// The design's 24×24 icon button (`.ib`): pressed paints it accent on soft accent ground.
pub(crate) fn icon_btn(path: Icon, label: &'static str, id: &'static str, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    icon_btn_with(path, label, id, on, None, press)
}

/// [`icon_btn`] of a button that opens a popup (a menu, a popover the app shows): screen readers hear
/// "has popup" and, by `open`, expanded or collapsed.
#[allow(dead_code)] // kit API
pub(crate) fn icon_btn_popup(path: Icon, label: &'static str, id: &'static str, on: impl Fn() -> bool + 'static, open: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    icon_btn_with(path, label, id, on, Some(Rc::new(open)), press)
}

fn icon_btn_with(path: Icon, label: &'static str, id: &'static str, on: impl Fn() -> bool + 'static, open: Option<Rc<dyn Fn() -> bool>>, press: impl Fn() + 'static) -> View {
    let b = button();
    let b = match open {
        Some(open) => b.has_popup(true).expanded(move || Some(open())),
        None => b,
    };
    ibtn(path, label, id).size(BtnSize::Regular).on(on).no_tip().build(b, Rc::new(press))
}

/// A toggle of the status bar and the dock footers: no ground while on, only
/// the icon turns accent (off it is muted); a ground shows on hover only.
pub(crate) fn bar_btn(path: Icon, label: impl IntoReactive<SharedString>, id: &'static str, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    bar_btn_with(path, label, id, on, None, press)
}

/// [`bar_btn`] of a button that opens a popup: see [`icon_btn_popup`].
#[allow(dead_code)] // kit API
pub(crate) fn bar_btn_popup(path: Icon, label: impl IntoReactive<SharedString>, id: &'static str, on: impl Fn() -> bool + 'static, open: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    bar_btn_with(path, label, id, on, Some(Rc::new(open)), press)
}

fn bar_btn_with(path: Icon, label: impl IntoReactive<SharedString>, id: &'static str, on: impl Fn() -> bool + 'static, open: Option<Rc<dyn Fn() -> bool>>, press: impl Fn() + 'static) -> View {
    let on = Rc::new(on);
    let (on_sel, on_fg) = (on.clone(), on);
    // `label` is a reactive text here, so it goes through `ComponentBuilder`'s setter.
    let b = ComponentBuilder::accessibility_label(
        button()
            .size_full()
            .flex_row()
            .items_center()
            .justify_center()
            .rounded_md()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .selected(move || on_sel()),
        label,
    )
    .test_id(id);
    let b = match open {
        Some(open) => b.has_popup(true).expanded(move || Some(open())),
        None => b,
    };
    view()
        .w(px(size::BTN))
        .h(px(size::BTN))
        .flex_row()
        .rounded_md()
        .hover_bg()
        .child(b.on_press(press).child(icon(path, size::ICON).text_color(move || if on_fg() { theme().primary } else { theme().muted_foreground })))
}

// ----- buttons --------------------------------------------------------------

/// The HOVER ground under the pointer, on anything that can be pressed.
pub(crate) trait HoverBg: Interactive {
    fn hover_bg(self) -> Self {
        self.hover(|s| s.bg(colors::fg_over(alpha::HOVER_OVERLAY)))
    }
}

impl<T: Interactive> HoverBg for T {}

/// The softer ground under the pointer, for the rows of a dense list.
pub(crate) trait HoverSoft: Interactive {
    fn hover_soft(self) -> Self {
        self.hover(|s| s.bg(colors::fg_over(alpha::SOFT_HOVER_OVERLAY)))
    }
}

impl<T: Interactive> HoverSoft for T {}

/// A row that may be selected, under the pointer: the selected ground one step
/// darker when it is (a selection keeps its tint), else HOVER.
pub(crate) fn row_hover_ground(selected: bool, selected_ground: impl Into<AdaptiveColor>) -> AdaptiveColor {
    if selected { colors::hovered(selected_ground.into()) } else { theme().accent }
}

/// The hover ground of a row that may be `on` (selected, painted `selected_ground`):
/// use it in place of `hover_bg()` on such a row, or the pointer turns the selection gray.
pub(crate) trait HoverRow: Interactive {
    fn hover_row(self, on: bool, selected_ground: impl Into<AdaptiveColor>) -> Self {
        let selected_ground = selected_ground.into();
        self.hover(move |s| s.bg(row_hover_ground(on, selected_ground)))
    }
}

impl<T: Interactive> HoverRow for T {}

/// The stronger ground under the pointer, for a button inside a row or tab
/// that already shows HOVER (`colors::hover_in_hover`).
pub(crate) trait HoverInHoverBg: Interactive {
    fn hover_in_hover_bg(self) -> Self {
        self.hover(|s| s.bg(colors::hover_in_hover()))
    }
}

impl<T: Interactive> HoverInHoverBg for T {}

/// Something to press: the pointer cursor, and the HOVER ground under it.
pub(crate) fn pressable() -> View {
    view().cursor_pointer().hover_bg()
}

/// What a row made of [`row_btn`] / [`pressable`] says to screen readers beside its label.
pub(crate) trait Says: Sized {
    /// It is the one chosen in its list while `on`.
    fn says_selected(self, on: impl Fn() -> bool + 'static) -> Self;
    /// A press opens a menu. The OS does not tell when it closes, so not whether it is open.
    fn says_popup(self) -> Self;
}

impl Says for View {
    fn says_selected(self, on: impl Fn() -> bool + 'static) -> Self {
        self.accessibility_state(move || AccessibilityState { selected: on(), ..AccessibilityState::default() })
    }
    fn says_popup(self) -> Self {
        self.accessibility_state(AccessibilityState { has_popup: true, ..AccessibilityState::default() })
    }
}

/// The trigger of a disclosure (the head row that folds and unfolds a section kept in an nsh-base `Collapsible`):
/// a button that says to screen readers whether its section is expanded or collapsed.
pub(crate) fn disclosure_trigger(head: View, open: impl Fn() -> bool + 'static) -> View {
    head.role(AccessibilityRole::Button).accessibility_state(move || AccessibilityState { expanded: Some(open()), ..AccessibilityState::default() })
}

/// The open items of an nsh-base `Accordion` (several at once) as it takes them, from the app's list of keys.
pub(crate) fn accordion_value(open: Signal<Vec<String>>) -> Memo<Vec<SharedString>> {
    computed(move || open.with(|o| o.iter().map(|k| SharedString::from(k.clone())).collect()))
}

/// The app's list of keys from the open items an `Accordion` reports.
pub(crate) fn accordion_keys(next: &[SharedString]) -> Vec<String> {
    next.iter().map(|k| k.to_string()).collect()
}

/// What is drawn inside a button nsh-base makes itself (a `NumberInput` step, a `Menu` trigger): `w`×`h`, its icon in
/// the middle; the caller sets the corners. Not a button of its own: those are `ibtn` and `btn`.
pub(crate) fn btn_face(w: f32, h: f32) -> View {
    pressable().w(px(w)).h(px(h)).items_center().justify_center()
}

/// A row to press (a menu item, a list row): its children side by side, centered across.
pub(crate) fn row_btn() -> View {
    pressable().flex_row().items_center()
}

/// A small inline accent text button ("↑ More above", "+ Add lines").
pub(crate) fn text_btn(label: impl IntoReactive<SharedString>, id: impl AsRef<str>, press: impl Fn() + 'static) -> View {
    text_btn_with(label, id, None, press)
}

/// [`text_btn`] of a button that opens a popup: see [`icon_btn_popup`].
#[allow(dead_code)] // kit API
pub(crate) fn text_btn_popup(label: impl IntoReactive<SharedString>, id: impl AsRef<str>, open: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    text_btn_with(label, id, Some(Rc::new(open)), press)
}

fn text_btn_with(label: impl IntoReactive<SharedString>, id: impl AsRef<str>, open: Option<Rc<dyn Fn() -> bool>>, press: impl Fn() + 'static) -> View {
    let b = button()
        .flex_row()
        .items_center()
        .px_1p5()
        .py(px(1.0))
        .rounded_md()
        .cursor_pointer()
        .focus_visible(|s| s.bg(theme().accent))
        .test_id(id.as_ref());
    let b = match open {
        Some(open) => b.has_popup(true).expanded(move || Some(open())),
        None => b,
    };
    pressable().flex_row().rounded_md().child(b.on_press(press).child(ui(label).text_xs().text_color(theme().primary)))
}

/// A button of the status-bar note (Undo, or the note's action): the box of [`text_btn`], but `content` is its own
/// (the semibold label, the shortcut). `held(true / false)` tells the note the keyboard focus came to the button or
/// left it, so the note does not hide under it (WCAG 2.2.1).
pub(crate) fn note_btn(id: impl AsRef<str>, held: impl Fn(bool) + Clone + 'static, press: impl Fn() + 'static, content: impl IntoElement) -> View {
    let (on, off) = (held.clone(), held);
    // `Button` has no focus events: the wrapper tells the note the focus came and went.
    pressable().flex_none().flex_row().rounded_md().on_focus(move || on(true)).on_blur(move || off(false)).child(
        button()
            .flex_row()
            .gap_1p5()
            .items_center()
            .px_1p5()
            .py(px(1.0))
            .rounded_md()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .test_id(id.as_ref())
            .on_press(press)
            .child(content),
    )
}

/// What a [`Btn`] says: the main action, another one, one that destroys, or an accent one (accent text and
/// border on the ground).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum BtnTone {
    Primary,
    Secondary,
    Danger,
    Accent,
}

/// The height of a button: `BTN_XS`, `BTN_SM`, `BTN`, `ROW_H`, `SMALL_BAR_H`.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum BtnSize {
    Xs,
    Small,
    Regular,
    Row,
    Bar,
}

impl BtnSize {
    fn height(self) -> f32 {
        match self {
            BtnSize::Xs => size::BTN_XS,
            BtnSize::Small => size::BTN_SM,
            BtnSize::Regular => size::BTN,
            BtnSize::Row => size::ROW_H,
            BtnSize::Bar => size::SMALL_BAR_H,
        }
    }
}

/// A text button: its settings, until [`Btn::on_press`] or [`Btn::face`] builds it.
pub(crate) struct Btn {
    label: Reactive<SharedString>,
    id: String,
    tone: BtnTone,
    size: BtnSize,
    enabled: Option<Rc<dyn Fn() -> bool>>,
    icon: Option<Icon>,
    key: Option<&'static str>,
    width: Option<f32>,
    min_w: Option<f32>,
    tip: Option<SharedString>,
    name: Option<SharedString>,
    focus: bool,
}

/// A text button, Secondary and Regular until told otherwise.
pub(crate) fn btn(label: impl IntoReactive<SharedString>, id: impl AsRef<str>) -> Btn {
    Btn {
        label: label.into_reactive(),
        id: id.as_ref().to_string(),
        tone: BtnTone::Secondary,
        size: BtnSize::Regular,
        enabled: None,
        icon: None,
        key: None,
        width: None,
        min_w: None,
        tip: None,
        name: None,
        focus: true,
    }
}

/// The colors of a [`Btn`]: ground, edge, text, and the ground and edge under the pointer.
struct BtnPaint {
    bg: AdaptiveColor,
    border: AdaptiveColor,
    fg: AdaptiveColor,
    hover_bg: AdaptiveColor,
    hover_border: AdaptiveColor,
}

impl Btn {
    pub(crate) fn primary(self, primary: bool) -> Self {
        self.tone(if primary { BtnTone::Primary } else { BtnTone::Secondary })
    }

    pub(crate) fn tone(mut self, tone: BtnTone) -> Self {
        self.tone = tone;
        self
    }

    pub(crate) fn size(mut self, size: BtnSize) -> Self {
        self.size = size;
        self
    }

    /// While `enabled` is false: dimmed, no press, and screen readers hear it.
    pub(crate) fn enabled(mut self, enabled: impl Fn() -> bool + 'static) -> Self {
        self.enabled = Some(Rc::new(enabled));
        self
    }

    /// An icon before the label.
    pub(crate) fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A key hint after the label ("⏎").
    pub(crate) fn key(mut self, key: &'static str) -> Self {
        self.key = Some(key);
        self
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub(crate) fn min_w(mut self, min_w: f32) -> Self {
        self.min_w = Some(min_w);
        self
    }

    pub(crate) fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }

    /// What screen readers say, when the label is not enough.
    pub(crate) fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// A press leaves the keyboard focus where it is, and Tab skips it.
    pub(crate) fn no_focus(mut self) -> Self {
        self.focus = false;
        self
    }

    pub(crate) fn on_press(self, press: impl Fn() + 'static) -> View {
        self.build(button(), Rc::new(press))
    }

    /// The look with no press of its own: the trigger given to a `Menu`, which adds the press.
    pub(crate) fn face(mut self) -> View {
        let paint = self.paint();
        let hover_bg = paint.hover_bg;
        let mut v = self
            .outer(&paint)
            .items_center()
            .justify_center()
            .gap_1p5()
            .role(AccessibilityRole::Button)
            .focus_visible(move |s| s.bg(hover_bg))
            .test_id(&self.id);
        v = match self.size {
            BtnSize::Xs => v.px_1p5(),
            BtnSize::Small => v.px_2(),
            BtnSize::Regular => v.px_2p5(),
            BtnSize::Row | BtnSize::Bar => v.px_3(),
        };
        v = match self.enabled.clone() {
            Some(on) => v.cursor(move || if on() { Cursor::Pointer } else { Cursor::Default }),
            None => v.cursor_pointer(),
        };
        if let Some(name) = self.name.take() {
            v = v.label(name);
        }
        if !self.focus {
            v = v.focusable(false);
        }
        if let Some(path) = self.icon {
            v = v.child(icon(path, size::ICON_SM).text_color(paint.fg));
        }
        v = v.child(ui(self.label).text_color(paint.fg).font_weight(FontWeight::MEDIUM));
        if let Some(key) = self.key {
            v = v.child(ui(key).text_color(paint.fg));
        }
        v
    }

    fn paint(&self) -> BtnPaint {
        let regular = self.size == BtnSize::Regular;
        match self.tone {
            BtnTone::Primary => BtnPaint {
                bg: theme().primary,
                border: theme().primary,
                fg: theme().background,
                hover_bg: theme().primary_hover(),
                hover_border: if regular { theme().primary_hover() } else { theme().primary },
            },
            BtnTone::Secondary => {
                let border = if regular { theme().input } else { theme().border };
                BtnPaint {
                    bg: theme().background,
                    border,
                    fg: if regular { theme().foreground } else { theme().fg_2() },
                    hover_bg: theme().accent,
                    hover_border: border,
                }
            }
            BtnTone::Danger => BtnPaint {
                bg: theme().destructive,
                border: theme().destructive,
                fg: theme().background,
                hover_bg: colors::hovered(theme().destructive),
                hover_border: theme().destructive,
            },
            BtnTone::Accent => BtnPaint {
                bg: theme().background,
                border: theme().primary_border(),
                fg: theme().primary,
                hover_bg: theme().accent,
                hover_border: theme().primary_border(),
            },
        }
    }

    /// The box that keeps the look: size, ground, edge, hover, the tooltip and the dimmed state.
    fn outer(&self, paint: &BtnPaint) -> View {
        let (bg, border, hover_bg, hover_border) = (paint.bg, paint.border, paint.hover_bg, paint.hover_border);
        let mut v = view()
            .h(px(self.size.height()))
            .flex_none()
            .flex_row()
            .rounded_md()
            .border_1()
            .border_color(border)
            .bg(bg)
            .hover(move |s| s.bg(hover_bg).border_color(hover_border));
        if let Some(width) = self.width {
            v = v.w(px(width));
        }
        if let Some(min_w) = self.min_w {
            v = v.min_w(px(min_w));
        }
        if let Some(t) = self.tip.clone() {
            v = v.tooltip(crate::kit::overlay::tip(t));
        }
        if let Some(on) = self.enabled.clone() {
            // `disabled:` comes after `hover:`, so a button that is off does not light up.
            v = v.disabled(move || !on()).disabled_style(move |s| s.bg(bg).border_color(border).opacity(alpha::DISABLED));
        }
        v
    }

    /// The box, filled by the nsh-base `Button` `b`, which owns the press, the focus and the state screen readers hear.
    fn build(self, b: ButtonElement, press: Rc<dyn Fn()>) -> View {
        let paint = self.paint();
        let v = self.outer(&paint);
        let hover_bg = paint.hover_bg;
        let mut b = b
            .flex_grow(1.0)
            .flex_row()
            .items_center()
            .justify_center()
            .gap_1p5()
            .rounded_md()
            .focus_visible(move |s| s.bg(hover_bg))
            .test_id(&self.id)
            .on_press(move || press());
        b = match self.size {
            BtnSize::Xs => b.px_1p5(),
            BtnSize::Small => b.px_2(),
            BtnSize::Regular => b.px_2p5(),
            BtnSize::Row | BtnSize::Bar => b.px_3(),
        };
        b = match self.enabled {
            Some(on) => {
                let off = on.clone();
                b.disabled(move || !off()).cursor(move || if on() { Cursor::Pointer } else { Cursor::Default })
            }
            None => b.cursor_pointer(),
        };
        if let Some(name) = self.name {
            b = ComponentBuilder::accessibility_label(b, name);
        }
        if !self.focus {
            b = b.focusable(false);
        }
        if let Some(path) = self.icon {
            b = b.child(icon(path, size::ICON_SM).text_color(paint.fg));
        }
        b = b.child(ui(self.label).text_color(paint.fg).font_weight(FontWeight::MEDIUM));
        if let Some(key) = self.key {
            b = b.child(ui(key).text_color(paint.fg));
        }
        v.child(b)
    }
}

/// A 24 pt primary or secondary action button with an enabled flag: both
/// variants carry `.border_1()` so primary, secondary, hover and disabled states
/// share the exact same outer box and never shift by 2 pt.
pub(crate) fn action_btn_state(
    label: impl Into<SharedString>,
    id: impl AsRef<str>,
    primary: bool,
    enabled: bool,
    press: impl Fn() + 'static,
) -> View {
    btn(label.into(), id).primary(primary).enabled(move || enabled).build(button(), Rc::new(press))
}

/// Enabled 24 pt primary (`primary == true`) or secondary (`false`) action button.
pub(crate) fn action_btn(
    label: impl Into<SharedString>,
    id: impl AsRef<str>,
    primary: bool,
    press: impl Fn() + 'static,
) -> View {
    action_btn_state(label, id, primary, true, press)
}

// ----- small look-alike buttons (cleanup ticket 04) ----------------------------

/// A small square icon button inside a row or tab (the dock's pin / more / close, a tab's ×): `box_px` square,
/// `rounded_md`, the stronger hover ground (it shows over the row's own HOVER). The nsh-base `Button` fills it
/// and owns the press, the keyboard focus and the label screen readers hear. A tooltip is added by the caller.
pub(crate) fn small_icon_btn(path: Icon, box_px: f32, icon_px: f32, color: impl Into<AdaptiveColor>, label: &'static str, id: impl AsRef<str>, press: impl Fn() + 'static) -> View {
    let mut b = ibtn(path, label, id).glyph(icon_px).color(color).in_row().no_tip();
    b.box_px = box_px;
    b.on_press(press)
}

/// [`text_btn`] with the text in `color` (Save primary, Cancel muted, Delete destructive) and `py_0p5()`, the
/// box of the Log Formats page's buttons.
pub(crate) fn text_btn_in(label: &'static str, id: impl AsRef<str>, color: impl Into<AdaptiveColor>, press: impl Fn() + 'static) -> View {
    pressable().flex_row().rounded_md().child(
        button()
            .flex_row()
            .items_center()
            .px_1p5()
            .py_0p5()
            .rounded_md()
            .cursor_pointer()
            .focus_visible(|s| s.bg(theme().accent))
            .test_id(id.as_ref())
            .on_press(press)
            .child(ui(label).text_xs().text_color(color.into())),
    )
}

/// A small text button in the accent color.
pub(crate) fn accent_link(label: impl IntoReactive<SharedString>, id: String, press: impl Fn() + 'static) -> View {
    row_btn()
        .h(px(size::BTN_SM))
        .gap_1()
        .px_1p5()
        .rounded_md()
        .test_id(&id)
        .on_press(press)
        .child(ui(label).text_xs().text_color(theme().primary))
}

// ----- icon buttons ----------------------------------------------------------

/// An icon button: its settings, until [`IconBtn::on_press`] or [`IconBtn::on_press_at`] builds it.
pub(crate) struct IconBtn {
    path: Icon,
    label: SharedString,
    id: String,
    box_px: f32,
    glyph: Option<f32>,
    color: Option<AdaptiveColor>,
    on: Option<Rc<dyn Fn() -> bool>>,
    enabled: Option<Rc<dyn Fn() -> bool>>,
    popup: Option<Rc<dyn Fn() -> bool>>,
    in_row: bool,
    round: bool,
    tip: bool,
    word: Option<Reactive<SharedString>>,
    dots: bool,
    edge: bool,
    focus: bool,
    expanded: Option<Rc<dyn Fn() -> bool>>,
    held: Option<crate::kit::row_focus::Held>,
    name: Option<Reactive<SharedString>>,
}

/// An icon button, `BTN_SM` square, with `label` as its name and tooltip.
pub(crate) fn ibtn(icon: Icon, label: impl Into<SharedString>, id: impl AsRef<str>) -> IconBtn {
    IconBtn {
        path: icon,
        label: label.into(),
        id: id.as_ref().to_string(),
        box_px: BtnSize::Small.height(),
        glyph: None,
        color: None,
        on: None,
        enabled: None,
        popup: None,
        in_row: false,
        round: false,
        tip: true,
        word: None,
        dots: false,
        edge: false,
        focus: true,
        expanded: None,
        held: None,
        name: None,
    }
}

/// The ⋯ button of a row or a bar: more of what can be done.
pub(crate) fn more_btn(label: impl Into<SharedString>, id: impl AsRef<str>) -> IconBtn {
    let mut b = ibtn(nsh_icon_lucide::Lucide::Ellipsis, label, id).no_tip().glyph(size::ICON).color(theme().fg_2());
    b.dots = true;
    b
}

/// The chevron that folds and unfolds a row's part, on its own small box; it turns, and screen readers hear which, by
/// `open`. The button stays as it turns, and keeps the keyboard focus.
pub(crate) fn chevron_btn(open: impl Fn() -> bool + 'static, label: impl Into<SharedString>, id: impl AsRef<str>) -> IconBtn {
    let mut b = ibtn(nsh_icon_lucide::Lucide::ChevronRight, label, id).no_tip().square(size::ICON_LG).glyph(size::ICON_XS);
    b.expanded = Some(Rc::new(open));
    b
}

impl IconBtn {
    pub(crate) fn size(mut self, size: BtnSize) -> Self {
        self.box_px = size.height();
        self
    }

    /// A box of its own size, inside a chip or a dense row.
    pub(crate) fn square(mut self, side: f32) -> Self {
        self.box_px = side;
        self
    }

    /// With an edge, on the page's ground: beside fields and text buttons.
    pub(crate) fn edge(mut self) -> Self {
        self.edge = true;
        self
    }

    /// What screen readers say when it follows a signal, in place of the label.
    pub(crate) fn name(mut self, name: impl IntoReactive<SharedString>) -> Self {
        self.name = Some(name.into_reactive());
        self
    }

    /// A press leaves the keyboard focus where it is, and Tab skips it.
    pub(crate) fn no_focus(mut self) -> Self {
        self.focus = false;
        self
    }

    /// The focus target of row `key`: when the row leaves, focus goes to a neighbor.
    pub(crate) fn row_focus<K: Clone + Eq + std::hash::Hash + 'static>(mut self, rf: &crate::kit::row_focus::RowFocus<K>, key: &K) -> Self {
        self.held = Some(rf.hold(key));
        self
    }

    /// The icon's size: else `ICON`, and `ICON_SM` in a button under `BTN`.
    pub(crate) fn glyph(mut self, glyph: f32) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// The icon's color: else muted.
    pub(crate) fn color(mut self, color: impl Into<AdaptiveColor>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// A toggle: accent on soft accent ground while `on`, and screen readers hear `selected`.
    pub(crate) fn on(mut self, on: impl Fn() -> bool + 'static) -> Self {
        self.on = Some(Rc::new(on));
        self
    }

    /// While `enabled` is false: dimmed, no press, and screen readers hear it.
    pub(crate) fn enabled(mut self, enabled: impl Fn() -> bool + 'static) -> Self {
        self.enabled = Some(Rc::new(enabled));
        self
    }

    /// It opens a popup: screen readers hear "has popup" and, by `open`, expanded or collapsed.
    pub(crate) fn popup(mut self, open: impl Fn() -> bool + 'static) -> Self {
        self.popup = Some(Rc::new(open));
        self
    }

    /// Inside a row or field: the stronger hover, which shows over the row's own.
    pub(crate) fn in_row(mut self) -> Self {
        self.in_row = true;
        self
    }

    pub(crate) fn round(mut self) -> Self {
        self.round = true;
        self
    }

    pub(crate) fn no_tip(mut self) -> Self {
        self.tip = false;
        self
    }

    /// Text after the icon.
    pub(crate) fn word(mut self, word: impl IntoReactive<SharedString>) -> Self {
        self.word = Some(word.into_reactive());
        self
    }

    pub(crate) fn on_press(self, press: impl Fn() + 'static) -> View {
        self.build(button(), Rc::new(press))
    }

    /// [`IconBtn::on_press`] with the pointer's page position, to place a menu; from the keyboard, the button's
    /// bottom left corner.
    pub(crate) fn on_press_at(self, press: impl Fn(Point<Points>) + 'static) -> View {
        // `Button`'s press carries no position: the box hears the mouse released, which comes before the press.
        let at = Rc::new(Cell::new(None::<Point<Points>>));
        let released = at.clone();
        let (press, me) = (Rc::new(press), element_ref());
        let anchor = me.clone();
        self.build(
            button(),
            Rc::new(move || match at.take() {
                Some(at) => press(at),
                None => {
                    let (press, anchor) = (press.clone(), anchor.clone());
                    spawn(async move {
                        if let Some(m) = anchor.measure().await {
                            press(point(m.page.x, m.page.y + m.frame.size.height));
                        }
                    });
                }
            }),
        )
        .element_ref(&me)
        .on_mouse_up(move |e: &MouseEvent| released.set(Some(e.page_position)))
    }

    /// The box keeps the look (size, ground, hover); the nsh-base `Button` `b` fills it and owns the press,
    /// the keyboard focus and the state screen readers hear.
    fn build(self, b: ButtonElement, press: Rc<dyn Fn()>) -> View {
        let glyph = self.glyph.unwrap_or(if self.box_px < size::BTN { size::ICON_SM } else { size::ICON });
        let color = self.color.unwrap_or(theme().muted_foreground);
        let mut v = view().h(px(self.box_px)).flex_none().flex_row();
        let mut b = b
            .flex_row()
            .items_center()
            .justify_center()
            .focus_visible(|s| s.bg(theme().accent))
            .test_id(&self.id)
            .on_press(move || press());
        if self.round {
            v = v.rounded_full();
            b = b.rounded_full();
        } else {
            v = v.rounded_md();
            b = b.rounded_md();
        }
        v = if self.in_row { v.hover_in_hover_bg() } else { v.hover_bg() };
        b = match self.word {
            Some(_) => b.flex_grow(1.0).px_1p5().gap_1(),
            None => b.size_full(),
        };
        if self.word.is_none() {
            v = v.w(px(self.box_px));
        }
        b = match self.enabled {
            Some(on) => {
                let (off_box, off) = (on.clone(), on.clone());
                v = v.disabled(move || !off_box()).disabled_style(|s| s.opacity(alpha::DISABLED));
                b.disabled(move || !off()).cursor(move || if on() { Cursor::Pointer } else { Cursor::Default })
            }
            None => b.cursor_pointer(),
        };
        if let Some(open) = self.popup {
            b = b.has_popup(true).expanded(move || Some(open()));
        }
        let turns = self.expanded.clone();
        if let Some(open) = self.expanded {
            b = b.expanded(move || Some(open()));
        }
        if !self.focus {
            b = b.focusable(false);
        }
        if self.edge {
            v = v.border_1().border_color(theme().border).bg(theme().background);
        }
        if let Some(held) = self.held {
            // `Button` has no focus events: the box hears them.
            b = b.element_ref(&held.target);
            v = v.on_focus(held.on_focus).on_blur(held.on_blur);
        }
        if self.tip {
            v = v.tooltip(crate::kit::overlay::tip(self.label.clone()));
        }
        b = match self.name {
            Some(name) => ComponentBuilder::accessibility_label(b, name),
            None => ComponentBuilder::accessibility_label(b, self.label),
        };
        b = match self.on {
            Some(on) => {
                let (on_bg, on_sel) = (on.clone(), on.clone());
                v = v.bg(move || soft_ground(on_bg()));
                b.selected(move || on_sel()).child(icon(self.path, glyph).text_color(move || if on() { theme().primary } else { color }))
            }
            None if turns.is_some() => b.child(dynamic(move || {
                let open = turns.as_ref().is_some_and(|open| open());
                icon(if open { nsh_icon_lucide::Lucide::ChevronDown } else { nsh_icon_lucide::Lucide::ChevronRight }, glyph).text_color(color)
            })),
            None if self.dots => b.child(more_dots(glyph).text_color(color)),
            None => b.child(icon(self.path, glyph).text_color(color)),
        };
        if let Some(word) = self.word {
            b = b.child(ui(word).text_color(theme().fg_2()));
        }
        v.child(b)
    }
}

/// A toggle whose mark is mono text (".*", "Aa"), in a field: accent on soft accent ground while `on`.
pub(crate) fn mark_btn(mark: &'static str, label: impl Into<SharedString>, id: impl AsRef<str>, on: impl Fn() -> bool + 'static, press: impl Fn() + 'static) -> View {
    let on = Rc::new(on);
    let (on_bg, on_sel, on_fg) = (on.clone(), on.clone(), on);
    let b = button()
        .size_full()
        .flex_row()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .focus_visible(|s| s.bg(theme().accent))
        .selected(move || on_sel())
        .test_id(id.as_ref())
        .on_press(press);
    view()
        .w(px(size::BTN_SM))
        .h(px(size::BTN_SM))
        .flex_none()
        .flex_row()
        .rounded_md()
        .bg(move || soft_ground(on_bg()))
        .child(ComponentBuilder::accessibility_label(b, label.into()).child(
            mono(mark).font_weight(FontWeight::SEMIBOLD).text_color(move || if on_fg() { theme().primary } else { theme().muted_foreground }),
        ))
}
