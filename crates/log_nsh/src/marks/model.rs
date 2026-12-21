//! The data Undo restores: Bookmarks, Markers, Text Highlights and the `Kept` value. They live in `log_core::bookmarks`.

pub use log_core::bookmarks::{Bookmark, Gone, Kept, RowMarks, Shared}; // layout shim: ticket 20
