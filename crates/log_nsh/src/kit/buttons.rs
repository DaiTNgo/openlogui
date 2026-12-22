//! The one button, [`Btn`], on nsh-base `Button` / `Toggle`: its presets ([`btn`], [`ibtn`], [`link_btn`],
//! [`more_btn`], [`chevron_btn`], [`remove_btn`], [`dock_btn`]), the note button and the hover grounds.

use nsh_base::{button, theme, toggle};
use nsh_core::element::ComponentBuilder;
use nsh_core::{AccessibilityState, Checked};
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
use crate::kit::row_focus::{Held, RowFocus};
use crate::kit::soft_ground;
use crate::kit::ui;
use crate::size;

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

/// A button of the status-bar note (Undo, or the note's action): the box of a small link, but `content` is its own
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

// ----- the button -------------------------------------------------------------

/// How much a [`Btn`] stands out: filled, on the page's ground with an edge, nothing until the pointer is
/// over it, or nothing even while checked.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Appearance {
    Primary,
    Secondary,
    Subtle,
    Transparent,
}

/// `Circular`: round ends, or a round icon button.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Shape {
    Rounded,
    Circular,
}

/// What a [`Btn`] says, not a color.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum BtnTone {
    Neutral,
    Accent,
    Danger,
}

/// The height of a button: `BTN_XS`, `BTN_SM`, `BTN`, `ROW_H`, `SMALL_BAR_H`.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum BtnSize {
    Xs,
    Small,
    Medium,
    Row,
    Bar,
}

impl BtnSize {
    fn height(self) -> f32 {
        match self {
            BtnSize::Xs => size::BTN_XS,
            BtnSize::Small => size::BTN_SM,
            BtnSize::Medium => size::BTN,
            BtnSize::Row => size::ROW_H,
            BtnSize::Bar => size::SMALL_BAR_H,
        }
    }
}

/// Which side of the label an icon stands on.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum IconPosition {
    Before,
    After,
}

type Flag = Rc<dyn Fn() -> bool>;

fn flag(value: impl IntoReactive<bool>) -> Flag {
    match value.into_reactive() {
        Reactive::Static(v) => Rc::new(move || v),
        Reactive::Bound(f) => f,
    }
}

/// A button: its settings, until [`Btn::on_press`], [`Btn::on_press_at`] or [`Btn::face`] builds it.
pub(crate) struct Btn {
    /// None: an icon alone.
    label: Option<Reactive<SharedString>>,
    /// The name an icon button was made with: its tooltip and what screen readers say.
    title: Option<SharedString>,
    id: String,
    appearance: Appearance,
    tone: Option<BtnTone>,
    size: BtnSize,
    shape: Shape,
    icon: Option<Icon>,
    icon_position: IconPosition,
    flush: bool,
    icon_size: Option<f32>,
    icon_color: Option<AdaptiveColor>,
    box_size: Option<f32>,
    width: Option<f32>,
    min_w: Option<f32>,
    disabled: Option<Flag>,
    checked: Option<Flag>,
    popup: Option<Flag>,
    expanded: Option<Flag>,
    key: Option<SharedString>,
    mono: bool,
    name: Option<Reactive<SharedString>>,
    tip: Option<SharedString>,
    no_tip: bool,
    in_row: bool,
    focus: bool,
    held: Option<Held>,
    /// ⋯ in place of the icon.
    dots: bool,
    /// The icon is the chevron that turns with `expanded`.
    turns: bool,
}

fn new_btn(label: Option<Reactive<SharedString>>, id: impl AsRef<str>, appearance: Appearance, size: BtnSize) -> Btn {
    Btn {
        label,
        title: None,
        id: id.as_ref().to_string(),
        appearance,
        tone: None,
        size,
        shape: Shape::Rounded,
        icon: None,
        icon_position: IconPosition::Before,
        flush: false,
        icon_size: None,
        icon_color: None,
        box_size: None,
        width: None,
        min_w: None,
        disabled: None,
        checked: None,
        popup: None,
        expanded: None,
        key: None,
        mono: false,
        name: None,
        tip: None,
        no_tip: false,
        in_row: false,
        focus: true,
        held: None,
        dots: false,
        turns: false,
    }
}

