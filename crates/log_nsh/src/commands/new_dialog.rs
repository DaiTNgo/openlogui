//! The New Command dialog: Script, Name, Set.

use crate::ws::*;
use nsh_core::prelude::*;
use std::path::PathBuf;

/// New Command…: into the Set file `set` (`None`: My commands).
pub(crate) fn open(_w: Ws, _set: Option<PathBuf>) {}

/// The dialog's layer.
pub(crate) fn overlay(_w: Ws) -> impl IntoElement {
    view()
}
