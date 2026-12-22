//! The keys the registry binds (how a stroke is written and labelled lives in `kit/text.rs`).

use crate::command::ctx::Ctx;
use nsh_core::keymap::Keystroke;
use super::actions::close;
use crate::ws::*;
use nsh_core::prelude::*;

/// Binds the shortcut of every command of the registry (again whenever it changes).
pub fn palette_keys(w: Ws) -> impl IntoElement {
    let p = w.palette;
    dynamic(move || {
        let apple = apple_keys();
        for c in p.commands.get() {
            let (stroke, _) = p.key_of(&c);
            if stroke.is_empty() || Keystroke::parse_with(&stroke, apple).is_err() {
                continue;
            }
            // A shortcut pressed while the palette shows closes it first.
            on_key(&stroke, move |_| {
                if c.id != "command_palette.toggle" {
                    close(w);
                }
                let _ = c.call(&Ctx::shown(w));
            });
        }
        view()
    })
}

