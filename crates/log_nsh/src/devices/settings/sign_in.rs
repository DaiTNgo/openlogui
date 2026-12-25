//! Device Settings: Sign in and Agents.

use crate::devices::settings::outlined;
use crate::devices::settings::slot;
use crate::devices::settings::draft_field;
use crate::devices::settings::field_hint;
use crate::devices::settings::section;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::AgentChoice;
use log_core::device::Device;
use log_core::device::SignIn;
use log_core::remote::server::AgentSocket;
use nsh_base::theme;
use super::form::draft;
use super::form::edit;
use super::fields::region;

/// The height of the pane under the ways: ssh-agent's, the tallest of the three.
const PANE_H: f32 = 130.0; // token-ok: the tallest Sign in variant's own height

/// Sign in (SSH): the way, its pane, and whether the device asks more.
pub(super) fn sign_in(v: View, w: Ws, n: &str, d: &Device) -> View {
    let ways = [SignIn::Agent, SignIn::Key, SignIn::Password].iter().map(|&s| segment(s, s.label(), format!("set-signin-{}", s.label().to_lowercase().replace(' ', "-")))).collect();
    let name = n.to_string();
    let (nv, way) = (n.to_string(), d.sign_in);
    let chosen = segments("Sign in", ways).value(move || draft(w, &nv).map_or(way, |d| d.sign_in)).on_change(move |s| edit(w, &name, |d| d.sign_in = s));
    let mut part = view().gap_1().child(chosen.self_start());
    // One pane, as tall as the tallest way's: choosing another moves nothing below it.
    let np = n.to_string();
    part = part.child(view().min_h(px(size::text_h(PANE_H))).test_id("set-signin-note").child(region(w, n, |d| d.sign_in, move |d| match d.sign_in {
        SignIn::Agent => agent_part(w, &np, &d),
        SignIn::Key => view()
            .pt_2()
            .gap_1()
            .child(crate::devices::ssh_fill::key_row(w, &np, draft_field(w, &np, "Key file", "set-key", true, |d| d.key_path.clone(), |d, s| d.key_path = s.to_string())))
            .child(slot(w, &np, &["set-key"], || Some(("If the key has a passphrase, the app asks for it when connecting.".to_string(), theme().hint(), None)))),
        SignIn::Password => view().pt_1p5().child(note("Asked when connecting; kept in the Keychain only if you say so there.", NoteTone::Hint)),
    })));
    let n2 = n.to_string();
    // One hint line; that it never reconnects by itself is said only while the switch is on.
    let line = region(w, n, |d| d.asks, |d| {
        view().child(note(if d.asks { "Never reconnects by itself: after a lost connection, press Retry." } else { "Such as a one-time code. Answers are never stored." }, NoteTone::Hint))
    });
    let label = "Device asks more questions after sign-in";
    let content = view()
        .flex_1()
        .min_w(px(0.0))
        .child(ui(label).text_color(theme().foreground))
        .child(view().test_id("set-asks-line").child(line));
    let (na, asks) = (n.to_string(), d.asks);
    part = part.child(switch(label, "set-asks").checked(computed(move || draft(w, &na).map_or(asks, |d| d.asks))).label(content).on_change(move |_| edit(w, &n2, |d| d.asks = !d.asks)).mt_2p5());
    v.child(section("Sign in")).child(outlined(w, n, "sign-in", part))
}

/// Sign in › ssh-agent: which agent (the choices of this OS, "Other socket…" with its path) and
/// "Use only this key" (a `.pub` path, with Browse… at `~/.ssh`, or a `SHA256:` fingerprint).
pub(super) fn agent_part(w: Ws, n: &str, d: &Device) -> View {
    let mut choices: Vec<AgentChoice> = AgentChoice::for_os(crate::files::paths::Platform::current()).to_vec();
    // An agent the form of this OS does not list (an import from another machine) stays seen.
    let now = AgentChoice::of(&d.agent);
    if !choices.contains(&now) {
        choices.push(now);
    }
    let items = choices
        .into_iter()
        .map(|c| segment(c, c.label(), format!("set-agent-{}", c.label().to_lowercase().trim_end_matches('…').trim().replace(' ', "-"))))
        .collect();
    let (name, nv) = (n.to_string(), n.to_string());
    let chosen = move || draft(w, &nv).map_or(now, |d| AgentChoice::of(&d.agent));
    let agent = segments("Agent", items).value(chosen).on_change(move |c: AgentChoice| edit(w, &name, |d| d.agent = c.socket(&d.agent)));
    let mut v = view().pt_2().gap_1().child(labelled("Agent", agent.self_start()));
    let ns = n.to_string();
    v = v.child(region(w, n, |d| AgentChoice::of(&d.agent) == AgentChoice::Other, move |d| {
        if AgentChoice::of(&d.agent) != AgentChoice::Other {
            return view();
        }
        view()
            .gap_1()
            .child(field_hint(
                w,
                &ns,
                "Socket",
                "set-agent-socket",
                true,
                "/path/to/agent.sock",
                |d| match &d.agent {
                    AgentSocket::Path(p) => p.clone(),
                    _ => String::new(),
                },
                |d, s| d.agent = AgentSocket::Path(s.to_string()),
            ))
            .child(slot(w, &ns, &["set-agent-socket"], || None))
    }));
    v.child(crate::devices::ssh_fill::preferred_key_row(
        w,
        n,
        field_hint(w, n, "Use only this key", "set-preferred-key", true, "~/.ssh/work.pub or SHA256:…", |d| d.preferred_key.clone(), |d, s| d.preferred_key = s.to_string()),
    ))
    .child(note("Empty: the app tries every key the agent holds.", NoteTone::Hint))
}

/// A number field's text as a number: digits only, anything else is 0, which the form refuses
/// with the field's range (never a number the user did not type).
pub(in crate::devices) fn number_of(s: &str) -> u32 {
    let s = s.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return 0;
    }
    s.parse().unwrap_or(0)
}
