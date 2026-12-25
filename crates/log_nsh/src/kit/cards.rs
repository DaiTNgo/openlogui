//! Cards: a card in a page, the compact and accordion cards of a dock, a popover's card, a dialog's card and its feet.

use nsh_base::{accordion, accordion_header, accordion_item, accordion_panel, accordion_trigger, theme};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use std::rc::Rc;
use crate::kit::tokens::AppTheme;
use crate::kit::overlay::tip_wrapped;
use crate::kit::row_focus::Held;
use crate::kit::{HoverBg, alpha, colors, dialog_surface, focus_ring, icon, mono, on_count, remove_btn, ui};
use crate::size;

/// What every card stands on: round corners, a 1 pt edge in `edge`, the page's ground.
pub(super) fn surface(edge: AdaptiveColor) -> View {
    view().rounded_lg().border_1().border_color(edge).bg(theme().background)
}

/// A panel that floats over the window where its owner puts it (the Log Terminal): `width` by `height`, its
/// parts one under another, edge to edge (each part pads itself).
pub(crate) fn floating_card(width: impl Fn() -> f32 + 'static, height: impl Fn() -> f32 + 'static) -> View {
    surface(theme().border).relative().w(move || Length::from(px(width()))).h(move || Length::from(px(height()))).flex_col().overflow_hidden()
}

/// A card in a page.
pub(crate) fn card() -> View {
    surface(theme().border).p_3().gap_2()
}

/// A card with no padding, around rows that reach its edges (a dock's list, a pick list).
pub(crate) fn compact_card() -> View {
    surface(theme().border).overflow_hidden()
}

/// What a screen says about a [`compact_card`].
pub(crate) trait CardLook {
    /// A width of its own, where nothing around it decides (a list in a popover, as wide as its field).
    fn width(self, width: f32) -> Self;
}

impl CardLook for View {
    fn width(self, width: f32) -> Self {
        self.w(px(width))
    }
}

/// The card of a popover, `width` pt wide.
pub(crate) fn popover_card(width: f32) -> View {
    surface(theme().border).w(px(width)).py_1()
}

/// The card of a dialog: the [`dialog_surface`], padded, never wider than most of the window.
pub(crate) fn dialog_card(width: f32) -> View {
    dialog_surface(width).p(px(size::DIALOG_PAD)).gap_2p5().max_w(relative(0.9))
}

/// A dialog's buttons, at the end, with their room above.
pub(crate) fn dialog_foot(buttons: Vec<View>) -> View {
    view().flex_row().justify_end().gap_2().pt_1().children(buttons)
}

/// [`dialog_foot`] of a form that scrolls over it: a bar with a line above, across the card or page.
pub(crate) fn dialog_foot_bar(buttons: Vec<View>) -> View {
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .justify_end()
        .gap_2()
        .px_6()
        .py_2p5()
        .border_t(px(1.0))
        .border_color(theme().border)
        .children(buttons)
}

/// The × at the end of a card's head: its name, its test id, its press.
type Clear = (String, String, Rc<dyn Fn()>);

/// Why a card does not open: while it is so, the words on the head, the whole reason, and what a press does with it.
struct Locked {
    on: Rc<dyn Fn() -> bool>,
    said: String,
    why: String,
    press: Rc<dyn Fn(&str)>,
}

/// A card of a dock that folds under its head line: its settings, until [`AccordionCard::body`] builds it.
pub(crate) struct AccordionCard {
    key: String,
    open: Signal<Vec<String>>,
    name: Rc<dyn Fn() -> String>,
    card_id: String,
    head_id: String,
    clear: Option<Clear>,
    locked: Option<Locked>,
    dim: Rc<dyn Fn() -> bool>,
    on: Rc<dyn Fn() -> usize>,
    held: Rc<dyn Fn() -> bool>,
}

