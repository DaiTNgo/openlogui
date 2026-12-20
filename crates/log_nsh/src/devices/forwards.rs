//! Port Forward rules on a Device's tab: a switch and the state of each rule, which rules hold the
//! Device, and what switching one on or off does (it connects the Device the normal way first; the
//! last one off lets the connection go). The rules themselves run in log_core's `ForwardManager`;
//! all of them are off when the app starts.

use super::{Conn, View as DView, blocking};
use log_core::device::{self, Device, Kind};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use nsh_base::theme;
use crate::ws::*;
use log_core::remote::RuleState;
use log_core::remote::server::Forward;

/// What a rule shows next to its switch, and in what colour.
pub fn state_words(state: Option<&RuleState>, error: Option<&str>, connecting: bool) -> (String, AdaptiveColor) {
    match state {
        Some(RuleState::On) => ("On".to_string(), theme().ok_text()),
        Some(RuleState::Reconnecting) => ("reconnecting".to_string(), theme().warn_text()),
        Some(RuleState::WaitingForSignIn) => ("waiting for sign-in".to_string(), theme().warn_text()),
        Some(RuleState::Failed(why)) => (format!("off: {why}"), theme().destructive),
        None if connecting => ("connecting…".to_string(), theme().hint()),
        None => match error {
            Some(e) => (e.to_string(), theme().destructive),
            None => ("Off".to_string(), theme().hint()),
        },
    }
}

/// Reads what the rules of `name` are doing into its `Rt` (cheap: nothing is awaited).
pub fn refresh(w: Ws, name: &str) {
    let Some(d) = w.dev.get(name) else { return };
    if d.forwards.is_empty() && w.dev.rt_with(name, |rt| rt.rules.is_empty()) {
        return;
    }
    let now = device::remote().forward_states(&d);
    if w.dev.rt_with(name, |rt| rt.rules == now) {
        return;
    }
    w.dev.update(name, |rt| {
        // A rule that turned itself off says why until it is switched on again.
        for (id, st) in &now {
            if let RuleState::Failed(why) = st {
                rt.rules_error.insert(id.clone(), why.clone());
            }
        }
        rt.rules = now;
    });
}

/// Whether a rule of `name` is on (whatever it is doing now).
pub fn holds(w: Ws, name: &str) -> bool {
    w.dev.get(name).is_some_and(|d| device::remote().forwards_hold(&d))
}

/// The switch of a rule: on connects the Device (host key, Sign-in Prompts, Route as Connect does)
/// and then opens the rule; off closes it, and the connection goes when nothing else needs it.
pub fn toggle(w: Ws, name: &str, rule_id: &str) {
    let Some(d) = w.dev.get(name) else { return };
    let Some(rule) = d.forwards.iter().find(|f| f.id == rule_id).cloned() else { return };
    let on = w.dev.rt_with(name, |rt| rt.rules.iter().any(|(id, _)| id == rule_id) || rt.rules_pending.iter().any(|id| id == rule_id));
    if on {
        switch_off(w, name, &d, rule_id);
    } else {
        switch_on(w, name, rule);
    }
}

fn switch_on(w: Ws, name: &str, rule: Forward) {
    if !w.dev.get(name).is_some_and(|d| d.kind == Kind::Ssh) {
        return;
    }
    w.dev.update(name, |rt| {
        rt.rules_error.remove(&rule.id);
        if !rt.rules_pending.contains(&rule.id) {
            rt.rules_pending.push(rule.id.clone());
        }
    });
    if w.dev.rt_of(name).conn == Conn::On {
        open_pending(w, name);
    } else if w.dev.rt_of(name).conn != Conn::Connecting {
        // The normal Connect, quietly: the questions are asked where the Device's tab is.
        super::connect_quiet(w, name);
    }
}

/// The Device is connected: opens the rules waiting for it. A rule that cannot open (a port in
/// use) stays off with the reason, and the others are not touched.
pub fn open_pending(w: Ws, name: &str) {
    let Some(d) = w.dev.get(name) else { return };
    let pending = w.dev.rt_with(name, |rt| rt.rules_pending.clone());
    if pending.is_empty() {
        return;
    }
    w.dev.update(name, |rt| rt.rules_pending.clear());
    let n = name.to_string();
    w.root.run(|| {
        spawn(async move {
            for id in pending {
                let Some(rule) = d.forwards.iter().find(|f| f.id == id).cloned() else { continue };
                let d2 = d.clone();
                let r = blocking(move || device::remote().forward_on(&d2, &rule)).await.unwrap_or_else(|e| Err(e.to_string()));
                if let Err(why) = r {
                    log::warn!("port forward {} of Device {n}: {why}", id);
                    w.dev.update(&n, |rt| {
                        rt.rules_error.insert(id.clone(), why);
                    });
                }
            }
            refresh(w, &n);
            // Nothing opened: the connection was only for these rules.
            if !holds(w, &n) {
                super::release(w, &n);
            }
        })
    });
}

