//! The picker's dialog: its lengths, the field bar over the list, the list and the foot.

use nsh_icon_lucide::Lucide;
use crate::kit::*;
use nsh_base::theme;
use crate::files::paths as picker;
use crate::files::paths::Recent;
use crate::ws::*;
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use super::*;

// ----- the picker's own lengths ---------------------------------------------------
// One of a kind to the picker; each says why it is not a `kit` token.

/// The dialog: wide enough for a long path and the sentence.
pub(crate) const DIALOG_W: f32 = 680.0; // token-ok: the picker's own dialog width
/// A fixed height: the list takes what the field, Options and the foot leave.
const DIALOG_H: f32 = 480.0; // token-ok: the picker's own fixed dialog height
/// From the window's top to the dialog.
pub(crate) const DIALOG_TOP: f32 = 72.0; // token-ok: the picker's own place in the window
/// The field bar: a field with `sp::LG` above and below it.
const FIELD_BAR_H: f32 = size::FIELD_H + 2.0 * sp::LG;
/// The foot: a go button with `sp::LG` above and below it.
pub(crate) const FOOT_H: f32 = size::SMALL_BAR_H + 2.0 * sp::LG;
/// A choice's menu: its width, and its bottom just over the foot's buttons.
pub(crate) const MENU_W: f32 = 300.0; // token-ok: wide enough for a choice and its hint
/// The label column of Options' rows ("Read", "Into", "File names").
pub(crate) const LABEL_W: f32 = 96.0; // token-ok: the widest Options label
/// The Name fields: the new Log Space's, and each file's.
pub(crate) const SPACE_NAME_W: f32 = 220.0; // token-ok: a Log Space name field
pub(crate) const FILE_NAME_W: f32 = 170.0; // token-ok: a file name field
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
const TICKED_W: f32 = 72.0; // token-ok: room for "new server" and "999 ticked"
/// The go button keeps one width for Open, Follow and Copy (ticket 20).
pub(crate) const GO_MIN_W: f32 = 92.0; // token-ok: "Follow ⏎" with its padding
/// The inner padding of the Options and Back buttons and of the segments.
pub(crate) const TIGHT_PAD: f32 = 9.0; // token-ok: the picker's compact buttons
/// The Options button's sliders icon, a little under `size::ICON`.
pub(crate) const OPTIONS_ICON: f32 = 13.0;

// ----- the picker ------------------------------------------------------------------

/// The picker's box: the field bar, the list, Options and the sentence.
pub(super) fn picker_dialog(w: Ws) -> View {
    view()
        .w(px(DIALOG_W))
        // A fixed height: the list takes what the input, Options and the
        // sentence leave, and a choice's menu over it stays inside.
        .h(px(DIALOG_H))
        .rounded(theme().radius) // the Theme's `radius` (0.625rem: the dialogs' corners)
        .border_1()
        .border_color(theme().border)
        .bg(theme().background)
        .overflow_hidden()
        .relative()
        .label("Open")
        .test_id("picker")
        .on_press(|| {})
        .child(field_bar(w))
        .child(scroll().flex_1().min_h(px(0.0)).child(picker_list(w)))
        .child(options_panel(w))
        .child(picker_foot(w))
}

