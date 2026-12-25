//! The form itself: its constants, draft helpers, sections and head.

use crate::devices::settings::adb_section;
use crate::devices::settings::adb_server_part;
use crate::devices::settings::adb_server_shape;
use crate::devices::settings::address;
use crate::devices::settings::agents;
use crate::devices::settings::browser_section;
use crate::devices::settings::connect_with;
use crate::devices::settings::draft_field;
use crate::devices::settings::keepalive;
use crate::devices::settings::logcat_defaults;
use crate::devices::settings::port_forwards;
use crate::devices::settings::refresh;
use crate::devices::settings::remove;
use crate::devices::settings::save;
use crate::devices::settings::tags;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use log_core::device::Device;
use log_core::device::Invalid;
use log_core::device::Kind;
use log_core::device::Store;
use nsh_base::theme;
use super::route;
use super::sign_in;
use super::super::{Conn, Devs, FormError};
use super::super::form_index::Nav;
use super::test_foot;
use super::fields::focus_field;
use super::fields::region;

/// The "add a tag" field: about 15 characters, no token for it.
pub(super) const TAG_INPUT_W: f32 = 120.0;
/// The form's measure: a line of help reads in one go, as on the Settings page.
pub(super) const FORM_MAX_W: f32 = 640.0;
/// The page's side padding, wider than `sp::SECTION` so the form sits in from the tab's edge.
pub(super) const PAGE_PAD_X: f32 = 28.0;
/// Space above each section (and the page's top and bottom): between
/// `sp::XXL` and `sp::XXXL`, kept as it was.
pub(super) const SECTION_TOP: f32 = 18.0;
/// The form scrolls to a part once it is laid out.
pub(super) const REVEAL_WAIT_MS: u64 = 30;

/// The key of the Add Device dialog's draft in `w.dev.drafts`. A saved Device cannot have it:
/// `Store::put` refuses a blank name, so `w.dev.get(ADDING)` is always `None`.
pub const ADDING: &str = "";

/// Where the form is: on a Device's tab (it edits a saved Device) or in the Add Device dialog.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Edit,
    Create,
}

/// Whether the form of `key` is on screen: a Device's Settings (its tab is on Settings) or the
/// Add Device dialog.
pub(in crate::devices) fn form_shown(w: Ws, key: &str) -> bool {
    if key == ADDING {
        w.dev.adding.with_untracked(|a| a.is_some())
    } else {
        w.dev.get(key).is_some() && w.dev.rt_with(key, |rt| rt.view) == crate::devices::View::Settings
    }
}

/// The draft of `name`'s form (the saved Device until something is changed).
pub(in crate::devices) fn draft(w: Ws, name: &str) -> Option<Device> {
    w.dev.drafts.with(|m| m.get(name).cloned()).or_else(|| w.dev.get(name))
}

pub(in crate::devices) fn edit(w: Ws, name: &str, f: impl FnOnce(&mut Device)) {
    let Some(mut d) = draft(w, name) else { return };
    f(&mut d);
    // What is not wrong any more is not said any more; what names no field goes with any edit.
    if w.dev.form_error.with_untracked(|e| e.as_ref().is_some_and(|e| e.key == name)) {
        let mut now = Store::reach_problems(&d);
        now.extend(Store::missing_key(&d));
        keep_problems(w, name, |p| p.field.is_some() && now.contains(p));
    }
    w.dev.drafts.update(|m| {
        m.insert(name.to_string(), d);
    });
}

/// Typing in the field `id` of the form of `key` takes its message away.
pub(super) fn clear_field(w: Ws, key: &str, id: &str) {
    keep_problems(w, key, |p| p.field != Some(id));
}

/// Drops the problems of the form of `key` that `keep` does not want.
fn keep_problems(w: Ws, key: &str, keep: impl Fn(&Invalid) -> bool) {
    let Some(mut said) = w.dev.form_error.get_untracked() else { return };
    if said.key != key {
        return;
    }
    let before = said.problems.len();
    said.problems.retain(|p| keep(p));
    if said.problems.len() != before {
        w.dev.form_error.set((!said.problems.is_empty()).then_some(said));
    }
}

/// Whether `d` can be saved from the form of `key` (a Device's saved name, or [`ADDING`]): when it
/// cannot, each field that is wrong says why under it, the foot counts them and the first takes the
/// focus. The same rules as `Store::put_from`, which asks them again, and the key file's.
pub(in crate::devices) fn check(w: Ws, key: &str, d: &Device) -> bool {
    refuse(w, key, d, Store::load().problems(key, d))
}

