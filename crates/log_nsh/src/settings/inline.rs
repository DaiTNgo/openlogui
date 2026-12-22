//! A setting's control outside the Settings page ([`prefs::Surface`]): built
//! from its [`Def`], reading and writing the same value, and saying that the
//! value is the whole app's.

use crate::kit::*;
use crate::kit::overlay::tip_wrapped;
use crate::kit::tokens::AppTheme;
use log_core::prefs::{Def, Kind};
use crate::ws::*;
use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_icon::Icon;
use crate::settings::set_value;

/// The words beside a control give way before anything else in its bar.
const WORDS_SHRINK: f32 = 100.0; // token-ok: a flex weight, not a size

/// Whether switch `d` is on.
pub(crate) fn is_on(w: Ws, d: &'static Def) -> bool {
    w.set.prefs.with(|p| p.switch(d.key))
}

/// Turns switch `d` over, as a press of it in Settings does.
pub(crate) fn flip(w: Ws, d: &'static Def) {
    let on = w.set.prefs.with_untracked(|p| p.switch(d.key));
    set_value(w, d.key, (!on).to_string());
}

/// The inline control of `d`: a switch as an icon button, then "All Log
/// Spaces" and the link to its page. Only switches have one so far.
pub(crate) fn setting_control(w: Ws, d: &'static Def, icon: Icon, id: &'static str) -> View {
    debug_assert!(matches!(d.kind, Kind::Switch(_)), "{} is no switch", d.key);
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .min_w(px(size::BTN))
        .flex_shrink(WORDS_SHRINK)
        .child(icon_btn(icon, d.label, id, move || is_on(w, d), move || flip(w, d)).flex_shrink_0().tooltip(tip_wrapped(d.help)))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1p5()
                .min_w(px(0.0))
                .flex_shrink(1.0)
                .overflow_hidden()
                .child(ui("All Log Spaces").truncate().text_xs().text_color(theme().hint()).test_id(&format!("{id}-global")))
                .child(text_btn("Change in Settings", format!("{id}-settings"), move || w.open_settings(d.page))),
        )
}
