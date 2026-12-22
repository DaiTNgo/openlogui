//! The Performance Monitor of nsh (the Palette's toggle, or `NSH_FPS` at
//! launch): off, or nsh's whole panel, through its runtime monitor API; while
//! it is on, nsh logs one `nsh::fps` line a second, which the app's own log
//! keeps (`diagnostics::logbuf`). For this run only: nothing is kept.

use nsh_core::FpsMode;

/// Shows the monitor's panel, or turns the monitor off.
pub(crate) fn apply(on: bool) {
    if on {
        nsh_core::prelude::set_fps_mode(FpsMode::Expanded);
    }
    nsh_core::prelude::set_fps_enabled(on);
}

/// `NSH_FPS` asks for the monitor: set to anything but empty, `0` or `false`
/// (as nsh-engine reads it, which this app links in tests only). The platform
/// has then turned the monitor on, so the toggle starts on.
pub(crate) fn by_env() -> bool {
    std::env::var_os("NSH_FPS").is_some_and(|v| !matches!(v.to_str(), Some("" | "0" | "false")))
}