/// A connection failed or was cancelled: the rules waiting for it stay off, with why.
pub fn connect_failed(w: Ws, name: &str, why: &str) {
    let pending = w.dev.rt_with(name, |rt| rt.rules_pending.clone());
    if pending.is_empty() {
        return;
    }
    w.dev.update(name, |rt| {
        rt.rules_pending.clear();
        for id in pending {
            rt.rules_error.insert(id, why.to_string());
        }
    });
}

fn switch_off(w: Ws, name: &str, d: &Device, rule_id: &str) {
    w.dev.update(name, |rt| rt.rules_pending.retain(|id| id != rule_id));
    let (d, id, n) = (d.clone(), rule_id.to_string(), name.to_string());
    w.root.run(|| {
        spawn(async move {
            let _ = blocking(move || device::remote().forward_off(&d, &id)).await;
            refresh(w, &n);
            // The last rule off lets the connection go, unless something else uses it.
            if !holds(w, &n) {
                super::release(w, &n);
            }
        })
    });
}

/// Disconnect: every rule of the Device off. The connection they held goes after them (the caller's
/// own release finds it held until then).
pub fn all_off(w: Ws, name: &str) {
    let Some(d) = w.dev.get(name) else { return };
    let held = device::remote().forwards_hold(&d);
    w.dev.update(name, |rt| {
        rt.rules_pending.clear();
        rt.rules.clear();
    });
    if !held {
        return;
    }
    let n = name.to_string();
    w.root.run(|| {
        spawn(async move {
            let _ = blocking(move || device::remote().forward_off_all(&d)).await;
            super::release(w, &n);
        })
    });
}

/// The strip of a Device's tab: each rule with its switch and state; "holds this Device" over the
/// ones that are on. Not shown for a Device with no rules.
pub fn strip(w: Ws, name: String) -> View {
    let n = name.clone();
    set_interval(std::time::Duration::from_millis(1000), move || refresh(w, &n));
    let n = name.clone();
    // Not shown on the Settings form, which has the rules of its own.
    let shape = computed(move || {
        if w.dev.rt_with(&n, |rt| rt.view) == DView::Settings {
            return Vec::new();
        }
        w.dev.get(&n).map(|d| d.forwards.iter().map(|f| f.id.clone()).collect::<Vec<_>>()).unwrap_or_default()
    });
    let n = name.clone();
    view().child(dynamic(move || {
        let ids = shape.get();
        if ids.is_empty() {
            return view();
        }
        let Some(d) = w.dev.get(&n) else { return view() };
        let mut v = view().gap_1().px_2p5().py_1p5().bg(theme().muted).border_b(px(1.0)).border_color(theme().border).flex_none().test_id("dev-forwards");
        v = v.child(ui("Port forwards").text_xs().text_color(theme().muted_foreground));
        for f in d.forwards.iter() {
            v = v.child(rule_row(w, &n, f));
        }
        v
    }))
}

/// The switch of a rule with the words for what it is doing (On, reconnecting, off: port in use…).
pub fn switch_cell(w: Ws, name: &str, rule_id: &str) -> View {
    let (n, id) = (name.to_string(), rule_id.to_string());
    let (n2, id2) = (name.to_string(), rule_id.to_string());
    let on = computed(move || w.dev.rt_with(&n, |rt| rt.rules.iter().any(|(r, _)| r == &id) || rt.rules_pending.iter().any(|r| r == &id)));
    let line = dynamic(move || {
        let (state, err, connecting) = w.dev.rt_with(&n2, |rt| (rt.rules.iter().find(|(r, _)| r == &id2).map(|(_, s)| s.clone()), rt.rules_error.get(&id2).cloned(), rt.rules_pending.contains(&id2)));
        let (words, color) = state_words(state.as_ref(), err.as_deref(), connecting);
        text(words).font_family(sans()).text_xs().text_color(color)
    });
    let (nt, idt) = (name.to_string(), rule_id.to_string());
    let flip = press_of(move || toggle(w, &nt, &idt));
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .test_id(&format!("fwd-{rule_id}-switch"))
        .on_press(run_of(&flip))
        .child(dynamic(move || switch_in_row(on.get(), "Forward rule", &flip)))
        .child(view().test_id(&format!("fwd-{rule_id}-state")).child(line))
}

/// One rule: its switch and state, and its summary.
pub fn rule_row(w: Ws, name: &str, f: &Forward) -> View {
    let summary = if f.label.trim().is_empty() { f.summary() } else { format!("{} · {}", f.label.trim(), f.summary()) };
    view().flex_row().items_center().gap_2p5().test_id(&format!("fwd-{}", f.id)).child(switch_cell(w, name, &f.id)).child(mono(summary).text_xs().text_color(theme().foreground).truncate())
}
