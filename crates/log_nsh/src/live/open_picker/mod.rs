//! The Open picker (⌘O), over the workspace: one input, one list, one
//! sentence. The sentence says what Enter does; each of its accent words is
//! a choice (Open or Follow, which Device, from when, into which Log Space).
//! Options (⌘.) lays the same choices out, with the rarer ones: names,
//! rotated files. On a Device the head has the Device, and its files or a command.
//! Belongs here: the dialog that composes the picker's state and parts
//! (`files::picker`) with the Device part (`live::picker`), Quick Connect
//! (`devices`) and the Log Spaces opened or followed. Not here: the picker's
//! state, words and lengths (`files::picker`); the Device part (`live::picker`).

use crate::kit::*;
use crate::files::picker::{Choice};
use crate::ws::*;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use crate::files::picker::DIALOG_TOP;

mod actions;
mod back;
mod device_head;
mod dialog;
mod into;
mod local;
mod menu;
mod names;
mod quick;
mod start;

pub(crate) use actions::{browse_mac, pk_go};
pub(crate) use back::{go_up, up_row};
pub(crate) use device_head::examples;
pub(crate) use menu::open_menu;
pub(crate) use into::{IntoNow, browsed, follow_dest, into_now, keep_recent, local_into, local_named, local_targets, suggested_base};
pub(crate) use local::{INTO_SEG_CHARS, LIST_ROWS_MAX, go_local, head, is_archive_name, local_can, local_foot, local_list, local_options, more_line, open_local, row};
pub(crate) use names::names_panel;
pub(crate) use quick::{is_quick, quick_foot, quick_go, quick_list};
pub(crate) use start::{cannot_open, recent_name, reopen, start_list, went_into};

pub fn picker_overlay(w: Ws) -> impl IntoElement {
    let o = w.pk.opt();
    let pk_open = w.pk.open();
    let close_picker = move || crate::files::picker::actions::close_picker(w);
    when(move || pk_open.get(), move || {
        // ⌘. shows or hides Options, in the field too.
        let always = KeyOptions { when: When::Always, ..KeyOptions::default() };
        on_key_with("mod+.", always, move |_| {
            o.apply(Choice::Adv(!o.adv().get_untracked()));
            o.apply(Choice::Pop(None));
        });
        // ⌘↑: up a folder, as the `..` row.
        on_key_with("mod+up", always, move |_| go_up(w));
        dialog(DIALOG_TOP, Scrim::new().strong().overlay_id("picker-overlay").backdrop_id("picker-backdrop"), close_picker, dialog::picker_dialog(w))
    })
}