/// The card of `key`, open while `open` holds it (several cards may share `open`). `name` is its head.
pub(crate) fn accordion_card(key: impl Into<String>, name: impl Fn() -> String + 'static, open: Signal<Vec<String>>) -> AccordionCard {
    AccordionCard { key: key.into(), open, name: Rc::new(name), card_id: String::new(), head_id: String::new(), clear: None, locked: None, dim: Rc::new(|| false), on: Rc::new(|| 0), held: Rc::new(|| false) }
}

impl AccordionCard {
    /// The test ids of the card and of its head.
    pub(crate) fn ids(mut self, card: impl Into<String>, head: impl Into<String>) -> Self {
        self.card_id = card.into();
        self.head_id = head.into();
        self
    }

    /// A × at the end of the head while the card has [`AccordionCard::conditions`] on: `press` takes them off. The
    /// card stays, its room too, and the keyboard focus goes from the × to the head.
    pub(crate) fn clear(mut self, name: impl Into<String>, id: impl Into<String>, press: impl Fn() + 'static) -> Self {
        self.clear = Some((name.into(), id.into(), Rc::new(press)));
        self
    }

    /// While `on` the card does not open: dimmed, no chevron, `said` on its head, `why` in its tooltip and given to
    /// `press`. Pass a memo.
    pub(crate) fn locked(mut self, on: impl Fn() -> bool + 'static, said: impl Into<String>, why: impl Into<String>, press: impl Fn(&str) + 'static) -> Self {
        self.locked = Some(Locked { on: Rc::new(on), said: said.into(), why: why.into(), press: Rc::new(press) });
        self
    }

    /// The head is dimmed while `on`: what the card is about is gone.
    pub(crate) fn dim_when(mut self, on: impl Fn() -> bool + 'static) -> Self {
        self.dim = Rc::new(on);
        self
    }

    /// How many conditions the card has on, said at the end of its head, folded or open. `held`: they are kept but
    /// not applied now, so the head is muted. Pass memos: the head reads them where it shows them.
    pub(crate) fn conditions(mut self, on: impl Fn() -> usize + 'static, held: impl Fn() -> bool + 'static) -> Self {
        self.on = Rc::new(on);
        self.held = Rc::new(held);
        self
    }

