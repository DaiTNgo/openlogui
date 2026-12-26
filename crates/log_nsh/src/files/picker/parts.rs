//! The parts the sentence and Options are made of: words, choices, rows, the foot.

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use nsh_base::{theme, MenuEvent, MenuItemElement, menu};
use crate::kit::overlay::{menu_choice_row, menu_list, menu_popup_style, tip_wrapped};
use nsh_core::overlay::{Align, Placement};
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::rc::Rc;

// ----- the parts the sentence and Options are made of --------------------------

pub(crate) fn word(t: impl Into<String>) -> View {
    view().flex_none().child(ui(t.into()).text_xs().text_color(theme().fg_2()))
}

/// A [`word`] that is a name from the user (a file): it gives way and is cut, whole on hover.
pub(crate) fn name_word(t: impl Into<String>) -> View {
    let t: String = t.into();
    view().flex_shrink(1.0).min_w(px(0.0)).child(ui(t.clone()).flex_shrink(1.0).min_w(px(0.0)).truncate().text_xs().text_color(theme().foreground).tooltip(tip_wrapped(t)))
}

/// A choice of the sentence: its value in accent, and the `Menu` a press opens above it (Up/Down/Return/Escape,
/// a press outside closes it). `which` names it in `w.pk.opt.pop`, which other code clears to close every menu.
pub fn tok(w: Ws, t: impl Into<String>, which: &'static str, id: &str, menu_id: &str, items: Vec<Opt>) -> View {
    let text = ui(t.into()).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().primary);
    choice(w, view().flex_none(), view(), text, which, id, menu_id, items)
}

/// A [`tok`] whose value is a name from the user (a Log Space, a Device): it gives way and is cut,
/// whole on hover.
pub fn name_tok(w: Ws, t: impl Into<String>, which: &'static str, id: &str, menu_id: &str, items: Vec<Opt>) -> View {
    let t: String = t.into();
    let text = ui(t.clone()).flex_shrink(1.0).min_w(px(0.0)).truncate().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().primary);
    let trigger = view().min_w(px(0.0)).tooltip(tip_wrapped(t));
    choice(w, view().flex_shrink(1.0).min_w(px(0.0)), trigger, text, which, id, menu_id, items)
}

