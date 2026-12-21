//! The Open picker's state and parts (⌘O): the field's state, the sentence's words and choices, Back, and the picker's own
//! lengths. The dialog that composes them with the Device part and the Log Spaces is `live::open_picker`.

use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;

pub(crate) mod actions;
mod back;
pub(crate) mod parts;
mod state;

pub use back::*;
pub use parts::*;
pub use state::*;
