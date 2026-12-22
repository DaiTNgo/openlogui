//! Quick Connect: a server that is no Device yet.

use nsh_icon_lucide::Lucide;
use log_core::device::SignIn;
use crate::kit::*;
use nsh_base::theme;
use crate::files::picker::{Choice, Pick};
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::live::open_picker::head;
use crate::live::open_picker::row;
use crate::files::picker::{foot, go_button, nav, opt, orow, sentence, tok, word};

/// `user@host[:port][:/path]` whose host is not a Device: Quick Connect.
pub fn is_quick(w: Ws, q: &str) -> bool {
    let q = q.trim();
    let Some((user, rest)) = q.split_once('@') else { return false };
    if user.is_empty() || user.contains([' ', '/', ':']) || rest.is_empty() {
        return false;
    }
    let host = rest.split(':').next().unwrap_or(rest);
    !host.is_empty() && w.dev.get(host).is_none() && w.dev.get(q.split(':').next().unwrap_or(q)).is_none()
}

// ----- Quick Connect: a server that is no Device yet ------------------------------

/// `ops@10.0.9.14:/var/log/` -> (`ops@10.0.9.14`, its host, its port, `/var/log/`).
fn quick_parts(q: &str) -> (String, String, u16, String) {
    let q = q.trim();
    match log_core::remote::quick::parse(q).or_else(|_| log_core::remote::quick::parse(&format!("{q}:/"))) {
        Ok(t) => (format!("{}{}", t.user.map(|u| format!("{u}@")).unwrap_or_default(), t.host), t.host.clone(), t.port.unwrap_or(22), if t.path.is_empty() { "/".into() } else { t.path }),
        Err(_) => (q.to_string(), q.to_string(), 22, "/".into()),
    }
}

/// Quick Connect in the list: the server typed (or how to type one), the
/// saved Devices on its host, then how to sign in and through which Jump
/// Server. A password or a new host key is asked here once it connects.
pub(crate) fn quick_list(w: Ws, q: &str) -> View {
    let o = w.pk.opt();
    let mut v = view().py_1().child(head("Quick Connect".into()));
    if !is_quick(w, q) {
        // The "Connect to" row keeps its place while the server is typed (ticket 20).
        v = v.child(row(Lucide::Server, theme().ghost(), "Connect to user@host".into(), String::new(), String::new()).test_id("pk-quick-go-off"));
    } else {
        let (who, host, port, _) = quick_parts(q);
        let typed = q.trim().to_string();
        v = v.child(
            row(Lucide::Server, theme().hint(), format!("Connect to {who}"), String::new(), format!("port {port}"))
                .bg(theme().selected())
                .test_id("pk-quick-go")
                .on_press(move || quick_go(w, &typed)),
        );
        // A saved Device on the same host: maybe that one was meant.
        for d in w.dev.list().get().into_iter().filter(|d| d.host == host) {
            let n = d.name.clone();
            v = v.child(row(Lucide::Server, theme().hint(), d.full(), format!("saved as {}", d.name), String::new()).test_id(&format!("pk-mean-{n}")).on_press(move || {
                o.apply(Choice::Quick(false));
                nav(w, format!("{n}:"));
            }));
        }
    }
    let sign = o.sign_in().get();
    let ways = [(SignIn::Agent, "ssh-agent", "pk-sign-agent"), (SignIn::Key, "Key file", "pk-sign-key"), (SignIn::Password, "Password", "pk-sign-password")];
    let sign_seg = segments("Sign in", ways.iter().map(|&(s, l, id)| segment(s, l, id)).collect())
        .size(SegSize::Small)
        .value(sign)
        .on_change(move |s| o.apply(Choice::SignIn(s)));
    let jump = o.jump().get();
    let mut jumps = vec![segment(None, "Directly", "pk-through-none")];
    for d in w.dev.list().get().into_iter().filter(|d| d.kind == log_core::device::Kind::Ssh).take(4) {
        jumps.push(segment(Some(d.name.clone()), format!("via {}", d.name), format!("pk-through-{}", d.name)));
    }
    let through = segments("Through", jumps).size(SegSize::Small).value(jump).on_change(move |j| o.apply(Choice::Jump(j)));
    v.child(
        view()
            .px_3p5()
            .pt_1p5()
            .gap_2()
            .test_id("pk-quick-how")
            .child(orow("Sign in", sign_seg))
            .child(orow("Through", through)),
    )
}

/// Saves the server as a Device and lists it here, in the picker: its
/// files are ticked and followed like any Device's; Back returns.
pub(crate) fn quick_go(w: Ws, typed: &str) {
    let (s, j) = (w.pk.opt().sign_in().get_untracked(), w.pk.opt().jump().get_untracked());
    match crate::devices::quick_save(w, typed, s, j) {
        Ok((name, path)) => {
            // In place of what was typed (it names a Device now): Back goes to before it.
            w.pk.opt().apply(Choice::Pop(None));
            w.pk.opt().apply(Choice::Quick(false));
            w.pk.apply(Pick::Q(format!("{name}:{}", path.unwrap_or_default())));
            w.pk.field().focus();
        }
        Err(e) => w.say(e),
    }
}

pub(crate) fn quick_foot(w: Ws) -> View {
    let o = w.pk.opt();
    let q = w.pk.q().get();
    if !is_quick(w, &q) {
        return foot(sentence(Vec::new()), vec![go_button("Connect", "pk-connect", false, || {})]);
    }
    let (who, _, _, path) = quick_parts(&q);
    let sign = o.sign_in().get();
    let jump = o.jump().get();
    let auth_text = match sign {
        SignIn::Agent => "ssh-agent",
        SignIn::Key => "a key file",
        SignIn::Password => "a password",
    };
    let jump_text = jump.as_ref().map(|j| format!("through {j}")).unwrap_or_else(|| "directly".into());
    let auth = vec![
        opt("ssh-agent", "the keys the agent holds", sign == SignIn::Agent, "pk-auth-agent", move || o.apply(Choice::SignIn(SignIn::Agent))),
        opt("a key file", "~/.ssh/id_ed25519, or set it in Settings", sign == SignIn::Key, "pk-auth-key", move || o.apply(Choice::SignIn(SignIn::Key))),
        opt("a password", "asked when it connects", sign == SignIn::Password, "pk-auth-password", move || o.apply(Choice::SignIn(SignIn::Password))),
    ];
    let mut jumps = vec![opt("directly", "no Jump Server", jump.is_none(), "pk-jump-none", move || o.apply(Choice::Jump(None)))];
    for d in w.dev.list().get().into_iter().filter(|d| d.kind == log_core::device::Kind::Ssh) {
        let n = d.name.clone();
        jumps.push(opt(format!("through {}", d.name), "Jump Server", jump.as_deref() == Some(d.name.as_str()), format!("pk-jump-{}", d.name), move || o.apply(Choice::Jump(Some(n.clone())))));
    }
    let parts = vec![word("Sign in to"), view().child(mono(who).text_xs().text_color(theme().foreground)), word("with"), tok(w, auth_text, "auth", "pk-auth", "pk-auth-menu", auth), word(","), tok(w, jump_text, "jump", "pk-jump", "pk-jump-menu", jumps), word(", then list"), view().child(mono(path).text_xs().text_color(theme().foreground))];
    foot(sentence(parts), vec![go_button("Connect", "pk-connect", true, move || quick_go(w, &q))])
}
