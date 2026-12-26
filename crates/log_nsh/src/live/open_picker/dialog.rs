//! The picker's dialog: the field bar over the list, the list and the foot (its lengths are in `files::picker::parts`).

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use nsh_base::theme;
use crate::files::paths as picker;
use crate::files::picker::Choice;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::live::open_picker::device_head::{self, Side};
use crate::live::open_picker::into_now;
use crate::live::open_picker::is_quick;
use crate::live::open_picker::local_can;
use crate::live::open_picker::local_foot;
use crate::live::open_picker::local_list;
use crate::live::open_picker::local_options;
use crate::live::open_picker::local_targets;
use crate::live::open_picker::pk_go;
use crate::live::open_picker::quick_foot;
use crate::live::open_picker::quick_go;
use crate::live::open_picker::quick_list;
use crate::live::open_picker::start_list;
use crate::files::picker::{DIALOG_H, DIALOG_W, TICKED_W, foot, go_back, sentence};

use crate::files::picker::parts::FIELD_BAR_H;

// ----- the picker ------------------------------------------------------------------

/// The picker's box: the field bar, the list, Options and the sentence.
pub(super) fn picker_dialog(w: Ws) -> View {
    dialog_surface(DIALOG_W)
        // A fixed height: the list takes what the input, Options and the
        // sentence leave, and a choice's menu over it stays inside.
        .h(px(DIALOG_H)).relative() // style-ok: the picker alone has a fixed height and holds its menus
        .overflow_hidden()
        .label("Open")
        .test_id("picker")
        .on_press(|| {})
        .child(field_bar(w))
        .child(scroll().flex_1().min_h(px(0.0)).child(picker_list(w)))
        .child(options_panel(w))
        .child(picker_foot(w))
}

/// Back, the Device and Files / Command once one is chosen, the field, and how many are ticked.
fn field_bar(w: Ws) -> View {
    let (pk_q, pk_ticked, o) = (w.pk.q(), w.pk.ticked(), w.pk.opt());
    let on = computed(move || device_head::on(w));
    let on_device = computed(move || on.with(|d| d.is_some()));
    view()
        .h(px(size::text_h(FIELD_BAR_H)))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2p5()
        .px_3p5()
        .border_b(px(1.0))
        .border_color(theme().line_soft())
        // Back: up a folder, else to where the picker was before; it names where.
        // Always there, off on the start list, so the field never moves (ticket 20).
        .child(dynamic(move || {
            let can = !pk_q.get().trim().is_empty() || o.quick().get();
            btn("Back", if can { "pk-back" } else { "pk-back-off" }).icon(Lucide::ArrowLeft).disabled(!can).on_press(move || go_back(w))
        }))
        .child(device_head::controls(w))
        // The field: framed, and its frame rings while typed in. A Logcat has no path to type.
        .child(
            field_box(FieldSize::Large)
                .flex_1()
                .min_w(px(0.0))
                .style_when(move || on.with(|d| d.as_ref().is_some_and(|d| d.android && d.side == Side::Files)), |s| s.invisible())
                .child(when(move || on.with(|d| d.as_ref().is_some_and(|d| d.side == Side::Command)), || mono("$").flex_none().text_sm().text_color(theme().muted_foreground)))
                .child(path_field(w)),
        )
        // On a Device the foot names what is ticked, and the field has the room.
        .child(when(move || !on_device.get(), move || view().w(px(TICKED_W)).h(px(size::text_h(size::BTN_SM))).flex_none().items_end().justify_center().test_id("pk-ticked").child(note_line(move || {
            let q = pk_q.get();
            let n = if picker::is_local(q.trim()) { pk_ticked.with(|t| t.len()) + o.entries().with(|e| e.len()) } else { w.live.pk.ticks.with(|t| t.len()) };
            SharedString::from(if is_quick(w, &q) {
                "new server".to_string()
            } else if n > 0 {
                format!("{n} ticked")
            } else {
                String::new()
            })
        }, NoteTone::Hint))))
}

