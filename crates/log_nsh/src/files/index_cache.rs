//! The Index Cache of the app lives in `log_core::index_cache` (no UI); this keeps
//! it in step with the window's Settings and Log Spaces.

pub(crate) use log_core::index_cache::{LIMIT_KEY, SWITCH_KEY, absolute, cached, first_limit_pass, first_limit_pass_in, fresh, keep, remove_in, root, sweep_in};

/// Keeps what the reading threads know in step with the window: the
/// setting and its limit, and the files the open tabs read. Called once, by
/// the root component, before the saved Log Spaces are read.
pub fn install(w: crate::ws::Ws) {
    use nsh_core::prelude::*;
    effect(move || {
        let (on, mb) = w.set.prefs().with(|p| (p.switch(SWITCH_KEY), p.number(LIMIT_KEY)));
        untracked(|| log_core::index_cache::set(on, mb));
    });
    effect(move || {
        let open: Vec<String> = w.spaces.with(|v| {
            v.iter().filter_map(|e| e.loaded.as_ref()).flat_map(|s| s.files.iter().map(|f| log_core::index_cache::name_of(&f.path))).collect()
        });
        log_core::index_cache::set_open(open);
    });
}
