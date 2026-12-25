//! The New Set and Edit Set dialogs.

use super::model::CmdSet;
use crate::ws::*;
use nsh_core::prelude::*;

/// New Set…: `for_cmd`, the command that moves into it once made (Move to Set › New Set…).
pub(crate) fn open_new(_w: Ws, _for_cmd: Option<String>) {}

/// Edit Set….
pub(crate) fn open_edit(_w: Ws, _s: &CmdSet) {}

/// The dialog's layer.
pub(crate) fn overlay(_w: Ws) -> impl IntoElement {
    view()
}