/// The field: a path, a glob, a Device's path, or user@host; on a Device chosen, its path or a command.
/// Not a `kit` field: the picker's one query field, mono and `text_sm`, in its own framed box.
fn path_field(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q(), w.pk.opt());
    crate::kit::text_input()
        .flex_1()
        .font_family(crate::kit::mono_family())
        .text_sm()
        // Quick Connect: what to type, in place of a line saying it.
        .placeholder(move || device_head::placeholder(w))
        .label(move || match device_head::on(w) {
            Some(d) if d.side == Side::Command => "Command",
            Some(_) => "Folder, file or pattern",
            None => "Path or user@host:/path",
        })
        .value(move || device_head::field_text(w))
        .on_change(move |s: &str| {
            device_head::typed(w, s);
            o.apply(Choice::Pop(None));
        })
        .on_submit(move |_: &str| {
            let q = pk_q.get_untracked();
            if is_quick(w, &q) {
                quick_go(w, &q);
            } else if !o.quick().get_untracked() {
                pk_go(w)
            }
        })
        .auto_focus(true)
        .element_ref(&w.pk.field())
        .test_id("pk-input")
}

/// The list for what is typed: the start, Quick Connect, a Device's or this Mac's files.
fn picker_list(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q(), w.pk.opt());
    dynamic(move || {
        let q = pk_q.get();
        if q.trim().is_empty() && !o.quick().get() {
            return start_list(w);
        }
        // While Quick Connect is on, its list stays as the server is typed (ticket 20).
        if o.quick().get() || is_quick(w, &q) {
            return quick_list(w, &q);
        }
        // A Device: its folders over SFTP (`live::picker`).
        if !crate::files::picker::actions::pk_local(w) {
            return view().py_1().child(crate::live::picker::body(w));
        }
        local_list(w)
    })
}

/// Options: the sentence's choices laid out, and the rarer ones. Built
/// again only when what is typed changes kind, so its fields keep the caret.
fn options_panel(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q(), w.pk.opt());
    let mode = computed(move || {
        let q = pk_q.get();
        if q.trim().is_empty() || o.quick().get() || is_quick(w, &q) {
            0u8
        } else if picker::is_local(q.trim()) {
            1
        } else {
            2
        }
    });
    let has_files = computed(move || !local_targets(w).is_empty() || (!o.follow_local().get() && !o.entries().with(|e| e.is_empty())));
    dynamic(move || {
        let m = mode.get();
        if !o.adv().get() || m == 0 || (m == 1 && !has_files.get()) {
            return view();
        }
        let inner = untracked(|| if m == 1 { local_options(w) } else { crate::live::picker::options(w) });
        view().flex_none().px_3p5().py_2p5().border_t(px(1.0)).border_color(theme().line_soft()).test_id("pk-options-panel").child(inner)
    })
}

/// The sentence of what Enter does, for what is typed.
fn picker_foot(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q(), w.pk.opt());
    // What the foot reads of the open Log Spaces, as memos: a Live batch writes
    // `w.spaces`, and the sentence only changes when these results do.
    let now = into_now(w);
    let can = computed(move || local_can(w));
    // The part of a Device keeps itself up to date: it is built once while a Device is typed.
    let on_device = computed(move || pk_q.with(|q| !q.trim().is_empty() && !o.quick().get() && !is_quick(w, q)) && !crate::files::picker::actions::pk_local(w));
    dynamic(move || {
        if on_device.get() {
            return untracked(|| crate::live::picker::footer(w));
        }
        let q = pk_q.get();
        if q.trim().is_empty() {
            // The start list keeps the foot too: typing never takes 48 pt from the list (ticket 20).
            if o.quick().get() { quick_foot(w) } else { foot(sentence(Vec::new()), Vec::new()) }
        } else if o.quick().get() || is_quick(w, &q) {
            quick_foot(w)
        } else {
            local_foot(w, now, can)
        }
    })
}