/// A text button, `Secondary` and `Row` (the height of a form's row) until told otherwise; a toolbar says `Medium`.
pub(crate) fn btn(label: impl IntoReactive<SharedString>, id: impl AsRef<str>) -> Btn {
    new_btn(Some(label.into_reactive()), id, Appearance::Secondary, BtnSize::Row)
}

/// An icon alone, `Subtle` and `Small`; `name` is its tooltip and what screen readers say.
pub(crate) fn ibtn(icon: Icon, name: impl Into<SharedString>, id: impl AsRef<str>) -> Btn {
    let mut b = new_btn(None, id, Appearance::Subtle, BtnSize::Small);
    b.icon = Some(icon);
    b.title = Some(name.into());
    b
}

/// A small text link: accent text with no ground until the pointer is over it.
pub(crate) fn link_btn(label: impl IntoReactive<SharedString>, id: impl AsRef<str>) -> Btn {
    btn(label, id).appearance(Appearance::Subtle).tone(BtnTone::Accent).size(BtnSize::Small)
}

/// The ⋯ button of a row or a bar: more of what can be done.
pub(crate) fn more_btn(label: impl Into<SharedString>, id: impl AsRef<str>) -> Btn {
    let mut b = ibtn(nsh_icon_lucide::Lucide::Ellipsis, label, id).no_tip().icon_size(size::ICON).icon_color(theme().fg_2());
    b.dots = true;
    b
}

/// The chevron that folds and unfolds a row's part, on its own small box; it turns, and screen readers hear which, by
/// `open`. The button stays as it turns, and keeps the keyboard focus.
pub(crate) fn chevron_btn(open: impl Fn() -> bool + 'static, label: impl Into<SharedString>, id: impl AsRef<str>) -> Btn {
    let mut b = ibtn(nsh_icon_lucide::Lucide::ChevronRight, label, id).no_tip().box_size(size::ICON_LG).icon_size(size::ICON_XS).expanded(open);
    b.turns = true;
    b
}

/// The × of a row: takes it out of its list.
pub(crate) fn remove_btn(name: impl Into<SharedString>, id: impl AsRef<str>) -> Btn {
    ibtn(nsh_icon_lucide::Lucide::X, name, id).size(BtnSize::Xs).icon_size(size::ICON_XS).no_tip()
}

/// A toggle of the status bar or of a dock's head: only its icon takes the accent while `on`.
pub(crate) fn dock_btn(icon: Icon, name: impl Into<SharedString>, id: impl AsRef<str>, on: impl IntoReactive<bool>) -> Btn {
    ibtn(icon, name, id).size(BtnSize::Medium).appearance(Appearance::Transparent).checked(on).no_tip()
}

/// The colors of a [`Btn`] at rest and under the pointer; `on_*` while checked.
pub(crate) struct BtnPaint {
    pub(crate) bg: AdaptiveColor,
    pub(crate) edge: Option<AdaptiveColor>,
    pub(crate) fg: AdaptiveColor,
    icon: AdaptiveColor,
    hover_bg: AdaptiveColor,
    hover_edge: AdaptiveColor,
    pub(crate) on_bg: AdaptiveColor,
    pub(crate) on_edge: AdaptiveColor,
    pub(crate) on_fg: AdaptiveColor,
}

/// The paint of a `Secondary` button that is on or off, for a control drawn like one (`Circular` segments).
pub(crate) fn pill_paint() -> BtnPaint {
    btn("", "").checked(false).paint()
}

