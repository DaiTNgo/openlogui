//! The form itself: its constants, draft helpers, sections and head.

use crate::devices::settings::adb_section;
use crate::devices::settings::adb_server_part;
use crate::devices::settings::adb_server_shape;
use crate::devices::settings::address;
use crate::devices::settings::agents;
use crate::devices::settings::browser_section;
use crate::devices::settings::connect_with;
use crate::devices::settings::default_logs;
use crate::devices::settings::field;
use crate::devices::settings::keepalive;
use crate::devices::settings::port_forwards;
use crate::devices::settings::refresh;
use crate::devices::settings::remove;
use crate::devices::settings::save;
use crate::devices::settings::tags;
use crate::devices::settings::variables;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::AgentChoice;
use log_core::device::Device;
use log_core::device::Invalid;
use log_core::device::Kind;
use log_core::device::Store;
use nsh_base::theme;
use super::route;
use super::sign_in;
use super::super::FormError;
use super::super::form_index::Nav;
use super::test_foot;

/// The "add a tag" field: about 15 characters, no token for it.
pub(super) const TAG_INPUT_W: f32 = 120.0;
/// The form's measure: a line of help reads in one go, as on the Settings page.
pub(super) const FORM_MAX_W: f32 = 640.0;
/// The page's side padding, wider than `sp::SECTION` so the form sits in from the tab's edge.
pub(super) const PAGE_PAD_X: f32 = 28.0;
/// Space above each section (and the page's top and bottom): between
/// `sp::XXL` and `sp::XXXL`, kept as it was.
pub(super) const SECTION_TOP: f32 = 18.0;
/// The close mark of a tag chip, a notch under `size::ICON_XS` to sit inside its 22 pt pill.
pub(super) const TAG_X: f32 = 9.0;
/// One line of hint text (`text_xs()`) with its leading. The sign-in note holds at least one
/// line under its top gap, so a note that wraps can push what follows, never the other way.
pub(super) const HINT_LINE_H: f32 = 17.0;
/// The Variables field shows about three `name = value` lines before it grows.
pub(super) const VARS_MIN_H: f32 = 64.0;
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
    // What it said was wrong is not any more said once the form is edited.
    if w.dev.form_error.with_untracked(|e| e.as_ref().is_some_and(|e| e.key == name)) {
        w.dev.form_error.set(None);
    }
    w.dev.drafts.update(|m| {
        m.insert(name.to_string(), d);
    });
}

/// Whether `d` can be saved from the form of `key` (a Device's saved name, or [`ADDING`]): when it
/// cannot, the form says why on its error line and outlines the field it is about. The same
/// rules as `Store::put_from`, which asks them again.
pub(in crate::devices) fn check(w: Ws, key: &str, d: &Device) -> bool {
    refuse(w, key, Store::load().validate(key, d))
}

/// Whether `checked` passed; when not, the form of `key` says why and outlines the field.
pub(super) fn refuse(w: Ws, key: &str, checked: Result<(), Invalid>) -> bool {
    match checked {
        Ok(()) => true,
        Err(e) => {
            w.dev.form_error.set(Some(FormError { key: key.to_string(), text: e.message, field: e.field }));
            false
        }
    }
}

