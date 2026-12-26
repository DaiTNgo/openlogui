//! The window `main`: whether it is open, and how it comes back (macOS).
//!
//! On macOS the app goes on without its window: the red button closes it, a press on the Dock icon asks for it back,
//! and nsh shows nothing by itself then (`on_reopen`). What the user has open lives in `Ws`, under the app's root, so
//! the window built again shows the same Log Spaces and tabs, and Live reading never stopped.

use nsh_core::element::desktop::{WindowRef, on_reopen};
use nsh_core::platform::Os;
use nsh_core::prelude::*;

#[derive(Clone, Copy)]
pub(crate) struct MainWindow {
    open: Signal<bool>,
    /// The window as it opened last. Refs of one id are equal, so every write counts: a new one has a new state.
    handle: Signal<Option<WindowRef>>,
}

impl MainWindow {
    pub(crate) fn new() -> Self {
        MainWindow { open: signal(true), handle: signal_with(None, SignalEquals::Never) }
    }

    pub(crate) fn is_open(self) -> bool {
        self.open.get()
    }

    /// The window opened, or closed: `lib.rs` says so, where it builds it.
    pub(crate) fn opened(self, window: WindowRef) {
        self.handle.set(Some(window));
    }

    pub(crate) fn closed(self) {
        self.open.set(false);
    }

    /// Open, and it has said where it is: what it shows is built, and can be scrolled (tracked).
    pub(crate) fn is_ready(self) -> bool {
        self.open.get() && self.handle.with(|h| h.as_ref().and_then(|h| h.state())).is_some()
    }

    /// Open and not minimized (tracked). A window that has not reported yet counts as shown.
    pub(crate) fn in_sight(self) -> bool {
        self.open.get() && !self.handle.with(|h| h.as_ref().and_then(|h| h.state())).is_some_and(|s| s.minimized)
    }

    /// Whether the keyboard is in it, not in a Bottom View window of its own or another app (tracked).
    pub(crate) fn has_keys(self) -> bool {
        self.open.get() && self.handle.with(|h| h.as_ref().and_then(|h| h.state())).is_none_or(|s| s.focused)
    }

    /// Shows the window if it is closed or minimized. Behind other apps' windows macOS brings it forward by itself.
    pub(crate) fn show(self) {
        untracked(|| {
            if !self.open.get() {
                self.open.set(true);
            } else if !self.in_sight() {
                self.handle.with(|h| h.iter().for_each(|h| h.focus()));
            }
        });
    }

    /// Shows the window and gives it the keyboard: something shows in it that was asked for in a window of a page.
    pub(crate) fn come_forward(self) {
        self.show();
        self.handle.with_untracked(|h| h.iter().for_each(|h| h.focus()));
    }

    /// Shows the window on a press on the Dock icon, and for a file opened from Finder. macOS only: elsewhere the
    /// app ends with its window.
    pub(crate) fn install(self) {
        if os() == Os::MacOs {
            on_reopen(move || self.show());
        }
    }
}