impl Btn {
    pub(crate) fn appearance(mut self, appearance: Appearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Short for [`Btn::appearance`]: `Primary` or `Secondary`.
    pub(crate) fn primary(self, primary: bool) -> Self {
        self.appearance(if primary { Appearance::Primary } else { Appearance::Secondary })
    }

    pub(crate) fn tone(mut self, tone: BtnTone) -> Self {
        self.tone = Some(tone);
        self
    }

    pub(crate) fn size(mut self, size: BtnSize) -> Self {
        self.size = size;
        self.box_size = None;
        self
    }

    pub(crate) fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    /// An icon beside the label, before it unless [`Btn::icon_position`] says after.
    pub(crate) fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub(crate) fn icon_position(mut self, position: IconPosition) -> Self {
        self.icon_position = position;
        self
    }

    /// No side padding: a link in a line of text.
    pub(crate) fn flush(mut self) -> Self {
        self.flush = true;
        self
    }

    /// While true: dimmed, no press, and screen readers hear it.
    pub(crate) fn disabled(mut self, disabled: impl IntoReactive<bool>) -> Self {
        self.disabled = Some(flag(disabled));
        self
    }

    /// Makes it a toggle: painted while true, and screen readers hear `pressed`.
    pub(crate) fn checked(mut self, checked: impl IntoReactive<bool>) -> Self {
        self.checked = Some(flag(checked));
        self
    }

    /// It opens a popup: screen readers hear "has popup" and, by `open`, expanded or collapsed. While open it keeps
    /// the ground of the hover.
    pub(crate) fn popup(mut self, open: impl Fn() -> bool + 'static) -> Self {
        self.popup = Some(Rc::new(open));
        self
    }

    /// It folds a part in place, with no popup.
    pub(crate) fn expanded(mut self, expanded: impl IntoReactive<bool>) -> Self {
        self.expanded = Some(flag(expanded));
        self
    }

    pub(crate) fn icon_size(mut self, icon_size: f32) -> Self {
        self.icon_size = Some(icon_size);
        self
    }

    pub(crate) fn icon_color(mut self, color: impl Into<AdaptiveColor>) -> Self {
        self.icon_color = Some(color.into());
        self
    }

    /// A square of its own side, inside a chip or a dense row.
    pub(crate) fn box_size(mut self, side: f32) -> Self {
        self.box_size = Some(side);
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

    /// A key hint after the label ("⏎").
    pub(crate) fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// The label in the data font (".*").
    pub(crate) fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    /// What screen readers say, when the label is not enough.
    pub(crate) fn name(mut self, name: impl IntoReactive<SharedString>) -> Self {
        self.name = Some(name.into_reactive());
        self
    }

    pub(crate) fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }

    pub(crate) fn no_tip(mut self) -> Self {
        self.no_tip = true;
        self
    }

    /// Inside a row or field: the stronger hover, which shows over the row's own.
    pub(crate) fn in_row(mut self) -> Self {
        self.in_row = true;
        self
    }

    /// A press leaves the keyboard focus where it is, and Tab skips it.
    pub(crate) fn no_focus(mut self) -> Self {
        self.focus = false;
        self
    }

    /// The hold of a list's focus recovery on this button.
    pub(crate) fn held(mut self, held: Held) -> Self {
        self.held = Some(held);
        self
    }

    /// The focus target of row `key`: when the row leaves, focus goes to a neighbor.
    pub(crate) fn row_focus<K: Clone + Eq + std::hash::Hash + 'static>(self, rf: &RowFocus<K>, key: &K) -> Self {
        self.held(rf.hold(key))
    }

    pub(crate) fn on_press(self, press: impl Fn() + 'static) -> View {
        self.build(Rc::new(press))
    }

    /// [`Btn::on_press`] with the pointer's page position, to place a menu; from the keyboard, the button's
    /// bottom left corner.
    pub(crate) fn on_press_at(self, press: impl Fn(Point<Points>) + 'static) -> View {
        // `Button`'s press carries no position: the box hears the mouse released, which comes before the press.
        let at = Rc::new(Cell::new(None::<Point<Points>>));
        let released = at.clone();
        let (press, me) = (Rc::new(press), element_ref());
        let anchor = me.clone();
        self.build(Rc::new(move || match at.take() {
            Some(at) => press(at),
            None => {
                let (press, anchor) = (press.clone(), anchor.clone());
                spawn(async move {
                    if let Some(m) = anchor.measure().await {
                        press(point(m.page.x, m.page.y + m.frame.size.height));
                    }
                });
            }
        }))
        .element_ref(&me)
        .on_mouse_up(move |e: &MouseEvent| released.set(Some(e.page_position)))
    }

    /// The look with no press of its own: the trigger given to a `Menu`, which adds the press.
    pub(crate) fn face(self) -> View {
        let paint = self.paint();
        let focus = self.focus_ground(&paint);
        let mut v = self
            .outer(&paint)
            .items_center()
            .justify_center()
            .role(AccessibilityRole::Button)
            .focus_visible(move |s| s.bg(focus))
            .test_id(&self.id);
        v = self.spaced(v);
        v = match self.disabled.clone() {
            Some(off) => v.cursor(move || if off() { Cursor::Default } else { Cursor::Pointer }),
            None => v.cursor_pointer(),
        };
        if let Some(name) = self.spoken() {
            v = v.label(name);
        }
        if !self.focus {
            v = v.focusable(false);
        }
        self.content(v, &paint)
    }

