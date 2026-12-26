//! The one button, [`Btn`], on nsh-base `Button` / `Toggle`: its presets ([`btn`], [`ibtn`], [`link_btn`],
//! [`more_btn`], [`chevron_btn`], [`remove_btn`], [`dock_btn`]), the note button, the hover and pressed
//! grounds, and the ring of the keyboard focus.

use nsh_base::{button, theme, toggle};
use nsh_core::element::ComponentBuilder;
use nsh_core::{AccessibilityState, Checked};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use log_core::files::picker::Platform;
use log_core::keymap::{Command, Keymap};
use nsh_icon::Icon;
use std::cell::Cell;
use std::rc::Rc;
use crate::kit::alpha;
use crate::kit::colors;
use crate::kit::icon;
use crate::kit::mono;
use crate::kit::keyed;
use crate::kit::more_dots;
use crate::kit::shortcut_in;
use crate::kit::row_focus::{Held, RowFocus};
use crate::kit::soft_ground;
use crate::kit::ui;
use crate::size;

// ----- buttons --------------------------------------------------------------

/// How wide the ring of the keyboard focus is, and its gap to the control.
const RING_W: f32 = 2.0; // token-ok: WCAG 2.4.13 asks 2 pt
const RING_GAP: f32 = 1.0; // token-ok: keeps the ring apart from a filled button

fn ring<S: Styled>(s: S, offset: f32, color: AdaptiveColor) -> S {
    s.outline(px(RING_W)).outline_offset(px(offset)).outline_color(color)
}

/// The look of the keyboard focus, `.focus_visible(focus_ring)`: a ring around the control. It takes no room, and nsh-core
/// draws it inside where a scroll view or a clipped box would cut it.
pub(crate) fn focus_ring<S: Styled>(s: S) -> S {
    ring(s, RING_GAP, theme().primary)
}

/// [`focus_ring`] along the inside of the edge, for the rows of a list: they touch, and the ground of the next row
/// would lie over a ring outside.
pub(crate) fn focus_ring_inside<S: Styled>(s: S) -> S {
    ring(s, -RING_W, theme().primary)
}

/// The HOVER ground under the pointer, and a stronger one while pressed, on anything that can be pressed.
pub(crate) trait HoverBg: Interactive {
    fn hover_bg(self) -> Self {
        self.hover_only().active(|s| s.bg(colors::fg_over(alpha::PRESSED_OVERLAY)))
    }

    /// For a box that is not pressed itself: what is inside it is.
    fn hover_only(self) -> Self {
        self.hover(|s| s.bg(colors::fg_over(alpha::HOVER_OVERLAY)))
    }
}

impl<T: Interactive> HoverBg for T {}

/// The softer ground under the pointer, for the rows of a dense list.
pub(crate) trait HoverSoft: Interactive {
    fn hover_soft(self) -> Self {
        self.hover(|s| s.bg(colors::fg_over(alpha::SOFT_HOVER_OVERLAY))).active(|s| s.bg(colors::fg_over(alpha::HOVER_OVERLAY)))
    }
}

impl<T: Interactive> HoverSoft for T {}