/// [`check`] for what a Test needs: where to reach the Device (a host, a user, a port), not a name.
pub(in crate::devices) fn check_reach(w: Ws, key: &str, d: &Device) -> bool {
    refuse(w, key, d, Store::reach_problems(d))
}

/// The fields in the order the form shows them; any other keeps the order the rules gave it.
const FIELD_ORDER: [&str; 12] = ["set-host", "set-user", "set-port", "set-agent-socket", "set-key", "set-route-menu", "set-proxy-host", "set-proxy-port", "set-proxy-command", "set-keepalive", "set-keepalive-missed", "set-forwards"];

fn refuse(w: Ws, key: &str, d: &Device, mut problems: Vec<Invalid>) -> bool {
    problems.extend(Store::missing_key(d));
    if problems.is_empty() {
        return true;
    }
    problems.sort_by_key(|p| p.field.and_then(|f| FIELD_ORDER.iter().position(|o| *o == f)).unwrap_or(FIELD_ORDER.len()));
    let first = problems[0].field;
    w.dev.form_error.set(Some(FormError { key: key.to_string(), problems }));
    let target = match first {
        Some("set-forwards") => d.forwards.iter().enumerate().find(|(_, f)| f.problem().is_some()).map(|(i, f)| {
            let part = if f.bind_port == 0 { "bind-port" } else if f.dest_host.trim().is_empty() { "dest-host" } else { "dest-port" };
            format!("set-fwd-{i}-{part}")
        }),
        first => first.map(str::to_string),
    };
    if let Some(target) = target {
        let key = key.to_string();
        // Once what lies over the form (the name dialog) is gone and the lines are laid out.
        w.root.run(|| set_timeout(std::time::Duration::from_millis(REVEAL_WAIT_MS), move || focus_field(&key, &target)));
    }
    false
}

/// An SSH Host still holding `user@host:port` or `ssh …` (Enter or a button before the field was
/// left) is taken apart before the form is used.
pub(in crate::devices) fn split_host(w: Ws, key: &str) {
    if let Some(d) = draft(w, key).filter(|d| d.kind == Kind::Ssh) {
        crate::devices::ssh_fill::take_address(w, key, &d.host);
    }
}

/// A Port field's text as a port: digits only, from 1 to 65535. Anything else is 0, which the
/// form refuses with its Port message (never a port the user did not type).
pub(in crate::devices) fn port_of(s: &str) -> u16 {
    let s = s.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return 0;
    }
    s.parse().unwrap_or(0)
}

/// A section's heading, with a form-index anchor. It has no grey line under it: a line is added only where it tells the user
/// something they would otherwise get wrong.
pub(super) fn section(title: &str) -> View {
    section_with(title, None)
}

/// [`section`] with a button at the end of the heading's line.
pub(super) fn section_with(title: &str, action: Option<View>) -> View {
    section_anchored(title, section_head(title.to_string(), action))
}

/// [`section`] whose heading `head` may change its words: the section index knows it by `key`.
pub(super) fn section_anchored(key: &str, head: impl IntoElement) -> View {
    let v = view().gap_0p5().pt(px(SECTION_TOP)).pb_2().child(head);
    // The section index scrolls to it by its key.
    crate::devices::form_index::anchor(key, v)
}

/// Device Settings, on a Device's tab: the section index at the left, the sections in a
/// scrolling page with Source and Remove at the end, and under both the foot bar (Test, Revert,
/// Save).
pub fn form(w: Ws, name: String) -> View {
    let nav = Nav::new(SECTION_TOP);
    let index = nav.index(w, &name);
    let (seen, sized, filled) = (nav.clone(), nav.clone(), nav.clone());
    let foot = foot_bar(w, &name);
    let page = view().flex_1().min_h(px(0.0)).flex_row().child(index).child(
        scroll()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .test_id("dev-settings-body")
            .element_ref(&nav.scroller())
            .on_layout(move |b: &Bounds<Points>| sized.viewport(b.size.height.0))
            .on_scroll(move |e: &ScrollEvent| seen.scrolled(e))
            .child(view().max_w(px(FORM_MAX_W)).px(px(PAGE_PAD_X)).py(px(SECTION_TOP)).on_layout(move |b: &Bounds<Points>| filled.content(b.size.height.0)).child(sections(w, name, Mode::Edit, &nav))),
    );
    view().flex_1().min_h(px(0.0)).bg(theme().background).test_id("dev-settings").child(page).child(foot)
}

