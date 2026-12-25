//! A Command Set's menu: the ⋯ of its row in the dock and a right click on it.

use super::model::CmdSet;
use crate::ws::*;
use nsh_core::prelude::*;

pub(crate) fn items(_w: Ws, _s: &CmdSet) -> Vec<MenuItem> {
    Vec::new()
}

/// "Use a Set from another Project…": one item for each named Set not used here (empty: none).
pub(crate) fn other_sets(_w: Ws) -> Vec<MenuItem> {
    Vec::new()
}
