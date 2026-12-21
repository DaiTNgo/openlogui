//! The Open picker (⌘O), over the workspace: one input, one list, one
//! sentence. The sentence says what Enter does; each of its accent words is
//! a choice (Open or Follow, which Device, from when, into which Log Space).
//! Options (⌘.) lays the same choices out, with the rarer ones: names, the
//! folder and files apart, rotated files, a command instead.

use crate::kit::*;
use crate::ws::*;
use nsh_core::keymap::When;
use nsh_core::prelude::*;

pub(crate) mod actions;
mod back;
mod dialog;
mod into;
mod local;
mod names;
mod parts;
mod quick;
mod start;
mod state;

pub use back::*;
pub use dialog::*;
pub use into::*;
pub use local::*;
pub use names::*;
pub use parts::*;
pub use quick::*;
pub use start::*;
pub use state::*;

pub fn picker_overlay(w: Ws) -> impl IntoElement {
    let o = w.pk.opt;
    let pk_open = w.pk.open;
    let close_picker = move || crate::files::picker::actions::close_picker(w);
    when(move || pk_open.get(), move || {
        // ⌘. shows or hides Options, in the field too.
        let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
        on_key_with("mod+.", always, move |_| {
            o.adv.set(!o.adv.get_untracked());
            o.pop.set(None);
        });
        // ⌘↑: up a folder, as the `..` row.
        on_key_with("mod+up", always, move |_| go_up(w));
        dialog(DIALOG_TOP, Scrim::new().strong().overlay_id("picker-overlay").backdrop_id("picker-backdrop"), close_picker, picker_dialog(w))
    })
}
