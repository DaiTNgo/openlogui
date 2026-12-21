//! Test helpers for code that needs a real Log Space (tests only).

use super::SharedSpace;
use crate::spaces::timeline::Space;
use std::sync::Arc;

/// A space of `lines` rows, in a file of its own.
pub(crate) fn space_of(tag: &str, lines: usize) -> SharedSpace {
    let p = std::env::temp_dir().join(format!("log_nsh_rows_{tag}_{}.log", std::process::id()));
    let text: String = (0..lines).map(|i| format!("2026-12-08 10:{:02}:{:02}.000 INFO api line {i}\n", i / 60 % 60, i % 60)).collect();
    std::fs::write(&p, text).unwrap();
    let space = Space::open("rows".into(), std::slice::from_ref(&p), 4, 2).unwrap();
    let _ = std::fs::remove_file(&p);
    SharedSpace { id: 1, space: Arc::new(space), part: None }
}
