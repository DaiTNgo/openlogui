//! Back and Up: where the picker was before.

use crate::ws::*;

// ----- Back: where the picker was before ------------------------------------------

/// Goes to `q` (a folder, a Device, ...), so that Back comes here again.
pub fn nav(w: Ws, q: impl Into<String>) {
    let q = q.into();
    let cur = w.pk.q.get_untracked();
    if cur != q {
        w.pk.opt.back.update(|b| b.push(cur));
    }
    w.pk.opt.pop.set(None);
    w.pk.opt.chosen.set(true);
    w.pk.q.set(q);
}

/// Back: where the picker was before the last step, else its start list.
pub fn go_back(w: Ws) {
    // Quick Connect with nothing typed: back to the start list.
    if w.pk.opt.quick.get_untracked() && w.pk.q.get_untracked().trim().is_empty() {
        w.pk.opt.quick.set(false);
        w.pk.field.focus();
        return;
    }
    let mut b = w.pk.opt.back.get_untracked();
    let prev = b.pop().unwrap_or_default();
    w.pk.opt.back.set(b);
    w.pk.opt.pop.set(None);
    w.pk.opt.chosen.set(true);
    w.pk.q.set(prev);
    w.pk.field.focus();
}
