//! Device Settings, opened and closed by the gear of the Device tab's
//! status bar: Connect with (SSH, ADB, Serial, Telnet, Browser), Address, Sign in,
//! Route (a Jump Server), Default Logs, Variables (its Device Variables),
//! Tags (no Device Group), where it came from, Agents (may an agent use it over MCP), and Remove. The form
//! edits a draft; Save writes it. A Browser has, instead of Sign in, Route,
//! Default Logs and Variables, its port, the browser program, "Open a
//! browser" and Test (`browser`).

mod adb_server;
mod fields;
mod connect;
mod test_row;
mod sign_in;
mod forwards;
mod route;
mod meta;
mod adb;
mod pair;
mod logcat;

pub use adb_server::*;
pub(in crate::devices) use fields::segments;
pub use fields::*;
pub use connect::*;
pub use test_row::*;
pub use sign_in::*;
pub use forwards::*;
pub use route::*;
pub use meta::*;
pub use adb::*;
pub use pair::*;
pub use logcat::*;

use nsh_icon_lucide::Lucide;
use super::FormError;
use super::browser::{self, Note};
use super::form_index::Nav;
use log_core::device::{AgentChoice, AdbHost, Device, Invalid, RouteChoice, Kind, SignIn, Store, free_name_by, not_kept_text, parse_vars, vars_text};
use crate::kit::*;
use nsh_base::{SelectEntry, SelectEvent, SelectItem, SelectValue, select, theme};
use crate::ws::*;
use log_core::remote::server::{AgentSocket, Forward, ForwardKind, ProxyKind};
use nsh_core::element::input;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use nsh_core::{AccessibilityRole, AccessibilityState, Checked};

/// The "add a tag" field: about 15 characters, no token for it.
const TAG_INPUT_W: f32 = 120.0;
/// The form's measure: a line of help reads in one go, as on the Settings page.
const FORM_MAX_W: f32 = 640.0;
/// The page's side padding, wider than `sp::SECTION` so the form sits in from the tab's edge.
const PAGE_PAD_X: f32 = 28.0;
/// Space above each section (and the page's top and bottom): between
/// `sp::XXL` and `sp::XXXL`, kept as it was.
const SECTION_TOP: f32 = 18.0;
/// The close mark of a tag chip, a notch under `size::ICON_XS` to sit inside its 22 pt pill.
const TAG_X: f32 = 9.0;
/// One line of hint text (`text_xs()`) with its leading. The sign-in note holds at least one
/// line under its top gap, so a note that wraps can push what follows, never the other way.
const HINT_LINE_H: f32 = 17.0;
/// The Variables field shows about three `name = value` lines before it grows.
const VARS_MIN_H: f32 = 64.0;
/// The form scrolls to a part once it is laid out.
const REVEAL_WAIT_MS: u64 = 30;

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
pub(super) fn form_shown(w: Ws, key: &str) -> bool {
    if key == ADDING {
        w.dev.adding.with_untracked(|a| a.is_some())
    } else {
        w.dev.get(key).is_some() && w.dev.rt_with(key, |rt| rt.view) == super::View::Settings
    }
}

/// The draft of `name`'s form (the saved Device until something is changed).
pub(super) fn draft(w: Ws, name: &str) -> Option<Device> {
    w.dev.drafts.with(|m| m.get(name).cloned()).or_else(|| w.dev.get(name))
}

pub(super) fn edit(w: Ws, name: &str, f: impl FnOnce(&mut Device)) {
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
pub(super) fn check(w: Ws, key: &str, d: &Device) -> bool {
    refuse(w, key, Store::load().validate(key, d))
}

/// Whether `checked` passed; when not, the form of `key` says why and outlines the field.
fn refuse(w: Ws, key: &str, checked: Result<(), Invalid>) -> bool {
    match checked {
        Ok(()) => true,
        Err(e) => {
            w.dev.form_error.set(Some(FormError { key: key.to_string(), text: e.message, field: e.field }));
            false
        }
    }
}

/// [`check`] for what a Test needs: where to reach the Device (a host, a user, a port), not a name.
fn check_reach(w: Ws, key: &str, d: &Device) -> bool {
    refuse(w, key, Store::validate_reach(d))
}

/// A Port field's text as a port: digits only, from 1 to 65535. Anything else is 0, which the
/// form refuses with its Port message (never a port the user did not type).
pub(super) fn port_of(s: &str) -> u16 {
    let s = s.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return 0;
    }
    s.parse().unwrap_or(0)
}