/// Something to press: the HOVER and pressed grounds, and the ring of the keyboard focus. The cursor stays the arrow
/// (ADR-0047: the hand is for links to outside the app).
pub(crate) fn pressable() -> View {
    view().hover_bg().focus_visible(focus_ring)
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
            .focus_visible(focus_ring)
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

/// The height of a button: `BTN_XS`, `BTN_SM`, `BTN`, `ROW_H`, `SMALL_BAR_H`. One with text grows with it ([`Btn::side`]).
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

/// The color of a [`Btn::badge_dot`]; None: no dot.
type DotColor = Rc<dyn Fn() -> Option<AdaptiveColor>>;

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
    focus_ref: Option<ElementRef>,
    expanded: Option<Flag>,
    key: Option<SharedString>,
    mono: bool,
    name: Option<Reactive<SharedString>>,
    tip: Option<SharedString>,
    /// The tooltip is a sentence: it wraps.
    long_tip: bool,
    no_tip: bool,
    /// The Command the button runs: its Shortcut is said in the tooltip.
    command: Option<(ReadSignal<Keymap>, Command)>,
    in_row: bool,
    focus: bool,
    held: Option<Held>,
    /// ⋯ in place of the icon.
    dots: bool,
    /// The icon is the chevron that turns with `expanded`.
    turns: bool,
    media: Option<Rc<dyn Fn() -> View>>,
    badge: Option<Reactive<SharedString>>,
    badge_dot: Option<(String, DotColor)>,
    secondary: Option<SharedString>,
    label_color: Option<Rc<dyn Fn() -> AdaptiveColor>>,
    tail: Option<Rc<dyn Fn() -> View>>,
    attention: Option<Flag>,
    dimmed: bool,
    cut: bool,
    /// A part of a [`split_btn`]: the box around both has the edge, the corners and the height.
    joined: bool,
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
        focus_ref: None,
        expanded: None,
        key: None,
        mono: false,
        name: None,
        tip: None,
        long_tip: false,
        no_tip: false,
        command: None,
        in_row: false,
        focus: true,
        held: None,
        dots: false,
        turns: false,
        media: None,
        badge: None,
        badge_dot: None,
        secondary: None,
        label_color: None,
        tail: None,
        attention: None,
        dimmed: false,
        cut: false,
        joined: false,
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
    ibtn(nsh_icon_lucide::Lucide::ChevronRight, label, id).no_tip().box_size(size::ICON_LG).icon_size(size::ICON_XS).folds(open)
}

/// The × of a row: takes it out of its list.
pub(crate) fn remove_btn(name: impl Into<SharedString>, id: impl AsRef<str>) -> Btn {
    ibtn(nsh_icon_lucide::Lucide::X, name, id).size(BtnSize::Xs).icon_size(size::ICON_XS).no_tip()
}

