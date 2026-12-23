//! Device Settings: the Logcat defaults (buffers and Advanced). The app is chosen where the Logcat is viewed.

use crate::devices::settings::REVEAL_WAIT_MS;
use crate::devices::settings::section;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Device;
use log_core::device::Kind;
use nsh_base::theme;
use super::form::draft;
use super::form::edit;

thread_local! {
    /// "Logcat settings…" of Files asked for the form to show its Logcat part when it is built.
    pub(super) static REVEAL_LOGCAT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The next form built scrolls to its Logcat part ("Logcat settings…" of the Logcat row in Files).
pub(in crate::devices) fn reveal_logcat_when_built() {
    REVEAL_LOGCAT.with(|r| r.set(true));
}

/// The Logcat's defaults: the buffers a Logcat reads when none are chosen
/// (at least one ticked), and its Advanced options.
pub(super) fn logcat_defaults(v: View, w: Ws, n: &str) -> View {
    use crate::devices::adb_app::BUFFERS;
    let name = n.to_string();
    let ticks = dynamic(move || {
        let d = draft(w, &name).unwrap_or_else(|| Device::new(&name, Kind::Adb));
        let now: Vec<String> = if d.logcat_buffers.is_empty() { log_core::device::adb::DEFAULT_BUFFERS.iter().map(|s| s.to_string()).collect() } else { d.logcat_buffers.clone() };
        let mut row = view().flex_row().flex_wrap().gap_1p5().test_id("set-adb-buffers");
        for b in BUFFERS {
            let on = now.iter().any(|x| x == b);
            let (n, now) = (name.clone(), now.clone());
            let flip = move || {
                        let mut next = now.clone();
                        if let Some(i) = next.iter().position(|x| x == b) {
                            if next.len() == 1 {
                                return;
                            }
                            next.remove(i);
                        } else {
                            next.push(b.to_string());
                        }
                        let ordered: Vec<String> = BUFFERS.iter().filter(|x| next.iter().any(|y| y == *x)).map(|s| s.to_string()).collect();
                        let defaults: Vec<String> = log_core::device::adb::DEFAULT_BUFFERS.iter().map(|s| s.to_string()).collect();
                        edit(w, &n, move |d| d.logcat_buffers = if ordered == defaults { Vec::new() } else { ordered });
            };
            row = row.child(
                checkbox(format!("Read the {b} buffer"), format!("set-adb-buffer-{b}"))
                    .checked(on)
                    .label(mono(b).text_xs().text_color(theme().fg_2()))
                    .row(RowSize::Small)
                    .on_change(move |_| flip())
                    .tooltip(crate::kit::overlay::tip_wrapped("A new Logcat of this Device starts with the ticked buffers and the Advanced options.")),
            );
        }
        row
    });
    // Where "Logcat settings…" of Files brings the page to.
    let at = element_ref();
    if REVEAL_LOGCAT.with(|r| r.replace(false)) {
        let at = at.clone();
        set_timeout(std::time::Duration::from_millis(REVEAL_WAIT_MS), move || at.reveal(nsh_core::RevealOptions::default().vertical(nsh_core::ScrollAlignment::Nearest).animated(false)));
    }
    // Advanced… (folded unless the Device has options): what a new Logcat of it starts with.
    use crate::devices::logcat_advanced as adv_ui;
    let adv = adv_ui::AdvState::new();
    if let Some(d) = draft(w, n) {
        adv.load(&d.logcat_advanced);
        adv.open.set(!d.logcat_advanced.is_default());
    }
    // The fields follow the draft (a Revert puts the saved options back); what is typed stays while the draft says the same.
    let nf = n.to_string();
    effect(move || {
        let Some(d) = draft(w, &nf) else { return };
        if d.logcat_advanced != adv.get_untracked() {
            adv.load(&d.logcat_advanced);
        }
    });
    let nr = n.to_string();
    let window = w.set.prefs().with_untracked(|p| p.live_window()).min(u32::MAX as usize) as u32;
    let nc = n.to_string();
    let advanced = adv_ui::part(
        adv,
        "set-adb-adv",
        adv_ui::Reads::of(w, n),
        move |a: &log_core::adb::advanced::LogcatAdvanced| {
            let buffers = draft(w, &nr).map(|d| d.logcat().buffers_arg()).unwrap_or_else(|| log_core::device::LogcatSpec::default().buffers_arg());
            adv_ui::runs_line(&buffers, window, a)
        },
        move || {
            let a = adv.get_untracked();
            edit(w, &nc, move |d| d.logcat_advanced = a);
        },
    );
    v.child(section("Logcat").element_ref(&at).test_id("set-adb-logcat"))
        .child(ticks)
        .child(view().pt_1p5().child(advanced))
}
