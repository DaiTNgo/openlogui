//! Rename of a Static Log Space, or of a file in it. A Live one is built again
//! from its held lines by `live::space_ops::rename`, which calls this for the rest.

use crate::spaces::actions::Target;
use crate::ws::Ws;

/// A Static Log Space no tab has open only changes its name; one that is read
/// is read again under the new name (the name is part of what it keeps).
pub fn rename_static(w: Ws, t: Target, new: String) {
    let id = match t {
        Target::Space(id) | Target::File(id, _) => id,
    };
    let Some(sp) = crate::spaces::show::loaded_space(w, id) else {
        // Not read now: only its name changes.
        if let (Target::Space(_), Some(old)) = (t, crate::spaces::show::name_of(w, id)) {
            crate::spaces::update_entries(w, |v| {
                if let Some(e) = v.iter_mut().find(|e| e.id == id) {
                    e.name = new.clone();
                }
            });
            w.say(format!("Renamed {old} to {new}"));
        }
        return;
    };
    let old = match t {
        Target::Space(_) => sp.space.name.clone(),
        Target::File(_, i) => match sp.space.files.get(i) {
            Some(f) => f.name.clone(),
            None => return,
        },
    };
    // From the space as it is when the read starts (another open may have added files).
    let to = new.clone();
    crate::spaces::open::load_planned(w, id,
        false,
        std::rc::Rc::new(move |e: &crate::spaces::entry::SpaceEntry| {
            let mut e = e.clone();
            match t {
                Target::Space(_) => e.name = to.clone(),
                Target::File(_, i) => *e.names.get_mut(i)? = to.clone(),
            }
            Some(e)
        }),
    );
    w.say(format!("Renamed {old} to {new}"));
}

