//! Commands of Files: Quick Connect.

use crate::ws::*;

/// Quick Connect (⌘⇧O): the Open picker, its field ready for
/// `user@host:/path`; the server is listed there, without leaving it.
pub fn quick_connect(w: Ws) {
    w.open_picker();
    w.pk.opt.quick.set(true);
}
