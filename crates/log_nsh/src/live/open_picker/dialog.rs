//! The picker's dialog: the field bar over the list, the list and the foot (its lengths are in `files::picker::parts`).

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use nsh_base::theme;
use crate::files::paths as picker;
use crate::files::picker::{Choice, Pick, Section};
use crate::ws::*;
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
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
        .child(section_bar(w))
        .child(scroll().flex_1().min_h(px(0.0)).child(picker_list(w)))
        .child(options_panel(w))
        .child(picker_foot(w))
}

/// Back, the field, and how many are ticked.
fn field_bar(w: Ws) -> View {
    let (pk_q, pk_ticked, o) = (w.pk.q(), w.pk.ticked(), w.pk.opt());
    view()
        .h(px(FIELD_BAR_H))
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
        // The field: framed, and its frame rings while typed in.
        .child(field_box(FieldSize::Large).flex_1().min_w(px(0.0)).child(path_field(w)))
        .child(view().w(px(TICKED_W)).h(px(size::BTN_SM)).flex_none().items_end().justify_center().test_id("pk-ticked").child(note_line(move || {
            let q = pk_q.get();
            let n = if picker::is_local(q.trim()) { pk_ticked.with(|t| t.len()) + o.entries().with(|e| e.len()) } else { w.live.pk.ticks.with(|t| t.len()) };
            SharedString::from(if is_quick(w, &q) {
                "new server".to_string()
            } else if n > 0 {
                format!("{n} ticked")
            } else {
                String::new()
            })
        }, NoteTone::Hint)))
}

/// Which section of the start list shows; only there.
fn section_bar(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q(), w.pk.opt());
    let on_start = computed(move || pk_q.with(|q| q.trim().is_empty()) && !o.quick().get());
    dynamic(move || {
        if !on_start.get() {
            return view();
        }
        let items = vec![
            segment(Section::All, "All", "pk-section-all"),
            segment(Section::Recent, "Recent", "pk-section-recent"),
            segment(Section::Files, "Files", "pk-section-files"),
            segment(Section::Shell, "Terminal & Browser", "pk-section-shell"),
            segment(Section::Servers, "Servers", "pk-section-servers"),
            segment(Section::Android, "Android", "pk-section-android"),
        ];
        view()
            .flex_none()
            .px_3p5()
            .pt_2()
            .child(dropdown("Section", "pk-section", items).width(size::NAME_W).value(move || w.pk.section().get()).on_change(move |s| w.pk.apply(Pick::Section(s))))
    })
}

/// The field: a path, a glob, a Device's path, or user@host.
/// Not a `kit` field: the picker's one query field, mono and `text_sm`, in its own framed box.
fn path_field(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q(), w.pk.opt());
    input()
        .flex_1()
        .font_family(crate::kit::mono_family())
        .text_sm()
        // Quick Connect: what to type, in place of a line saying it.
        .placeholder(move || if o.quick().get() { "user@host[:port][:/path]".to_string() } else { "Open a file, folder, *.log or user@host:/path".to_string() })
        .label("Path or user@host:/path")
        .value(move || pk_q.get())
        .on_change(move |s: &str| {
            // Typing leaves the chosen section: the start list is back to All.
            if pk_q.with_untracked(|q| q != s) {
                w.pk.apply(Pick::Section(Section::All));
            }
            w.pk.apply(Pick::Q(s.to_string()));
            o.apply(Choice::Pop(None));
        })
        .on_submit(move |q: &str| {
            if is_quick(w, q) {
                quick_go(w, q);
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
