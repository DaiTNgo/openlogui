//! Files — opening local files (Open picker, Recent, Line Index cache).
//! Belongs here: the Open picker's state, words and lengths (its dialog is `live/open_picker/`), the paths/Recent shim over `log_core::files::picker`, reading a file for the window, the Index Cache's wiring to Settings (`install`; the cache itself is `log_core::index_cache`).
//! Not here: the Log Space that results → `spaces/`; Device files → `devices/`; pure path logic → `log_core::files`.
//!
pub(crate) mod cmds;
pub(crate) mod picker;
pub(crate) mod paths;
pub use paths::{Platform, Recent, Verb, remember, tilde};
pub(crate) mod reading;
pub use reading::{LogFile, ParsedRowColors, clock_ms, spans_of};
pub(crate) mod index_cache;