/// The form's sections, the same in both places (`mode` says only what frames them). `key` is the
/// Device's saved name, or [`ADDING`] for the Add Device dialog. A press on a segment, a box or a
/// switch makes again only the [`region`] it changes, so the control pressed, the focus and the
/// scroll offset stay; all below Connect with is made again when the kind (ADB: also its adb
/// server) changes. The sections register with `nav` (the host's section index) each time.
pub fn sections(w: Ws, name: String, mode: Mode, nav: &Nav) -> impl IntoElement {
    let nav = nav.clone();
    let Some(d) = untracked(|| draft(w, &name)) else { return view() };
    let v = view().gap_1();
    // On a Device's tab the head (name, Rename…) scrolls with the form; the dialog's is its own.
    let v = if mode == Mode::Edit { head(v, w, &name).child(apply_note(w, &name)) } else { v };
    let v = connect_with(v, w, &name, &d);
    let n = name.clone();
    let shape = move |d: &Device| {
        // Which adb server it goes through, not its address: a keystroke in the address changes nothing here.
        let adb = (d.kind == Kind::Adb).then(|| {
            let others: Vec<String> = w.dev.list.with(|l| l.iter().filter(|o| o.kind == Kind::Ssh && o.name != n).map(|o| o.name.clone()).collect());
            (others, adb_server_shape(&d.adb_server))
        });
        (d.kind, adb)
    };
    let n = name.clone();
    v.child(region(w, &name, shape, move |d| nav.collect(|| body(w, &n, d, mode))))
}

/// Whether `name` is connected with changes not yet in effect: unsaved ones, or ones saved since
/// its connect started.
fn changes_wait(devs: Devs, name: &str) -> bool {
    let Some(saved) = devs.get(name) else { return false };
    let draft = devs.drafts.with(|m| m.get(name).cloned());
    devs.rt_with(name, |rt| {
        let used = rt.connected_with.as_deref().unwrap_or(&saved);
        rt.conn == Conn::On && [Some(&saved), draft.as_ref()].into_iter().flatten().any(|d| used.connection_settings() != d.connection_settings())
    })
}

/// The line that says a change waits for a connect, while one does; it keeps its height, so the form does not move.
fn apply_note(w: Ws, name: &str) -> View {
    let n = name.to_string();
    let waits = computed(move || changes_wait(w.dev, &n));
    message_slot("dev-apply", || None, move || waits.get().then(|| ("Changes apply on the next connect".to_string(), NoteTone::Hint.color(), Some("dev-apply-note"))))
}

pub(super) fn body(w: Ws, name: &str, d: Device, mode: Mode) -> View {
    let n = name.to_string();
    let v = view().gap_1();
    let mut v = address(v, w, &n, &d);
    match d.kind {
        Kind::Ssh => v = port_forwards(keepalive(route(sign_in(v, w, &n, &d), w, &n), w, &n), w, &n),
        Kind::Telnet => {
            v = v
                .child(section("Log command"))
                .child(draft_field(w, &n, "Command", "set-log-command", true, |d| d.log_command.clone(), |d, s| d.log_command = s.to_string()))
                .child(note("Telnet sends the password and every line unencrypted. Use it only on a network you trust.", NoteTone::Warn).mt_1p5());
        }
        // Its program (Open a browser is under the address).
        Kind::Browser => v = browser_section(v, w, &n),
        // Which device (what adb sees, pairing, by hand), the adb server that sees it, and its Logcat's defaults.
        Kind::Adb => v = logcat_defaults(adb_server_part(adb_section(v, w, &n), w, &n), w, &n),
        // All of it is its address: the port and the speed.
        Kind::Serial => {}
    }

    // A Device not saved yet: the name dialog asks its Tags and Agents, and it has no Source or Remove.
    if mode == Mode::Create {
        return v;
    }
    // Device: Tags, Agents.
    v = agents(tags(v, w, &n), w, &n, mode);
    // Where it came from, and Remove.
    let v = v.child(region(w, &n, |d| d.imported.clone(), {
        let n = n.clone();
        move |d| {
            let Some(alias) = d.imported else { return view() };
            let nr = n.clone();
            view().gap_1().child(section("Source")).child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2p5()
                    .child(ui(format!("Imported from ~/.ssh/config · Host {alias}")).text_color(theme().fg_2()))
                    .child(btn("Refresh from config", "set-refresh-config").on_press(move || refresh(w, &nr))),
            )
        }
    }));
    remove(v, w, &n)
}