/// Kept: `text_sm` foreground with a form-index anchor, unlike `start::section` (faint caps + rule) or `kit::section_cap`.
/// A section's heading. It has no grey line under it: a line is added only where it tells the user
/// something they would otherwise get wrong ([`section_help`]).
fn section(title: &str) -> View {
    let v = view()
        .gap_0p5()
        .pt(px(SECTION_TOP))
        .pb_2()
        .child(ui(title.to_string()).text_sm().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground));
    // The section index scrolls to it by its title.
    super::form_index::anchor(title, v)
}

/// Device Settings, on a Device's tab: the section index at the left, and the sections in a
/// scrolling page, with Save / Revert on top and Source and Remove at the end.
pub fn form(w: Ws, name: String) -> View {
    let nav = Nav::new(SECTION_TOP);
    let index = nav.index(w, &name);
    let (seen, sized, filled) = (nav.clone(), nav.clone(), nav.clone());
    view().flex_1().min_h(px(0.0)).flex_row().bg(theme().background).test_id("dev-settings").child(index).child(
        scroll()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .test_id("dev-settings-body")
            .element_ref(&nav.scroller())
            .on_layout(move |b: &Bounds<Points>| sized.viewport(b.size.height.0))
            .on_scroll(move |e: &ScrollEvent| seen.scrolled(e))
            .child(view().max_w(px(FORM_MAX_W)).px(px(PAGE_PAD_X)).py(px(SECTION_TOP)).on_layout(move |b: &Bounds<Points>| filled.content(b.size.height.0)).child(sections(w, name, Mode::Edit, &nav))),
    )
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
        let allowed = w.set.prefs.with(|p| p.switch(crate::settings::prefs::MCP_DEVICES));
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

fn body(w: Ws, name: &str, d: Device, mode: Mode) -> View {
    let n = name.to_string();
    let v = view().gap_1();
    // On a Device's tab the head (Save / Revert) scrolls with the form; the dialog's is its own.
    let v = if mode == Mode::Edit { head(v, w, &n, &d) } else { v };
    let v = connect_with(v, w, &n, &d);
    let v = name_row(v, w, &n);
    let v = if d.kind == Kind::Adb { adb_server_part(v, w, &n) } else { v };
    let mut v = address(v, w, &n, &d);
    if d.kind == Kind::Ssh {
        v = port_forwards(keepalive(route(sign_in(v, w, &n, &d), w, &n, &d), w, &n), w, &n, &d);
        v = test_row(v, w, &n);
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
                .child(super::tab::button("Refresh from config", "set-refresh-config", false, move || refresh(w, &nr))),
        );
    }
    remove(agents(v, w, &n, &d, mode), w, &n)
}

/// Head: name and Save / Revert. Its own `dynamic`, so a keystroke runs only
/// this small row (and only when `changed` flips), not the form.
fn head(v: View, w: Ws, n: &str, d: &Device) -> View {
    let (name, kind) = (n.to_string(), d.kind);
    let changed = computed({
        let name = name.clone();
        move || w.dev.get(&name) != draft(w, &name)
    });
    // An ADB Device whose Logcat defaults are refused (Advanced…) is not saved.
    let blocked = computed({
        let name = name.clone();
        move || draft(w, &name).is_some_and(|d| d.kind == Kind::Adb && crate::live::logcat_advanced_ui::blocked_by(&d.logcat_advanced, "", &d.apps()).is_some())
    });
    v.child(dynamic(move || {
        let changed = changed.get();
        let blocked = blocked.get();
        let (a, b) = (name.clone(), name.clone());
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(icon(super::dock::kind_icon(kind), size::ICON_LG).text_color(theme().muted_foreground))
            .child(ui(format!("{} · Settings", name)).flex_1().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground))
            .child(error_line(w, &name, "set-error"))
            .child(if changed { super::tab::button("Revert", "set-revert", false, move || w.dev.drafts.update(|m| { m.remove(&a); })) } else { view() })
            .child(super::tab::button("Save", "set-save", changed && !blocked, move || save(w, &b)))
    }))
}

/// Why the last Save or Add of the form of `key` failed ("Enter an address"): one line, beside Save
/// (a Device's Settings) or Add (the dialog), that an edit of the form clears.
pub(super) fn error_line(w: Ws, key: &str, id: &str) -> impl IntoElement {
    let (key, id) = (key.to_string(), id.to_string());
    dynamic(move || {
        let said = w.dev.form_error.with(|e| e.as_ref().filter(|e| e.key == key).map(|e| e.text.clone()));
        match said {
            Some(t) => view().max_w(px(FORM_MAX_W)).test_id(&id).child(text(t).font_family(sans()).text_xs().text_color(theme().destructive)),
            None => view(),
        }
    })
}
