//! A setting's control outside the Settings page ([`prefs::Surface`]): built
//! from its [`Def`], reading and writing the same value.

use crate::kit::*;
use crate::kit::overlay::tip_wrapped;
use log_core::prefs::{Def, Kind};
use crate::ws::*;
use nsh_core::prelude::*;
use nsh_icon::Icon;
use crate::settings::set_value;

/// Whether switch `d` is on.
pub(crate) fn is_on(w: Ws, d: &'static Def) -> bool {
    w.set.prefs.with(|p| p.switch(d.key))
}

/// Turns switch `d` over, as a press of it in Settings does.
pub(crate) fn flip(w: Ws, d: &'static Def) {
    let on = w.set.prefs.with_untracked(|p| p.switch(d.key));
    set_value(w, d.key, (!on).to_string());
}

/// The inline control of `d`: a switch as an icon button, whose tooltip says
/// that the value is every Log Space's. Only switches have one so far.
pub(crate) fn setting_control(w: Ws, d: &'static Def, icon: Icon, id: &'static str) -> View {
    debug_assert!(matches!(d.kind, Kind::Switch(_)), "{} is no switch", d.key);
    let help = format!("{} Applies to all Log Spaces.", d.help);
    view()
        .flex_shrink_0()
        .child(ibtn(icon, d.label, id).size(BtnSize::Medium).checked(move || is_on(w, d)).no_tip().on_press(move || flip(w, d)).tooltip(tip_wrapped(help)))
}
