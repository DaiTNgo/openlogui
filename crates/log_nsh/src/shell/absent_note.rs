//! Why a group of the Bottom View just asked for is not there, said where it would open (ADR-0054).

use crate::bottom::absent_text;
use crate::kit::overlay::note_at;
use crate::ws::*;
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;

/// At the top edge of the Bottom View, shown or not: why the group just asked for (⌃`) is not there. It takes no room.
pub fn absent_note(w: Ws) -> View {
    let (me, absent) = (element_ref(), w.bottom.absent());
    // Its own line of the column, so it is right where the group would open.
    view().flex_none().h(px(0.0)).element_ref(&me).child(when(move || absent.get().is_some(), move || {
        let said = absent.get_untracked().map(absent_text).unwrap_or_default();
        note_at(&me, Placement::Top, Align::Start, "bv-absent", said, None, move || absent.set(None))
    }))
}