/// Head: the Device's name and Rename…, which turns the name into a field.
pub(super) fn head(v: View, w: Ws, n: &str) -> View {
    use crate::devices::name_dialog;
    let (name, back) = (n.to_string(), n.to_string());
    let editing = computed({
        let name = name.clone();
        move || name_dialog::renaming(w, &name)
    });
    let title = view().flex_1().min_w(px(0.0)).child(dynamic({
        let name = name.clone();
        move || if editing.get() { name_dialog::head_field(w) } else { view().child(heading(format!("{name} · Settings"))) }
    }));
    let rename = view().flex_none().child(when(move || !editing.get(), move || {
        let (n, me) = (name.clone(), element_ref());
        name_dialog::focus_after(w, &name, me);
        btn("Rename…", "set-rename").face().on_press(move || name_dialog::rename(w, &n)).focusable(true).element_ref(&me)
    }));
    v.child(
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(region(w, n, |d| d.kind, |d| view().child(icon(crate::devices::dock::kind_icon(d.kind), size::ICON_LG).text_color(theme().muted_foreground))))
            .child(title)
            .child(region(w, n, |d| d.kind, move |d| {
                let back = back.clone();
                btn(if d.kind.has_shell() { "Back to Shell" } else { "Back" }, "set-back").icon(Lucide::ArrowLeft).on_press(move || w.dev.update(&back, |rt| rt.view = crate::devices::View::Shell))
            }))
            .child(rename),
    )
}

/// The foot bar of Device Settings: Test and what it says at the left, Revert and Save at the
/// right. Its own `dynamic`, so a keystroke runs only this small row (and only when `changed`
/// flips), not the form.
fn foot_bar(w: Ws, n: &str) -> View {
    let name = n.to_string();
    let changed = computed({
        let name = name.clone();
        move || w.dev.get(&name) != draft(w, &name)
    });
    // An ADB Device whose Logcat defaults are refused (Advanced…) is not saved.
    let blocked = computed({
        let name = name.clone();
        move || draft(w, &name).is_some_and(|d| d.kind.is_android() && crate::devices::logcat_advanced::blocked_by(&d.logcat_advanced, "", &[]).is_some())
    });
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .px(px(PAGE_PAD_X))
        .py_2p5()
        .border_t(px(1.0))
        .border_color(theme().border)
        .test_id("dev-settings-foot")
        .child(test_foot::test_and_status(w, n, "set-error"))
        .child(dynamic(move || {
            let changed = changed.get();
            let blocked = blocked.get();
            let (a, b) = (name.clone(), name.clone());
            view()
                .flex_none()
                .flex_row()
                .items_center()
                .gap_2()
                .child(if changed { btn("Revert", "set-revert").on_press(move || w.dev.drafts.update(|m| { m.remove(&a); })) } else { view() })
                .child(btn("Save", "set-save").primary(true).disabled(!changed || blocked).on_press(move || save(w, &b)))
        }))
}

/// Why the last Save, Add or Test of the form of `key` failed: one line, in the foot's status.
/// Where the fields say it under themselves, their count; else the message itself.
pub(super) fn error_line(w: Ws, key: &str, id: &str) -> View {
    let kind = untracked(|| draft(w, key)).map(|d| d.kind);
    let said = w.dev.form_error.with(|e| {
        e.as_ref().filter(|e| e.key == key).and_then(|e| {
            let slotted = matches!(kind, Some(Kind::Ssh | Kind::Telnet | Kind::Browser));
            let fields = if slotted { e.problems.iter().filter(|p| p.field.is_some_and(|f| FIELD_ORDER.contains(&f))).count() } else { 0 };
            match fields {
                0 => e.problems.first().map(|p| p.message.clone()),
                1 => Some("1 field needs attention".to_string()),
                n => Some(format!("{n} fields need attention")),
            }
        })
    });
    match said {
        Some(t) => view().min_w(px(0.0)).test_id(id).child(note_line(t.clone(), NoteTone::Error).flex_shrink(1.0).min_w(px(0.0)).tooltip(crate::kit::overlay::tip_wrapped(t))),
        None => view(),
    }
}
