//! Files — opening local files (Open picker, Recent, Line Index cache).
//! Belongs here: the Open picker screen, the paths/Recent shim over `log_core::files::picker`, reading a file for the window, the Index Cache's wiring to Settings (`install`; the cache itself is `log_core::index_cache`) and its disk sweep and move.
//! Not here: the Log Space that results → `spaces/`; Device files → `devices/`; pure path logic → `log_core::files`.
//!
pub(crate) mod cmds;
pub(crate) mod picker;
pub mod paths;
pub mod reading;
pub(crate) mod index_cache;
pub(crate) mod disk_sweep;
pub(crate) mod cache_move;