    /// The card. `body` is built each time it opens.
    pub(crate) fn body(self, body: impl Fn() -> View + 'static) -> View {
        let AccordionCard { key, open, name, card_id, head_id, clear, locked, dim, on, held } = self;
        let (is_locked, said, why, press_locked): (Rc<dyn Fn() -> bool>, String, String, Rc<dyn Fn(&str)>) = match locked {
            Some(l) => (l.on, l.said, l.why, l.press),
            None => (Rc::new(|| false), String::new(), String::new(), Rc::new(|_| {})),
        };
        let is_open = {
            let (key, is_locked) = (key.clone(), is_locked.clone());
            computed(move || !is_locked() && open.with(|o| o.contains(&key)))
        };
        // The × goes with the last condition: the keyboard focus it had goes to the head first.
        let (head_ref, clear_ref) = (element_ref(), element_ref());
        let toggle = {
            let (key, is_locked, why) = (key.clone(), is_locked.clone(), why.clone());
            move || {
                if untracked(|| is_locked()) {
                    return press_locked(&why);
                }
                open.update(|o| match o.iter().position(|k| *k == key) {
                    Some(at) => {
                        o.remove(at);
                    }
                    None => o.push(key.clone()),
                });
            }
        };
        // `dynamic`: nsh-base's trigger looks up its item where it is built, and a `view()` builds its children at once,
        // before the item is there. It reads nothing itself, so the head keeps the keyboard focus.
        let head = dynamic(move || {
            let (label, shown) = (name.clone(), name.clone());
            let (on_said, on_shown, on_clear) = (on.clone(), on.clone(), on.clone());
            let (held_name, held, dim) = (held.clone(), held.clone(), dim.clone());
            let (locked_said, locked_chevron, locked_shown, locked_dim, locked_tip) = (is_locked.clone(), is_locked.clone(), is_locked.clone(), is_locked.clone(), is_locked.clone());
            let (said, said_shown, why) = (said.clone(), said.clone(), why.clone());
            let count_id = format!("{head_id}-on");
            let trigger = accordion_trigger()
                .h(px(size::text_h(size::ROW_H)))
                .relative()
                .flex_row()
                .items_center()
                .gap_1p5()
                .pl_2()
                .cursor_pointer()
                // The head around it has the hover.
                .active(|s| s.bg(colors::fg_over(alpha::PRESS_OVER_HOVER)))
                .focus_visible(focus_ring)
                .accessibility_label(move || {
                    Some(SharedString::from(match on_said() {
                        0 if locked_said() => format!("{}, {said}", label()),
                        0 => label(),
                        n => format!("{}, {}", label(), crate::kit::plural(n, "condition")),
                    }))
                })
                .test_id(&head_id)
                .element_ref(&head_ref)
                // Its room stays where there is none, so the names line up.
                .child(view().w(px(size::ICON_XS)).flex_none().child(dynamic(move || {
                    if locked_chevron() {
                        return view();
                    }
                    view().child(icon(if is_open.get() { Lucide::ChevronDown } else { Lucide::ChevronRight }, size::ICON_XS).text_color(theme().muted_foreground))
                })))
                .child(mono(move || SharedString::from(shown())).flex_1().min_w(px(0.0)).truncate().text_color(move || if held_name() { theme().muted_foreground } else { theme().foreground }))
                .child(
                    ui(move || if locked_shown() { SharedString::from(said_shown.clone()) } else { on_count(on_shown(), None) })
                        .flex_none()
                        .text_xs()
                        .pr_1()
                        .text_color({
                            let locked = is_locked.clone();
                            move || if held() || locked() { theme().muted_foreground } else { theme().primary }
                        })
                        .test_id(&count_id),
                )
                // Over the whole head, inside the trigger, so a press still reaches it.
                .child(when(move || locked_tip(), move || view().absolute().inset_0().tooltip(tip_wrapped(why.clone()))));
            let mut head = view()
                .h(px(size::text_h(size::ROW_H)))
                .flex_row()
                .items_center()
                .gap_1()
                .hover_only()
                .opacity(move || if dim() || locked_dim() { alpha::DIM } else { 1.0_f32 })
                .child(view().flex_1().min_w(px(0.0)).child(trigger));
            if let Some((name, id, press)) = clear.clone() {
                head = head.pr_1().child(view().w(px(size::BTN_XS)).h(px(size::BTN_XS)).flex_none().child(when(
                    move || on_clear() > 0,
                    move || {
                        let press = press.clone();
                        remove_btn(name.clone(), id.clone()).in_row().held(Held { target: clear_ref, on_focus: Box::new(|| {}), on_blur: Box::new(|| {}) }).on_press(move || {
                            head_ref.focus_back(clear_ref);
                            press();
                        })
                    },
                )));
            }
            // Over the head's own foot, so opening moves nothing.
            head.child(when(move || is_open.get(), || view().absolute().left(px(0.0)).right(px(0.0)).bottom(px(0.0)).h(px(1.0)).bg(theme().cell_line())))
        });
        let body = Rc::new(body);
        let panel = accordion_panel().child(when(move || is_open.get(), move || {
            let body = body.clone();
            untracked(move || body())
        }));
        let item_key = SharedString::from(key.clone());
        let item = accordion()
            .multiple(true)
            .value(computed(move || if is_open.get() { vec![item_key.clone()] } else { Vec::new() }))
            .on_change(move |_: &Vec<SharedString>| toggle())
            .child(accordion_item().value(key).child(accordion_header().child(head)).child(panel));
        compact_card().test_id(&card_id).child(item)
    }
}