/// Back, the field, and how many are ticked.
fn field_bar(w: Ws) -> View {
    let (pk_q, pk_ticked, o) = (w.pk.q, w.pk.ticked, w.pk.opt);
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
            let can = !pk_q.get().trim().is_empty() || o.quick.get();
            let b = view()
                .h(px(size::SMALL_BAR_H))
                .flex_none()
                .flex_row()
                .items_center()
                .gap_1()
                .pl_1p5()
                .pr(px(TIGHT_PAD))
                .rounded_md()
                .border_1()
                .border_color(theme().border)
                .bg(theme().background)
                .label("Back")
                .child(icon(Lucide::ArrowLeft, size::ICON).text_color(theme().fg_2()))
                .child(ui("Back").text_xs().text_color(theme().fg_2()));
            if can {
                b.cursor_pointer().hover_bg().test_id("pk-back").on_press(move || go_back(w))
            } else {
                b.opacity(alpha::DISABLED).test_id("pk-back-off")
            }
        }))
        // The field: framed, and its frame turns accent while typed in.
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .h(px(size::FIELD_H))
                .flex_row()
                .items_center()
                .px_2p5()
                .rounded_md()
                .border_1()
                .border_color(theme().border)
                .bg(theme().background)
                .focus_within(|s| s.border_color(theme().primary))
                .child(path_field(w)),
        )
        .child(view().w(px(TICKED_W)).h(px(size::BTN_SM)).flex_none().items_end().justify_center().test_id("pk-ticked").child(ui(move || {
            let q = pk_q.get();
            let n = if picker::is_local(q.trim()) { pk_ticked.with(|t| t.len()) + o.entries.with(|e| e.len()) } else { w.live.pk.ticks.with(|t| t.len()) };
            SharedString::from(if is_quick(w, &q) {
                "new server".to_string()
            } else if n > 0 {
                format!("{n} ticked")
            } else {
                String::new()
            })
        })
        .text_xs()
        .text_color(theme().faint())))
}

/// The field: a path, a glob, a Device's path, or user@host.
fn path_field(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q, w.pk.opt);
    input()
        .flex_1()
        .font_family(crate::kit::mono_family())
        .text_sm()
        // Quick Connect: what to type, in place of a line saying it.
        .placeholder(move || if o.quick.get() { "user@host[:port][:/path]".to_string() } else { "Open a file, folder, *.log or user@host:/path".to_string() })
        .label("Path or user@host:/path")
        .value(pk_q)
        .on_change(move |s: &str| {
            pk_q.set(s.to_string());
            o.pop.set(None);
        })
        .on_submit(move |q: &str| {
            if is_quick(w, q) {
                quick_go(w, q);
            } else if !o.quick.get_untracked() {
                crate::files::picker::actions::pk_go(w)
            }
        })
        .auto_focus(true)
        .element_ref(&w.pk.field)
        .test_id("pk-input")
}

/// The list for what is typed: the start, Quick Connect, a Device's or this Mac's files.
fn picker_list(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q, w.pk.opt);
    dynamic(move || {
        let q = pk_q.get();
        if q.trim().is_empty() && !o.quick.get() {
            return start_list(w);
        }
        // While Quick Connect is on, its list stays as the server is typed (ticket 20).
        if o.quick.get() || is_quick(w, &q) {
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
    let (pk_q, o) = (w.pk.q, w.pk.opt);
    let mode = computed(move || {
        let q = pk_q.get();
        if q.trim().is_empty() || o.quick.get() || is_quick(w, &q) {
            0u8
        } else if picker::is_local(q.trim()) {
            1
        } else {
            2
        }
    });
    let has_files = computed(move || !local_targets(w).is_empty() || (!o.follow_local.get() && !o.entries.with(|e| e.is_empty())));
    dynamic(move || {
        let m = mode.get();
        if !o.adv.get() || m == 0 || (m == 1 && !has_files.get()) {
            return view();
        }
        let inner = untracked(|| if m == 1 { local_options(w) } else { crate::live::picker::options(w) });
        view().flex_none().px_3p5().py_2p5().border_t(px(1.0)).border_color(theme().line_soft()).test_id("pk-options-panel").child(inner)
    })
}

/// The sentence of what Enter does, for what is typed.
fn picker_foot(w: Ws) -> impl IntoElement {
    let (pk_q, o) = (w.pk.q, w.pk.opt);
    // What the foot reads of the open Log Spaces, as memos: a Live batch writes
    // `w.spaces`, and the sentence only changes when these results do.
    let now = into_now(w);
    let can = computed(move || local_can(w));
    dynamic(move || {
        let q = pk_q.get();
        if q.trim().is_empty() {
            // The start list keeps the foot too: typing never takes 48 pt from the list (ticket 20).
            if o.quick.get() { quick_foot(w) } else { foot(sentence(Vec::new()), Vec::new()) }
        } else if o.quick.get() || is_quick(w, &q) {
            quick_foot(w)
        } else if crate::files::picker::actions::pk_local(w) {
            local_foot(w, now, can)
        } else {
            crate::live::picker::footer(w)
        }
    })
}