/// [`check`] for what a Test needs: where to reach the Device (a host, a user, a port), not a name.
pub(in crate::devices) fn check_reach(w: Ws, key: &str, d: &Device) -> bool {
    refuse(w, key, Store::validate_reach(d))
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

/// Kept: `text_sm` foreground with a form-index anchor, unlike `start::section` (faint caps + rule) or `kit::section_cap`.
/// A section's heading. It has no grey line under it: a line is added only where it tells the user
/// something they would otherwise get wrong ([`section_help`]).
pub(super) fn section(title: &str) -> View {
    let v = view()
        .gap_0p5()
        .pt(px(SECTION_TOP))
        .pb_2()
        .child(ui(title.to_string()).text_sm().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground));
    // The section index scrolls to it by its title.
    crate::devices::form_index::anchor(title, v)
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

/// The form's sections, the same in both places (`mode` says only what frames them): made again
/// when the Device, its kind, the sign-in, the tags, the Jump Servers to choose from or Allow
/// devices change. `key` is the Device's saved name, or [`ADDING`] for the Add Device dialog. The
/// sections register with `nav` (the host's section index) each time they are made.
pub fn sections(w: Ws, name: String, mode: Mode, nav: &Nav) -> impl IntoElement {
    let nav = nav.clone();
    let n = name.clone();
    // Made again when the Device, its kind, the sign-in, the tags, the Jump
    // Servers to choose from or Allow devices change. Not on a keystroke:
    // fields keep what is typed in their own signals and follow the draft
    // through an effect, the head follows `changed`, the route line follows
    // the draft.
    let shape = computed(move || {
        let others: Vec<String> = w.dev.list.with(|l| l.iter().filter(|o| o.kind == Kind::Ssh && o.name != n).map(|o| o.name.clone()).collect());
        let allowed = w.set.prefs().with(|p| p.switch(log_core::prefs::MCP_DEVICES));
        // Which adb server it goes through, not its address: a keystroke in the address changes nothing here.
        draft(w, &n).map(|d| (d.kind, d.sign_in, d.asks, d.agents, d.jump.clone(), d.tags.clone(), d.imported.clone(), others, allowed, d.route_choice(), d.proxy.as_ref().map(|p| p.kind), (AgentChoice::of(&d.agent), d.forwards.iter().map(|f| f.kind).collect::<Vec<_>>(), adb_server_shape(&d.adb_server))))
    });
    let n = name.clone();
    dynamic(move || {
        let _ = shape.get();
        // The draft, the list and the prefs are read untracked: only `shape` makes this run again.
        untracked(|| {
            let Some(d) = draft(w, &n) else { return view() };
            nav.collect(|| body(w, &n, d, mode))
        })
    })
}

pub(super) fn body(w: Ws, name: &str, d: Device, mode: Mode) -> View {
    let n = name.to_string();
    let v = view().gap_1();
    // On a Device's tab the head (name, Rename…) scrolls with the form; the dialog's is its own.
    let v = if mode == Mode::Edit { head(v, w, &n, &d) } else { v };
    let v = connect_with(v, w, &n, &d);
    let v = if d.kind == Kind::Adb { adb_server_part(v, w, &n) } else { v };
    let mut v = address(v, w, &n, &d);
    if d.kind == Kind::Ssh {
        v = port_forwards(keepalive(route(sign_in(v, w, &n, &d), w, &n, &d), w, &n), w, &n, &d);
    }
    if d.kind == Kind::Telnet {
        v = v
            .child(section("Log command"))
            .child(field(w, &n, "Command", "set-log-command", true, |d| d.log_command.clone(), |d, s| d.log_command = s.to_string()))
            .child(text("Telnet sends the password and every line unencrypted. Use it only on a network you trust.").font_family(sans()).text_xs().text_color(theme().warn_text()).pt_1p5());
    }

    // A Browser: its program, Open a browser and Test. It has no logs to default to, nor Terminal Commands to fill.
    if d.kind == Kind::Browser {
        v = browser_section(v, w, &n);
    }
    // ADB: the devices adb sees, Pair with code…, and its Logcat's defaults.
    if d.kind == Kind::Adb {
        v = adb_section(v, w, &n);
    }

    // Default Logs and Variables: a Browser has no logs to default to, nor Terminal Commands to fill.
    if d.kind != Kind::Browser {
        v = default_logs(v, w, &n);
        v = variables(v, w, &n);
    }
    v = tags(v, w, &n, &d);

    // Where it came from, and Remove: a Device not saved yet has neither.
    if mode == Mode::Create {
        return agents(v, w, &n, &d, mode);
    }
    if let Some(alias) = &d.imported {
        let nr = n.clone();
        v = v.child(section("Source")).child(
            view()
                .flex_row()
                .items_center()
                .gap_2p5()
                .child(ui(format!("Imported from ~/.ssh/config · Host {alias}")).text_color(theme().fg_2()))
                .child(crate::devices::tab::button("Refresh from config", "set-refresh-config", false, move || refresh(w, &nr))),
        );
    }
    remove(agents(v, w, &n, &d, mode), w, &n)
}

/// Head: the Device's name and Rename….
pub(super) fn head(v: View, w: Ws, n: &str, d: &Device) -> View {
    let (name, kind) = (n.to_string(), d.kind);
    v.child(
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(icon(crate::devices::dock::kind_icon(kind), size::ICON_LG).text_color(theme().muted_foreground))
            .child(ui(format!("{} · Settings", name)).flex_1().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground))
            .child(crate::devices::tab::button("Rename…", "set-rename", false, move || crate::devices::name_dialog::rename(w, &name))),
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
        move || draft(w, &name).is_some_and(|d| d.kind == Kind::Adb && crate::devices::logcat_advanced::blocked_by(&d.logcat_advanced, "", &d.apps()).is_some())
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
                .flex_row()
                .items_center()
                .gap_2()
                .child(if changed { crate::devices::tab::button("Revert", "set-revert", false, move || w.dev.drafts.update(|m| { m.remove(&a); })) } else { view() })
                .child(crate::devices::tab::button("Save", "set-save", changed && !blocked, move || save(w, &b)))
        }))
}

/// Why the last Save, Add or Test of the form of `key` failed ("Enter an address"): one line, in
/// the foot's status, that an edit of the form clears.
pub(super) fn error_line(w: Ws, key: &str, id: &str) -> View {
    let (key, id) = (key.to_string(), id.to_string());
    let said = w.dev.form_error.with(|e| e.as_ref().filter(|e| e.key == key).map(|e| e.text.clone()));
    match said {
        Some(t) => view().min_w(px(0.0)).test_id(&id).child(text(t).font_family(sans()).text_xs().truncate().text_color(theme().destructive)),
        None => view(),
    }
}
