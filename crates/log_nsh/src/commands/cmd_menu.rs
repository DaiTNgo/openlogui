//! A command's menu: the same list for the ⋯ of its Commands tab and for its row in the dock, and Rename….

use super::model::TermCmd;
use crate::ws::*;
use nsh_core::prelude::*;

/// The items after "Run…": Rename…, Move to Set, Shortcut…, Pin, Ask before running, Connection Types, Duplicate, Delete.
pub(crate) fn items(_w: Ws, _c: &TermCmd) -> Vec<MenuItem> {
    Vec::new()
}

/// The "Rename Command" dialog's layer.
pub(crate) fn overlay(_w: Ws) -> impl IntoElement {
    view()
}
