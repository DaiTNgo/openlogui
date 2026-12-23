//! This computer as a Device: its key and the words Breaks and labels name it
//! by (the app's `kit::os_words` re-exports them).

use crate::files::picker::Platform;

/// The Device key of files on this computer, as stored and compared (not shown).
pub const LOCAL_DEVICE: &str = "This Mac";

/// This computer, as a heading or a Device: "This Mac".
pub fn this_computer(p: Platform) -> &'static str {
    match p {
        Platform::MacOs => "This Mac",
        Platform::Windows => "This PC",
        Platform::Linux => "This Computer",
    }
}

/// A Device as shown: [`LOCAL_DEVICE`] is this computer's word, any other its name.
pub fn shown_device(p: Platform, device: &str) -> String {
    if device == LOCAL_DEVICE { this_computer(p).to_string() } else { device.to_string() }
}

/// A source label (`<device>:<path>`, `<device>$ <command>`) as shown: a
/// leading [`LOCAL_DEVICE`] becomes this computer's word.
pub fn shown_source(p: Platform, label: &str) -> String {
    match label.strip_prefix(LOCAL_DEVICE) {
        Some(rest) if rest.starts_with(':') || rest.starts_with('$') => format!("{}{rest}", this_computer(p)),
        _ => label.to_string(),
    }
}

pub fn shown_device_here(device: &str) -> String {
    shown_device(Platform::current(), device)
}

pub fn shown_source_here(label: &str) -> String {
    shown_source(Platform::current(), label)
}
