//! Focus recovery for a list of rows (ui-sdk's createFocusRecovery; ticket ui-behaviors/02).
//!
//! When the focused row of a list leaves, focus goes to the next row still
//! there (in the list's own order, not the element order), else the one
//! before, else nowhere. When that row comes back (Undo of the remove), it
//! gets focus again. A row added or moved while the user types elsewhere
//! never takes focus: only the row that held it does.
//!
//! One [`RowFocus`] per list, made once where the list is built, with the
//! list's keys in order read from its state. Each row's focus target (its ×
//! button, or the row when the row itself takes presses) says so:
//! `.element_ref(&rf.item(&key)).on_focus(rf.on_focus(&key)).on_blur(rf.on_blur(&key))`.
//!
//! Charter note: R13's closed list for `kit/` does not name this. It is here
//! because it knows no feature and no `Ws` (layer L1) and five features use it;
//! it needs an amendment to ADR 0048 (see the ticket).

use nsh_core::element::ElementRef;
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;
use std::time::Duration;

/// The key that should take focus now that `removed` left `before` (the order
/// with it) and the list is `after`: the first key after it in `before` that
/// is still in `after`, else the nearest one before it, else none.
pub(crate) fn neighbor<K: PartialEq + Clone>(removed: &K, before: &[K], after: &[K]) -> Option<K> {
    let at = before.iter().position(|k| k == removed)?;
    before[at + 1..].iter().find(|k| after.contains(k)).or_else(|| before[..at].iter().rev().find(|k| after.contains(k))).cloned()
}

struct Inner<K> {
    refs: RefCell<HashMap<K, ElementRef>>,
    focused: RefCell<Option<K>>,
    prev: RefCell<Vec<K>>,
    /// The key that held focus when it left: it gets focus back if it returns.
    back: RefCell<Option<K>>,
}

/// Focus recovery of one list; clone it into the row builders.
pub(crate) struct RowFocus<K: 'static>(Rc<Inner<K>>);

/// A list's hold on the focus of one row's target ([`RowFocus::hold`]), for a kit builder that makes the target itself.
pub(crate) struct Held {
    pub target: ElementRef,
    pub on_focus: Box<dyn Fn()>,
    pub on_blur: Box<dyn Fn()>,
}

impl<K: 'static> Clone for RowFocus<K> {
    fn clone(&self) -> Self {
        RowFocus(self.0.clone())
    }
}

impl<K: Clone + Eq + Hash + 'static> RowFocus<K> {
    /// `order` reads the list's keys in order from its state (tracked: the
    /// recovery runs when they change). Call it once, under the owner of the
    /// list's panel.
    pub(crate) fn new(order: impl Fn() -> Vec<K> + 'static) -> Self {
        let me = RowFocus(Rc::new(Inner { refs: RefCell::default(), focused: RefCell::default(), prev: RefCell::default(), back: RefCell::default() }));
        let run = me.clone();
        effect(move || run.changed(order()));
        me
    }

    /// The ref for `key`'s focus target, made again each time its row is built
    /// (a row built again is a new element).
    pub(crate) fn item(&self, key: &K) -> ElementRef {
        let r = element_ref();
        self.0.refs.borrow_mut().insert(key.clone(), r);
        r
    }

    /// For the target's `.on_focus(..)`: `key` holds focus.
    pub(crate) fn on_focus(&self, key: &K) -> impl Fn() + 'static {
        let (me, key) = (self.clone(), key.clone());
        move || {
            *me.0.back.borrow_mut() = None;
            *me.0.focused.borrow_mut() = Some(key.clone());
        }
    }

    /// For the target's `.on_blur(..)`: focus moved on while the row stays. A row
    /// removed while focused may send no blur: its key stays noted, which is
    /// what the recovery reads.
    pub(crate) fn on_blur(&self, key: &K) -> impl Fn() + 'static {
        let (me, key) = (self.clone(), key.clone());
        move || {
            let mut f = me.0.focused.borrow_mut();
            if f.as_ref() == Some(&key) {
                *f = None;
            }
        }
    }

    /// [`Self::item`], [`Self::on_focus`] and [`Self::on_blur`] of `key` together.
    pub(crate) fn hold(&self, key: &K) -> Held {
        Held { target: self.item(key), on_focus: Box::new(self.on_focus(key)), on_blur: Box::new(self.on_blur(key)) }
    }

    fn changed(&self, now: Vec<K>) {
        let before = self.0.prev.replace(now.clone());
        let held = self.0.focused.borrow().clone();
        if let Some(k) = held.filter(|k| before.contains(k) && !now.contains(k)) {
            *self.0.focused.borrow_mut() = None;
            *self.0.back.borrow_mut() = Some(k.clone());
            if let Some(to) = neighbor(&k, &before, &now) {
                self.focus_later(to);
            }
            return;
        }
        let back = self.0.back.borrow().clone();
        if let Some(k) = back.filter(|k| now.contains(k) && !before.contains(k)) {
            *self.0.back.borrow_mut() = None;
            self.focus_later(k);
        }
    }

    /// After the list is built again: the new row's ref is the one then in `refs`.
    fn focus_later(&self, key: K) {
        let me = self.clone();
        set_timeout(Duration::from_millis(30), move || {
            if let Some(r) = me.0.refs.borrow().get(&key) {
                r.focus();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::neighbor;

    #[test]
    fn the_next_row_still_there_takes_focus() {
        // Remove the first, a middle one, the last, and the only row.
        assert_eq!(neighbor(&1, &[1, 2, 3], &[2, 3]), Some(2));
        assert_eq!(neighbor(&2, &[1, 2, 3], &[1, 3]), Some(3));
        assert_eq!(neighbor(&3, &[1, 2, 3], &[1, 2]), Some(2));
        assert_eq!(neighbor(&1, &[1], &[]), None);
    }

    #[test]
    fn rows_that_left_with_it_are_skipped_and_the_order_is_the_list_s() {
        // 2 and 3 left together: from 2 the next still there is 4.
        assert_eq!(neighbor(&2, &[1, 2, 3, 4], &[1, 4]), Some(4));
        // Nothing after: the one before, skipping what left.
        assert_eq!(neighbor(&4, &[1, 2, 3, 4], &[1, 2]), Some(2));
        // The order is the list's, not the keys' own.
        assert_eq!(neighbor(&9, &[5, 9, 1], &[5, 1]), Some(1));
        // A key that was not in the list has no neighbor.
        assert_eq!(neighbor(&7, &[1, 2], &[1, 2]), None);
    }
}