    /// Whether it has an edge and its own ground.
    fn solid(&self) -> bool {
        matches!(self.appearance, Appearance::Primary | Appearance::Secondary)
    }

    /// A toggle that would lose its checked ground to a hover on the box, or light up while disabled: the
    /// hover is then an overlay on the component inside.
    fn hover_inside(&self) -> bool {
        self.checked.is_some() && (self.appearance != Appearance::Transparent || self.disabled.is_some())
    }

    fn spoken(&self) -> Option<Reactive<SharedString>> {
        self.name.clone().or_else(|| self.title.clone().map(Reactive::Static))
    }

    fn paint(&self) -> BtnPaint {
        let look = self.appearance;
        let tone = self.tone.unwrap_or(if look == Appearance::Primary { BtnTone::Accent } else { BtnTone::Neutral });
        let clear = AdaptiveColor::TRANSPARENT;
        let (bg, edge, fg, hover_bg, hover_edge) = match look {
            Appearance::Primary => {
                let (bg, hover) = match tone {
                    BtnTone::Accent => (theme().primary, theme().primary_hover()),
                    BtnTone::Danger => (theme().destructive, colors::hovered(theme().destructive)),
                    _ => (theme().foreground, colors::hovered(theme().foreground)),
                };
                (bg, Some(bg), theme().background, hover, if tone == BtnTone::Accent { hover } else { bg })
            }
            Appearance::Secondary => {
                let (edge, fg) = match tone {
                    BtnTone::Accent => (theme().primary_border(), theme().primary),
                    BtnTone::Danger => (theme().destructive, theme().destructive),
                    _ => (theme().input, theme().foreground),
                };
                let hover = if self.in_row { colors::hover_in_hover() } else { theme().accent };
                (theme().background, Some(edge), fg, hover, edge)
            }
            Appearance::Subtle | Appearance::Transparent => {
                let fg = match tone {
                    BtnTone::Accent => theme().primary,
                    BtnTone::Danger => theme().destructive,
                    // A toggle that is off, and an icon alone, are muted.
                    _ if self.checked.is_some() || self.label.is_none() => theme().muted_foreground,
                    _ => theme().fg_2(),
                };
                let hover = if self.in_row { colors::hover_in_hover() } else { colors::fg_over(alpha::HOVER_OVERLAY) };
                (clear, None, fg, hover, clear)
            }
        };
        // A solid toggle that is off is muted too.
        let fg = if self.checked.is_some() && look == Appearance::Secondary && tone == BtnTone::Neutral { theme().muted_foreground } else { fg };
        let icon = self.icon_color.unwrap_or(if self.label.is_none() && tone == BtnTone::Neutral && look != Appearance::Primary {
            theme().muted_foreground
        } else {
            fg
        });
        let (on_bg, on_edge, on_fg) = match look {
            Appearance::Secondary => (theme().primary_soft(), theme().primary_border(), theme().primary),
            Appearance::Subtle => (theme().primary_soft(), clear, theme().primary),
            Appearance::Transparent => (clear, clear, theme().primary),
            Appearance::Primary => (bg, bg, fg),
        };
        BtnPaint { bg, edge, fg, icon, hover_bg, hover_edge, on_bg, on_edge, on_fg }
    }

    fn focus_ground(&self, paint: &BtnPaint) -> AdaptiveColor {
        if self.appearance == Appearance::Primary { paint.hover_bg } else { theme().accent }
    }

