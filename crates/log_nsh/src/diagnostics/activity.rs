//! Breadcrumbs live in `ws::breadcrumbs` (an event sink every feature writes to); Save Diagnostics reads them here.

pub use crate::ws::breadcrumbs::*; // layout shim: ticket 20