#[allow(clippy::too_many_arguments)]
fn choice(w: Ws, around: View, trigger: View, text: Text, which: &'static str, id: &str, menu_id: &str, items: Vec<Opt>) -> View {
    let pop = w.pk.opt.pop;
    let trigger = trigger
        .border_b(px(1.0))
        .border_color(theme().primary_border())
        .test_id(id)
        .child(text);
    // Choosing an item closes the menu: it is open by `pop`, which the engine's own close does not clear.
    let list = items.into_iter().fold(menu_list(menu_id), |m, mut o| {
        let picked = o.pick.clone();
        o.pick = Rc::new(move || {
            picked();
            pop.set(None);
        });
        m.child(opt_row(o))
    });
    around.child(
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
    let pick = o.pick;
    menu_choice_row(o.label, o.hint, o.on, o.ok, &o.id, move || pick())
}

/// A row of Options: its label on the left, its control on the right.
pub fn orow(label: &str, control: impl IntoElement) -> View {
    labelled_row(label.to_string(), LABEL_W, control)
}

/// The accent button at the end of the sentence (Open, Follow, Copy, Connect).
pub fn go_button(label: &str, id: &str, can: bool, go: impl Fn() + 'static) -> View {
    btn(label.to_string(), id)
        .primary(true)
        .key("⏎")
        .min_w(GO_MIN_W)
        .name(label.to_string())
        .disabled(!can)
        .on_press(go)
}

/// The Options button beside the sentence (⌘.).
pub fn options_button(w: Ws) -> View {
    let adv = w.pk.opt.adv;
    btn("Options", "pk-options")
        .checked(move || adv.get())
        .icon(Lucide::SlidersHorizontal)
        .name(format!("Options ({})", crate::kit::key_label("mod+.")))
        .tip(crate::kit::with_key("Options", &crate::kit::key_label("mod+.")))
        .on_press(move || {
            adv.set(!adv.get_untracked());
            w.pk.opt.pop.set(None);
        })
}

/// The foot of the picker: the sentence, then its buttons, over its menus.
pub fn foot(sentence: View, buttons: Vec<View>) -> View {
    let mut row = view()
        .h(px(size::text_h(FOOT_H)))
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
        row = row.child(view().flex_none().child(b));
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

// ----- the picker's own lengths ---------------------------------------------------
// One of a kind to the picker; each says why it is not a `kit` token.

/// The dialog: wide enough for a long path and the sentence.
pub(crate) const DIALOG_W: f32 = 680.0; // token-ok: the picker's own dialog width
/// A fixed height: the list takes what the field, Options and the foot leave.
pub(crate) const DIALOG_H: f32 = 480.0; // token-ok: the picker's own fixed dialog height
/// From the window's top to the dialog.
pub(crate) const DIALOG_TOP: f32 = 72.0; // token-ok: the picker's own place in the window
/// The field bar: a field with `sp::LG` above and below it.
pub(crate) const FIELD_BAR_H: f32 = size::FIELD_H + 2.0 * sp::LG;
/// The foot: a go button with `sp::LG` above and below it.
pub(crate) const FOOT_H: f32 = size::ROW_H + 2.0 * sp::LG;
/// A choice's menu: its width, and its bottom just over the foot's buttons.
pub(crate) const MENU_W: f32 = 300.0; // token-ok: wide enough for a choice and its hint
/// The label column of Options' rows ("Read", "Into", "File names").
pub(crate) const LABEL_W: f32 = 96.0; // token-ok: the widest Options label
/// The Name fields: the new Log Space's, and each file's.
pub(crate) const SPACE_NAME_W: f32 = size::NAME_W;
pub(crate) const FILE_NAME_W: f32 = size::NAME_SM_W;
/// The note after a file's Name field ("taken", "a.log is taken"): a fixed
/// slot, so the path after it stays put as the note changes (ticket 20).
pub(crate) const NAME_NOTE_W: f32 = 120.0; // token-ok: room for the file name notes
/// The Name fields scroll in a fixed height: ticking a file, or picking
/// where they go, never moves Read and Into (ticket 20).
pub(crate) const NAMES_H: f32 = 150.0; // token-ok: about five Name rows
/// A list row's name, before what follows it.
pub(crate) const ROW_NAME_MAX_W: f32 = 320.0; // token-ok: half the dialog for a name
/// Why a file inside an archive can't be read: under the entries' names.
pub(crate) const ENTRY_NOTE_INDENT: f32 = 44.0; // token-ok: lines up with the entries' names
/// Recent: the ⋯ button, and the verb column after it ("Follow ⏎").
pub(crate) const RECENT_EDIT_W: f32 = 26.0; // token-ok: the Recent row's ⋯ button
pub(crate) const RECENT_VERB_W: f32 = 66.0; // token-ok: the widest verb, "Follow ⏎"
/// The slot at the end of every file row, holding an archive's chevron
/// when it has one: sizes line up, Open or Follow alike (ticket 20).
pub(crate) const TRAIL_W: f32 = 28.0; // token-ok: an archive chevron's button
/// "N ticked" / "new server" after the field: a fixed slot, right-aligned,
/// so the field keeps its width as the count comes and goes (ticket 20).
pub(crate) const TICKED_W: f32 = 72.0; // token-ok: room for "new server" and "999 ticked"
/// A file row's pin: the box of a `Small` icon button.
pub(crate) const PIN_W: f32 = size::BTN_SM;
/// The go button keeps one width for Open, Follow and Copy (ticket 20).
pub(crate) const GO_MIN_W: f32 = 92.0; // token-ok: "Follow ⏎" with its padding
