//! The Reader Plugin registry lives in `ws::plugin_registry` (readers in `otel/` ask it too); the Plugins page and editor use it from here.

pub use crate::ws::plugin_registry::*; // layout shim: ticket 20