    /// The box that keeps the look: size, ground, edge, hover, the tooltip and the dimmed state.
    fn outer(&self, paint: &BtnPaint) -> View {
        let (bg, hover_bg, hover_edge, on_bg, on_edge) = (paint.bg, paint.hover_bg, paint.hover_edge, paint.on_bg, paint.on_edge);
        let side = self.box_size.unwrap_or(self.size.height());
        let mut v = view().h(px(side)).flex_none().flex_row();
        if self.label.is_none() || self.box_size.is_some() {
            v = v.w(px(side));
        }
        if let Some(width) = self.width {
            v = v.w(px(width));
        }
        if let Some(min_w) = self.min_w {
            v = v.min_w(px(min_w));
        }
        v = match self.shape {
            Shape::Rounded => v.rounded_md(),
            Shape::Circular => v.rounded_full(),
        };
        if let Some(edge) = paint.edge {
            v = v.border_1();
            v = match self.checked.clone() {
                Some(on) => v.border_color(move || if on() { on_edge } else { edge }),
                None => v.border_color(edge),
            };
        }
        match self.checked.clone() {
            Some(on) if self.appearance == Appearance::Secondary => v = v.bg(move || if on() { on_bg } else { bg }),
            Some(on) if self.appearance == Appearance::Subtle => v = v.bg(move || soft_ground(on())),
            _ if self.solid() => v = v.bg(bg),
            _ => {}
        }
        if let Some(open) = self.popup.clone() {
            // A checked ground stays: it says more than "the menu is open".
            let on = self.checked.clone().filter(|_| matches!(self.appearance, Appearance::Secondary | Appearance::Subtle));
            let shown = open.clone();
            v = v.bg(move || {
                if on.as_ref().is_some_and(|on| on()) {
                    on_bg
                } else if shown() {
                    hover_bg
                } else {
                    bg
                }
            });
            if let (Some(edge), None) = (paint.edge, self.checked.as_ref()) {
                v = v.border_color(move || if open() { hover_edge } else { edge });
            }
        }
        if !self.hover_inside() {
            v = if self.solid() { v.hover(move |s| s.bg(hover_bg).border_color(hover_edge)) } else { v.hover(move |s| s.bg(hover_bg)) };
        }
        if !self.no_tip {
            if let Some(t) = self.tip.clone().or_else(|| self.title.clone()) {
                v = v.tooltip(crate::kit::overlay::tip(t));
            }
        }
        if let Some(off) = self.disabled.clone() {
            v = v.disabled(move || off());
            // `disabled:` comes after `hover:`, so a button that is off does not light up. A toggle keeps
            // its checked ground, and has no hover here.
            v = match (self.checked.is_some(), paint.edge) {
                (true, _) => v.disabled_style(|s| s.opacity(alpha::DISABLED)),
                (false, Some(edge)) => v.disabled_style(move |s| s.bg(bg).border_color(edge).opacity(alpha::DISABLED)),
                (false, None) => v.disabled_style(move |s| s.bg(bg).opacity(alpha::DISABLED)),
            };
        }
        v
    }

    /// The room around a label; an icon alone and a square box have none.
    fn spaced<E: Element>(&self, e: E) -> E {
        if self.label.is_none() || self.box_size.is_some() {
            return e;
        }
        if !self.solid() {
            let e = e.gap_1();
            return if self.flush { e } else { e.px_1p5() };
        }
        let e = e.gap_1p5();
        if self.flush {
            return e;
        }
        match self.size {
            BtnSize::Xs => e.px_1p5(),
            BtnSize::Small => e.px_2(),
            BtnSize::Medium => e.px_2p5(),
            BtnSize::Row | BtnSize::Bar => e.px_3(),
        }
    }