/// A toggle of the status bar or of a dock's head: only its icon takes the accent while `on`.
pub(crate) fn dock_btn(icon: Icon, name: impl Into<SharedString>, id: impl AsRef<str>, on: impl IntoReactive<bool>) -> Btn {
    ibtn(icon, name, id).size(BtnSize::Medium).appearance(Appearance::Transparent).checked(on)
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

    /// [`Btn::expanded`], with a chevron that turns in the icon's place.
    pub(crate) fn folds(mut self, open: impl IntoReactive<bool>) -> Self {
        self.turns = true;
        self.expanded(open)
    }

    /// Any mark in the icon's place, made anew each time the button is.
    pub(crate) fn media(mut self, mark: impl Fn() -> View + 'static) -> Self {
        self.media = Some(Rc::new(mark));
        self
    }

    /// Small accent text after the label ("2 of 3"); nothing while it is empty. Its test id is `<id>-badge`.
    pub(crate) fn badge(mut self, text: impl IntoReactive<SharedString>) -> Self {
        self.badge = Some(text.into_reactive());
        self
    }

    /// A dot in the corner while `color` gives one; `id` is the dot's test id.
    pub(crate) fn badge_dot(mut self, id: impl AsRef<str>, color: impl Fn() -> Option<AdaptiveColor> + 'static) -> Self {
        self.badge_dot = Some((id.as_ref().to_string(), Rc::new(color)));
        self
    }

    /// Faint text after the label: what the action takes.
    pub(crate) fn secondary(mut self, text: impl Into<SharedString>) -> Self {
        self.secondary = Some(text.into());
        self
    }

    /// The color of the label where it says a state (connected, lost), not a tone.
    pub(crate) fn label_color(mut self, color: impl Fn() -> AdaptiveColor + 'static) -> Self {
        self.label_color = Some(Rc::new(color));
        self
    }

    /// What stands right after the label (a progress bar and its percentage).
    pub(crate) fn tail(mut self, tail: impl Fn() -> View + 'static) -> Self {
        self.tail = Some(Rc::new(tail));
        self
    }

    /// While true, on the warning ground: something waits for the user. A caller that blinks it flips `on`.
    pub(crate) fn attention(mut self, on: impl IntoReactive<bool>) -> Self {
        self.attention = Some(flag(on));
        self
    }

    /// Looks disabled but is still pressed: the press says why it cannot run here.
    pub(crate) fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }

    /// Gives way when its row is short: the label is cut with "…".
    pub(crate) fn cut(mut self) -> Self {
        self.cut = true;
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

    /// What the tooltip says, also on a button made with none ([`remove_btn`]).
    pub(crate) fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self.no_tip = false;
        self
    }

    /// [`Btn::tip`] for a sentence: the tooltip wraps.
    pub(crate) fn long_tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.long_tip = true;
        self.tip(tip)
    }

    pub(crate) fn no_tip(mut self) -> Self {
        self.no_tip = true;
        self
    }

    /// The button runs `command`: the tooltip says its name (the [`Btn::tip`], else the [`ibtn`]'s name, else what
    /// is read or written on it) and its Shortcut as `keymap` has it now.
    pub(crate) fn command(mut self, keymap: ReadSignal<Keymap>, command: Command) -> Self {
        self.command = Some((keymap, command));
        self.no_tip = false;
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

    /// `el.focus()` puts the keyboard focus on this button (an `element_ref` is of the box around it, which takes none).
    pub(crate) fn focus_ref(mut self, el: &ElementRef) -> Self {
        self.focus_ref = Some(*el);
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
        let mut v = self
            .outer(&paint)
            .items_center()
            .justify_center()
            .role(AccessibilityRole::Button)
            .focus_visible(|s| self.ring(s, 0.0, self.joined))
            .test_id(&self.id);
        v = self.pressed_face(v, &paint);
        v = self.spaced(v);
        if let Some(name) = self.spoken() {
            v = v.label(name);
        }
        if !self.focus {
            v = v.focusable(false);
        }
        self.content(v, &paint)
    }

    /// How high it is, and how wide when it is square: with text in it, it grows with the text; an icon alone does not.
    fn side(&self) -> f32 {
        let side = self.box_size.unwrap_or(self.size.height());
        let has_text = self.label.is_some() || self.badge.is_some() || self.secondary.is_some() || self.key.is_some();
        if has_text { size::text_h(side) } else { side }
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
        self.name.clone().or_else(|| self.title.clone().map(|t| self.with_shortcut(Reactive::Static(t))))
    }

    /// `text` with the Shortcut of [`Btn::command`], if the button runs one.
    fn with_shortcut(&self, text: Reactive<SharedString>) -> Reactive<SharedString> {
        let Some((keymap, command)) = self.command else { return text };
        let text: Rc<dyn Fn() -> SharedString> = match text {
            Reactive::Static(t) => Rc::new(move || t.clone()),
            Reactive::Bound(f) => f,
        };
        Reactive::Bound(Rc::new(move || {
            let key = keymap.with(|m| shortcut_in(m, command, Platform::current()));
            SharedString::from(keyed(&text(), &key))
        }))
    }

    /// What the tooltip says; None: no tooltip.
    fn tooltip_text(&self) -> Option<Reactive<SharedString>> {
        if self.no_tip {
            return None;
        }
        // An [`ibtn`] made with no name says it in a bound [`Btn::name`].
        let given = self.tip.clone().or_else(|| self.title.clone().filter(|t| !t.is_empty())).map(Reactive::Static);
        // A text button has a tooltip only for its Command.
        let text = given.or_else(|| self.command.and_then(|_| self.name.clone().or_else(|| self.label.clone())))?;
        Some(self.with_shortcut(text))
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

    /// The ring of the keyboard focus around the button's outer edge, which is `edge` outside the element that has the
    /// focus. `clipped`: the box around that element cuts what is outside it, so the ring is inside, and on a filled
    /// button in the color of its label, where `primary` would not be seen.
    fn ring<S: Styled>(&self, s: S, edge: f32, clipped: bool) -> S {
        if clipped {
            let color = if self.appearance == Appearance::Primary { theme().background } else { theme().primary };
            return ring(s, -(RING_W + RING_GAP), color);
        }
        ring(s, RING_GAP + edge, theme().primary)
    }

    /// The color laid over the ground while pressed. A `Neutral` `Primary` button is filled with `foreground` itself.
    fn press_ink(&self) -> AdaptiveColor {
        if self.appearance == Appearance::Primary && self.tone == Some(BtnTone::Neutral) { theme().background } else { theme().foreground }
    }

    /// The pressed ground of [`Btn::face`], where one element has the ground, the hover and the press.
    fn pressed_face(&self, v: View, paint: &BtnPaint) -> View {
        let (bg, on_bg, hover_bg, ink) = (paint.bg, paint.on_bg, paint.hover_bg, self.press_ink());
        let on = self.checked.clone().filter(|_| matches!(self.appearance, Appearance::Secondary | Appearance::Subtle));
        let off = self.disabled.clone();
        let opaque = self.solid() || self.in_row;
        v.active(move |s| {
            s.bg(move || {
                let on = on.as_ref().is_some_and(|on| on());
                if off.as_ref().is_some_and(|off| off()) {
                    if on { on_bg } else { bg }
                } else if on {
                    colors::blend(on_bg, ink, alpha::PRESSED_OVERLAY)
                } else if opaque {
                    colors::blend(hover_bg, ink, alpha::PRESS_OVER_HOVER)
                } else {
                    ink.opacity(alpha::PRESSED_OVERLAY)
                }
            })
        })
    }

    /// The box that keeps the look: size, ground, edge, hover, the tooltip and the dimmed state.
    fn outer(&self, paint: &BtnPaint) -> View {
        let (bg, hover_bg, hover_edge, on_bg, on_edge) = (paint.bg, paint.hover_bg, paint.hover_edge, paint.on_bg, paint.on_edge);
        let side = self.side();
        let mut v = if self.joined { view().h_full() } else { view().h(px(side)) }.flex_none().flex_row();
        if self.cut {
            // Never less than a square, with room for the "…".
            v = v.flex_shrink(1.0).min_w(px(side)).overflow_hidden();
        }
        if self.dimmed {
            v = v.opacity(alpha::DISABLED);
        }
        if self.label.is_none() || self.box_size.is_some() {
            v = v.w(px(side));
        }
        if let Some(width) = self.width {
            v = v.w(px(width));
        }
        if let Some(min_w) = self.min_w {
            v = v.min_w(px(min_w));
        }
        v = self.cornered(v);
        if let Some((id, color)) = self.badge_dot.clone() {
            v = v.relative().child(dynamic(move || match color() {
                Some(color) => view().absolute().top_0p5().right_0p5().test_id(&id).child(crate::kit::dot(color, size::DOT_SM)),
                None => view(),
            }));
        }
        if let Some(edge) = paint.edge.filter(|_| !self.joined) {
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
        if let Some(waits) = self.attention.clone() {
            let open = self.popup.clone();
            v = v.bg(move || {
                if waits() {
                    theme().warn_soft()
                } else if open.as_ref().is_some_and(|open| open()) {
                    hover_bg
                } else {
                    bg
                }
            });
        }
        if !self.hover_inside() {
            v = if self.solid() { v.hover(move |s| s.bg(hover_bg).border_color(hover_edge)) } else { v.hover(move |s| s.bg(hover_bg)) };
        }
        if let Some(t) = self.tooltip_text() {
            v = v.tooltip(if self.long_tip { crate::kit::overlay::tip_wrapped(t) } else { crate::kit::overlay::tip_live(t) });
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

    fn cornered<E: Styled>(&self, e: E) -> E {
        match self.shape {
            _ if self.joined => e,
            Shape::Rounded => e.rounded_md(),
            Shape::Circular => e.rounded_full(),
        }
    }

    /// The room around a label; an icon alone and a square box have none.
    fn spaced<E: Element>(&self, e: E) -> E {
        if self.label.is_none() || self.box_size.is_some() {
            // An icon with a count beside it.
            return if self.badge.is_some() { e.gap_1() } else { e };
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
        if let Some(mark) = &self.media {
            e = e.child(mark());
        } else if self.turns {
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
            let (is_mono, cut, id) = (self.mono, self.cut, self.id.clone());
            let color: Rc<dyn Fn() -> AdaptiveColor> = match self.label_color.clone() {
                Some(color) => color,
                None => Rc::new(tinted(fg)),
            };
            let made = move |label: Reactive<SharedString>| {
                let text = if is_mono {
                    mono(label).font_weight(FontWeight::SEMIBOLD)
                } else if strong {
                    ui(label).font_weight(FontWeight::MEDIUM)
                } else {
                    ui(label)
                };
                let text = if cut { text.truncate().flex_shrink(1.0).min_w(px(0.0)).test_id(&format!("{id}-label")) } else { text };
                let color = color.clone();
                text.text_color(move || color())
            };
            e = match label {
                // Beside a mark a label may be empty (a bar's compact form): then it takes no gap.
                Reactive::Bound(said) if self.media.is_some() => {
                    let empty = said.clone();
                    e.child(when(move || !empty().is_empty(), move || made(Reactive::Bound(said.clone()))))
                }
                label => e.child(made(label)),
            };
        }
        if let Some(tail) = &self.tail {
            e = e.child(tail());
        }
        if let Some(text) = self.secondary.clone() {
            let text = if self.mono { mono(text).text_xs() } else { ui(text) };
            e = e.child(text.text_color(theme().faint()));
        }
        if let Some(text) = self.badge.clone() {
            let id = format!("{}-badge", self.id);
            e = match text {
                Reactive::Static(t) => e.child(ui(t).text_color(theme().primary).test_id(&id)),
                // Nothing while it is empty: no gap either.
                Reactive::Bound(said) => {
                    let empty = said.clone();
                    e.child(when(move || !empty().is_empty(), move || {
                        let said = said.clone();
                        ui(move || said()).flex_none().text_color(theme().primary).test_id(&id)
                    }))
                }
            };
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
        // The box around has the edge, and clips when it is cut.
        let edge = if paint.edge.is_some() && !self.joined { 1.0 } else { 0.0 };
        let mut e = e.flex_row().items_center().justify_center().focus_visible(|s| self.ring(s, edge, self.joined || self.cut)).test_id(&self.id);
        e = if self.label.is_none() { e.size_full() } else { e.flex_grow(1.0) };
        if self.cut {
            e = e.flex_shrink(1.0).min_w(px(0.0));
        }
        e = self.cornered(e);
        e = self.spaced(e);
        if self.hover_inside() {
            let over = if self.in_row { colors::hover_in_hover() } else { colors::fg_over(alpha::HOVER_OVERLAY) };
            e = e.hover(move |s| s.bg(over));
        }
        // The press lies over the ground of the box, and over its hover where the box has it.
        let pressed = match (self.hover_inside(), self.in_row) {
            (true, true) => colors::press_in_hover(),
            (true, false) => self.press_ink().opacity(alpha::PRESSED_OVERLAY),
            (false, _) => self.press_ink().opacity(alpha::PRESS_OVER_HOVER),
        };
        e = e.active(move |s| s.bg(pressed));
        if self.disabled.is_some() {
            e = e.disabled_style(|s| s.bg(AdaptiveColor::TRANSPARENT));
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
        let mut target = self.focus_ref.take();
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

// ----- the split button -------------------------------------------------------

/// A [`Btn`] and the ▾ of its other ways, in one box: see [`split_btn`].
pub(crate) struct SplitBtn {
    action: Btn,
    more: Btn,
}

/// `action` with a ▾ beside it that opens its other ways: one box, two Tab stops. Its appearance, tone, size and
/// disabled state are the action's. `name` and `id` are the ▾'s.
pub(crate) fn split_btn(action: Btn, name: impl Into<SharedString>, id: impl AsRef<str>) -> SplitBtn {
    let mut more = ibtn(nsh_icon_lucide::Lucide::ChevronDown, name, id).appearance(action.appearance).size(action.size).icon_size(size::ICON_SM).no_tip();
    more.tone = action.tone;
    more.disabled = action.disabled.clone();
    SplitBtn { action, more }
}

impl SplitBtn {
    /// `press` is the action's. `more` ends the ▾: with a press that opens a menu, or as the trigger of a `Menu`.
    pub(crate) fn on_press(self, press: impl Fn() + 'static, more: impl FnOnce(Btn) -> View) -> View {
        let SplitBtn { mut action, more: mut arrow } = self;
        (action.joined, arrow.joined) = (true, true);
        let paint = action.paint();
        let filled = action.appearance == Appearance::Primary;
        let v = view().h(px(action.side())).flex_none().flex_row().rounded_md().overflow_hidden();
        let (v, line) = match paint.edge.filter(|_| !filled) {
            Some(edge) => (v.border_1().border_color(edge), edge),
            None => (v, theme().background),
        };
        v.child(action.on_press(press).flex_grow(1.0)).child(view().w(px(1.0)).h_full().flex_none().bg(line)).child(more(arrow))
    }
}
