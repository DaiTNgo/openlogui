//! The parts the sentence and Options are made of: words, choices, rows, the foot.

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use nsh_base::{theme, MenuEvent, MenuItemElement, menu, menu_item};
use crate::kit::overlay::{menu_list, menu_popup_style};
use nsh_core::overlay::{Align, Placement};
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::rc::Rc;
use super::*;

// ----- the parts the sentence and Options are made of --------------------------

pub(crate) fn word(t: impl Into<String>) -> View {
    view().child(ui(t.into()).text_xs().text_color(theme().fg_2()))
}

/// A choice of the sentence: its value in accent, and the `Menu` a press opens above it (Up/Down/Return/Escape,
/// a press outside closes it). `which` names it in `w.pk.opt.pop`, which other code clears to close every menu.
pub fn tok(w: Ws, t: impl Into<String>, which: &'static str, id: &str, menu_id: &str, items: Vec<Opt>) -> View {
    let pop = w.pk.opt.pop;
    let trigger = view()
        .cursor_pointer()
        .border_b(px(1.0))
        .border_color(theme().primary_border())
        .test_id(id)
        .child(ui(t.into()).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().primary));
    // Choosing an item closes the menu: it is open by `pop`, which the engine's own close does not clear.
    let list = items.into_iter().fold(menu_list(menu_id), |m, mut o| {
        let picked = o.pick.clone();
        o.pick = Rc::new(move || {
            picked();
            pop.set(None);
        });
        m.child(opt_row(o))
    });
    view().flex_none().child(
        menu()
            .open(move || Some(pop.get() == Some(which)))
            .on_open_change(move |e: &MenuEvent| {
                if let MenuEvent::OpenChange(open, _) = e {
                    if *open {
                        pop.set(Some(which));
                    } else if pop.get_untracked() == Some(which) {
                        pop.set(None);
                    }
                }
            })
            .placement(Placement::Top)
            .align(Align::Start)
            .offset(Points(sp::XS))
            .popup_style(menu_popup_style(MENU_W))
            .trigger(trigger)
            .child(list),
    )
}

/// One item of a choice's menu.
pub struct Opt {
    pub label: String,
    pub hint: String,
    pub on: bool,
    /// Off: shown dimmed, with `hint` saying why, and not picked.
    pub ok: bool,
    pub id: String,
    pub pick: Rc<dyn Fn()>,
}

pub fn opt(label: impl Into<String>, hint: impl Into<String>, on: bool, id: impl Into<String>, pick: impl Fn() + 'static) -> Opt {
    Opt { label: label.into(), hint: hint.into(), on, ok: true, id: id.into(), pick: Rc::new(pick) }
}

pub fn opt_off(label: impl Into<String>, hint: impl Into<String>, id: impl Into<String>) -> Opt {
    Opt { label: label.into(), hint: hint.into(), on: false, ok: false, id: id.into(), pick: Rc::new(|| {}) }
}

/// One item of a choice's menu: a tick when it is the current one, its label, its hint. An item that is off is
/// shown dimmed, with its hint saying why, and cannot be chosen.
fn opt_row(o: Opt) -> MenuItemElement {
    let on = o.on;
    let pick = o.pick.clone();
    let tick = if on { view().w(px(size::ICON_SM)).child(icon(Lucide::Check, size::ICON_SM).text_color(theme().primary)) } else { view().w(px(size::ICON_SM)) };
    menu_item()
        .flex_row()
        .items_center()
        .h(px(size::SMALL_BAR_H))
        .gap_2()
        .px_2p5()
        .cursor_pointer()
        .hover(|s| s.bg(crate::kit::colors::fg_over(alpha::HOVER_OVERLAY)))
        .focus(|s| s.bg(crate::kit::colors::fg_over(alpha::HOVER_OVERLAY)))
        .role(AccessibilityRole::MenuItemRadio)
        .checked(move || Some(on))
        .disabled(!o.ok)
        .accessibility_label(o.label.clone())
        .accessibility_description(o.hint.clone())
        .test_id(&o.id)
        .on_select(move || pick())
        .child(tick)
        .child(ui(o.label.clone()).text_xs().text_color(if o.ok { theme().foreground } else { theme().ghost() }))
        .child(ui(o.hint.clone()).flex_1().truncate().text_xs().text_color(theme().faint()))
}

/// A row of Options: its label on the left, its control on the right.
pub fn orow(label: &str, control: impl IntoElement) -> View {
    view()
        .flex_row()
        .items_center()
        .min_h(px(size::SMALL_BAR_H))
        .child(ui(label.to_string()).w(px(LABEL_W)).flex_none().text_xs().text_color(theme().muted_foreground))
        .child(view().flex_1().min_w(px(0.0)).child(control))
}

/// A segmented control: one of its parts is on ([`kit::segments`]).
pub fn seg(parts: Vec<(String, bool, String, Rc<dyn Fn()>)>) -> View {
    segments("Choice", SegSize::Small, parts.into_iter().map(|(label, on, id, pick)| Seg::new(label, id, on, move || pick())).collect())
}

/// The accent button at the end of the sentence (Open, Follow, Copy, Connect).
pub fn go_button(label: &str, id: &str, can: bool, go: impl Fn() + 'static) -> View {
    view()
        .h(px(size::SMALL_BAR_H))
        .min_w(px(GO_MIN_W))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1p5()
        .px_3()
        .rounded_md()
        .cursor_pointer()
        .border_1()
        .border_color(if can { theme().primary } else { theme().border })
        .bg(if can { theme().primary } else { theme().muted })
        .label(label.to_string())
        .test_id(id)
        .on_press(move || {
            if can {
                go();
            }
        })
        .child(ui(label.to_string()).text_color(if can { theme().background } else { theme().ghost() }).font_weight(FontWeight::SEMIBOLD))
        .child(ui("⏎").text_xs().text_color(if can { theme().background } else { theme().ghost() }))
}

/// The Options button beside the sentence (⌘.).
pub fn options_button(w: Ws) -> View {
    let adv = w.pk.opt.adv;
    let on = adv.get();
    view()
        .h(px(size::SMALL_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_1()
        .px(px(TIGHT_PAD))
        .rounded_md()
        .border_1()
        .border_color(if on { theme().primary_border() } else { theme().border })
        .bg(if on { theme().selected() } else { theme().background })
        .cursor_pointer()
        .label(format!("Options ({})", crate::palette::key_label("mod+.")))
        .test_id("pk-options")
        .on_press(move || {
            adv.set(!adv.get_untracked());
            w.pk.opt.pop.set(None);
        })
        .child(icon(Lucide::SlidersHorizontal, OPTIONS_ICON).text_color(if on { theme().primary } else { theme().fg_2() }))
        .child(ui("Options").text_xs().text_color(if on { theme().primary } else { theme().fg_2() }))
}

/// The foot of the picker: the sentence, then its buttons, over its menus.
pub fn foot(sentence: View, buttons: Vec<View>) -> View {
    let mut row = view()
        .h(px(FOOT_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2p5()
        .px_3p5()
        .border_t(px(1.0))
        .border_color(theme().line_soft())
        .bg(theme().sidebar)
        .relative()
        .child(sentence.flex_1().min_w(px(0.0)));
    for b in buttons {
        row = row.child(b);
    }
    row
}

pub fn sentence(parts: Vec<View>) -> View {
    let mut v = view().flex_row().items_center().gap_1().min_w(px(0.0)).overflow_hidden();
    for p in parts {
        v = v.child(p);
    }
    v
}