    /// Icon, label and key hint, in `e`.
    fn content<E: ParentElement>(&self, mut e: E, paint: &BtnPaint) -> E {
        let (fg, on_fg, icon_fg) = (paint.fg, paint.on_fg, paint.icon);
        let side = self.box_size.unwrap_or(self.size.height());
        // In a filled or edged text button the icon is small; else it follows the box.
        let glyph = self.icon_size.unwrap_or(if (self.label.is_some() && self.solid()) || side < size::BTN { size::ICON_SM } else { size::ICON });
        let tinted = |off: AdaptiveColor| {
            let on = self.checked.clone();
            move || if on.as_ref().is_some_and(|on| on()) { on_fg } else { off }
        };
        if self.turns {
            let open = self.expanded.clone();
            e = e.child(dynamic(move || {
                let open = open.as_ref().is_some_and(|open| open());
                icon(if open { nsh_icon_lucide::Lucide::ChevronDown } else { nsh_icon_lucide::Lucide::ChevronRight }, glyph).text_color(icon_fg)
            }));
        } else if self.dots {
            e = e.child(more_dots(glyph).text_color(tinted(icon_fg)));
        } else if let Some(path) = self.icon.filter(|_| self.icon_position == IconPosition::Before) {
            e = e.child(icon(path, glyph).text_color(tinted(icon_fg)));
        }
        // A toggle and a quiet button are in the regular weight.
        let strong = self.solid() && self.checked.is_none();
        if let Some(label) = self.label.clone() {
            let text = if self.mono {
                mono(label).font_weight(FontWeight::SEMIBOLD)
            } else if strong {
                ui(label).font_weight(FontWeight::MEDIUM)
            } else {
                ui(label)
            };
            e = e.child(text.text_color(tinted(fg)));
        }
        if let Some(path) = self.icon.filter(|_| self.icon_position == IconPosition::After) {
            e = e.child(icon(path, glyph).text_color(tinted(icon_fg)));
        }
        if let Some(key) = self.key.clone() {
            e = e.child(ui(key).text_color(tinted(fg)));
        }
        e
    }

    /// What the component inside takes whichever it is: the fill of the box, its shape, focus, name and content.
    fn dress<E: ComponentBuilder + ParentElement>(&self, e: E, paint: &BtnPaint) -> E {
        let focus = self.focus_ground(paint);
        let mut e = e.flex_row().items_center().justify_center().focus_visible(move |s| s.bg(focus)).test_id(&self.id);
        e = if self.label.is_none() { e.size_full() } else { e.flex_grow(1.0) };
        e = match self.shape {
            Shape::Rounded => e.rounded_md(),
            Shape::Circular => e.rounded_full(),
        };
        e = self.spaced(e);
        e = match self.disabled.clone() {
            Some(off) => e.cursor(move || if off() { Cursor::Default } else { Cursor::Pointer }),
            None => e.cursor_pointer(),
        };
        if self.hover_inside() {
            let over = if self.in_row { colors::hover_in_hover() } else { colors::fg_over(alpha::HOVER_OVERLAY) };
            e = e.hover(move |s| s.bg(over));
            if self.disabled.is_some() {
                e = e.disabled_style(|s| s.bg(AdaptiveColor::TRANSPARENT));
            }
        }
        if let Some(name) = self.spoken() {
            e = ComponentBuilder::accessibility_label(e, name);
        }
        if !self.focus {
            e = e.focusable(false);
        }
        self.content(e, paint)
    }

    /// The box, filled by the nsh-base component that owns the press, the focus and the state screen readers
    /// hear: a `Toggle` when checked, else a `Button`. A `Toggle` has no popup or expanded, so a toggle with
    /// either is a `Button` that says `pressed` itself.
    fn build(mut self, press: Rc<dyn Fn()>) -> View {
        let paint = self.paint();
        let mut v = self.outer(&paint);
        // Neither component has focus events: the box hears them.
        let mut target = None;
        if let Some(held) = self.held.take() {
            v = v.on_focus(held.on_focus).on_blur(held.on_blur);
            target = Some(held.target);
        }
        match self.checked.clone() {
            Some(on) if self.popup.is_none() && self.expanded.is_none() => {
                let mut t = self.dress(toggle(), &paint).pressed(move || on()).on_change(move |_: &bool| press());
                if let Some(off) = self.disabled.clone() {
                    t = t.disabled(move || off());
                }
                if let Some(target) = &target {
                    t = t.element_ref(target);
                }
                v.child(t)
            }
            checked => {
                let mut b = self.dress(button(), &paint).on_press(move || press());
                if let Some(off) = self.disabled.clone() {
                    b = b.disabled(move || off());
                }
                if let Some(on) = checked {
                    b = b.accessibility_state(move || AccessibilityState {
                        pressed: Some(if on() { Checked::True } else { Checked::False }),
                        ..AccessibilityState::default()
                    });
                }
                if let Some(open) = self.popup.clone() {
                    b = b.has_popup(true).expanded(move || Some(open()));
                } else if let Some(open) = self.expanded.clone() {
                    b = b.expanded(move || Some(open()));
                }
                if let Some(target) = &target {
                    b = b.element_ref(target);
                }
                v.child(b)
            }
        }
    }
}
