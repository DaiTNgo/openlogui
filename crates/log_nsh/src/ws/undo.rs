//! Undo: what the Undo stack holds and how ⌘Z puts it back.

use nsh_core::prelude::*;
use crate::ws::*;
use crate::kit::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A change ⌘Z (or the toast's Undo) takes back: what to put back. One variant
/// per feature, each holding that feature's own `Undo` (R6, ADR 0048); a
/// feature's `Undo` converts with `.into()`.
#[derive(Clone, PartialEq)]
pub enum Undo {
    Marks(crate::marks::Undo),
    Compare(crate::compare::Undo),
    Commands(crate::commands::Undo),
    Spaces(crate::spaces::Undo),
    View(crate::view::Undo),
    Filter(crate::filter::Undo),
    Highlight(crate::highlight::Undo),
    Formats(crate::formats::Undo),
    Live(crate::live::Undo),
    /// Several changes made together that one ⌘Z takes back together (View
    /// Settings pasted: the Scope, then the rest). Put back last to first.
    Group(Vec<Undo>),
}

impl Ws {
    /// Takes back the newest change (⌘Z, or the note's Undo).
    pub fn undo(self) {
        let Ws { undo_stack, toast, .. } = self;
        let mut v = undo_stack.get();
        let Some(last) = v.pop() else { return };
        undo_stack.set(v);
        self.put_back_step(last);
        toast.set(None);
    }

    /// Puts one step back (a `Group`: its steps, last first).
    fn put_back_step(self, last: Undo) {
        match last {
            Undo::Group(steps) => {
                for step in steps.into_iter().rev() {
                    self.put_back_step(step);
                }
            }
            Undo::Marks(u) => u.put_back(self),
            Undo::Compare(u) => u.put_back(self),
            Undo::Commands(u) => u.put_back(self),
            Undo::Spaces(u) => u.put_back(self),
            Undo::View(u) => u.put_back(self),
            Undo::Filter(u) => u.put_back(self),
            Undo::Highlight(u) => u.put_back(self, crate::spaces::highlights::put),
            Undo::Formats(u) => u.put_back(self),
            Undo::Live(u) => u.put_back(self),
        }
    }
}
