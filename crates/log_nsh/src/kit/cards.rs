//! Cards: a card in a page, the compact and accordion cards of a dock, a popover's card, a dialog's card and its feet.

use nsh_base::{accordion, accordion_header, accordion_item, accordion_panel, accordion_trigger, theme};
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use std::rc::Rc;
use crate::kit::tokens::AppTheme;
use crate::kit::{HoverBg, accordion_keys, accordion_value, alpha, dialog_surface, icon, mono, on_count, ui};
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

/// A card of a dock that folds under its head line: its settings, until [`AccordionCard::body`] builds it.
pub(crate) struct AccordionCard {
    key: String,
    open: Signal<Vec<String>>,
    name: Rc<dyn Fn() -> String>,
    card_id: String,
    head_id: String,
    action: Option<View>,
    dim: Rc<dyn Fn() -> bool>,
    on: Rc<dyn Fn() -> usize>,
    held: Rc<dyn Fn() -> bool>,
}

/// The card of `key`, open while `open` holds it (several cards may share `open`). `name` is its head.
pub(crate) fn accordion_card(key: impl Into<String>, name: impl Fn() -> String + 'static, open: Signal<Vec<String>>) -> AccordionCard {
    AccordionCard { key: key.into(), open, name: Rc::new(name), card_id: String::new(), head_id: String::new(), action: None, dim: Rc::new(|| false), on: Rc::new(|| 0), held: Rc::new(|| false) }
}

impl AccordionCard {
    /// The test ids of the card and of its head.
    pub(crate) fn ids(mut self, card: impl Into<String>, head: impl Into<String>) -> Self {
        self.card_id = card.into();
        self.head_id = head.into();
        self
    }

    /// A button at the end of the head, beside the part that folds.
    pub(crate) fn action(mut self, action: View) -> Self {
        self.action = Some(action);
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
        let AccordionCard { key, open, name, card_id, head_id, action, dim, on, held } = self;
        let is_open = {
            let key = key.clone();
            move || open.with(|o| o.contains(&key))
        };
        let (chevron_open, line_open) = (is_open.clone(), is_open.clone());
        // `dynamic`: nsh-base's trigger looks up its item where it is built, and a `view()` builds its children at once,
        // before the item is there. It reads nothing itself, so the action keeps the keyboard focus.
        let action = std::cell::RefCell::new(action);
        let head = dynamic(move || {
            let (name, head_id, chevron_open, line_open, dim) = (name.clone(), head_id.clone(), chevron_open.clone(), line_open.clone(), dim.clone());
            // Not in a `dynamic` of its own: there the trigger finds no item, and its press does nothing.
            let label = name.clone();
            let (on_said, on_shown, held_name) = (on.clone(), on.clone(), held.clone());
            let held = held.clone();
            let count_id = format!("{head_id}-on");
            let trigger = accordion_trigger()
                .h(px(size::ROW_H))
                .flex_row()
                .items_center()
                .gap_1p5()
                .pl_2()
                .cursor_pointer()
                .accessibility_label(move || {
                    Some(SharedString::from(match on_said() {
                        0 => label(),
                        n => format!("{}, {}", label(), crate::kit::plural(n, "condition")),
                    }))
                })
                .test_id(&head_id)
                .child(dynamic(move || icon(if chevron_open() { Lucide::ChevronDown } else { Lucide::ChevronRight }, size::ICON_XS).text_color(theme().muted_foreground)))
                .child(mono(move || SharedString::from(name())).flex_1().min_w(px(0.0)).truncate().text_color(move || if held_name() { theme().muted_foreground } else { theme().foreground }))
                .child(ui(move || on_count(on_shown(), None)).flex_none().text_xs().pr_1().text_color(move || if held() { theme().muted_foreground } else { theme().primary }).test_id(&count_id));
            let mut head = view()
                .h(px(size::ROW_H))
                .flex_row()
                .items_center()
                .gap_1()
                .hover_bg()
                .opacity(move || if dim() { alpha::DIM } else { 1.0_f32 })
                .child(view().flex_1().min_w(px(0.0)).child(trigger));
            if let Some(action) = action.borrow_mut().take() {
                head = head.pr_1().child(action);
            }
            // Over the head's own foot, so opening moves nothing.
            head.child(when(move || line_open(), || view().absolute().left(px(0.0)).right(px(0.0)).bottom(px(0.0)).h(px(1.0)).bg(theme().cell_line())))
        });
        let body = Rc::new(body);
        let panel = accordion_panel().child(when(is_open, move || {
            let body = body.clone();
            untracked(move || body())
        }));
        let item = accordion()
            .multiple(true)
            .value(accordion_value(open))
            .on_change(move |next: &Vec<SharedString>| open.set(accordion_keys(next)))
            .child(accordion_item().value(key).child(accordion_header().child(head)).child(panel));
        compact_card().test_id(&card_id).child(item)
    }
}
