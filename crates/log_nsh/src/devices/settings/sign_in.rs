//! Device Settings: Sign in and Agents.

use crate::devices::settings::outlined;
use crate::devices::settings::slot;
use crate::devices::settings::field;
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
use super::fields::segments;
use super::form::edit;

/// The height of the pane under the ways: ssh-agent's, the tallest of the three.
const PANE_H: f32 = 156.0; // token-ok: the tallest Sign in variant's own height

/// Sign in (SSH): the way, its pane, and whether the device asks more.
pub(super) fn sign_in(v: View, w: Ws, n: &str, d: &Device) -> View {
    let ways = [SignIn::Agent, SignIn::Key, SignIn::Password]
        .iter()
        .map(|&s| {
            let n = n.to_string();
            (s.label().to_string(), d.sign_in == s, format!("set-signin-{}", s.label().to_lowercase().replace(' ', "-")), Box::new(move || edit(w, &n, |d| d.sign_in = s)) as Box<dyn Fn()>)
        })
        .collect();
    let mut part = view().gap_1().child(segments(ways));
    // One pane, as tall as the tallest way's: choosing another moves nothing below it.
    part = part.child(view().min_h(px(PANE_H)).test_id("set-signin-note").child(match d.sign_in {
        SignIn::Agent => agent_part(w, n, d),
        SignIn::Key => view()
            .pt_2()
            .gap_1()
            .child(crate::devices::ssh_fill::key_row(w, n, field(w, n, "Key file", "set-key", true, |d| d.key_path.clone(), |d, s| d.key_path = s.to_string())))
            .child(slot(w, n, &["set-key"], || Some(("If the key has a passphrase, the app asks for it when connecting.".to_string(), theme().hint(), None)))),
        SignIn::Password => view().pt_1p5().child(text("Asked when connecting; kept in the Keychain only if you say so there.").font_family(sans()).text_xs().text_color(theme().hint())),
    }));
    let n2 = n.to_string();
    // Reconnecting by itself is the normal case and needs no words: only the switch on says that it stops.
    let (line, color) = if d.asks {
        ("Answers are never stored, so this device never reconnects by itself: after a lost connection it waits for you to press Retry.", theme().warn_text())
    } else {
        ("Such as a one-time code. Answers are never stored.", theme().hint())
    };
    let flip = press_of(move || edit(w, &n2, |d| d.asks = !d.asks));
    part = part.child(
        view()
            .flex_row()
            .items_center()
            .gap_2p5()
            .pt_2p5()
            .cursor_pointer()
            .test_id("set-asks")
            .on_press(run_of(&flip))
            .child(switch_in_row(d.asks, "Device asks more questions after sign-in", &flip))
            .child(view().flex_1().min_w(px(0.0)).child(ui("Device asks more questions after sign-in").text_color(theme().foreground)).child(view().test_id("set-asks-line").child(text(line).font_family(sans()).text_xs().text_color(color)))),
    );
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
        .map(|c| {
            let n = n.to_string();
            let id = format!("set-agent-{}", c.label().to_lowercase().trim_end_matches('…').trim().replace(' ', "-"));
            (c.label().to_string(), now == c, id, Box::new(move || edit(w, &n, |d| d.agent = c.socket(&d.agent))) as Box<dyn Fn()>)
        })
        .collect();
    let mut v = view().pt_2().gap_1().child(ui("Agent").text_color(theme().fg_2())).child(segments(items));
    if now == AgentChoice::Other {
        v = v.child(field_hint(
            w,
            n,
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
        .child(slot(w, n, &["set-agent-socket"], || None));
    }
    v.child(crate::devices::ssh_fill::preferred_key_row(
        w,
        n,
        field_hint(w, n, "Use only this key", "set-preferred-key", true, "~/.ssh/work.pub or SHA256:…", |d| d.preferred_key.clone(), |d, s| d.preferred_key = s.to_string()),
    ))
    .child(text("Empty: the app tries every key the agent holds. The private key stays in the agent; the app only asks it to sign.").font_family(sans()).text_xs().text_color(theme().hint()))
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
