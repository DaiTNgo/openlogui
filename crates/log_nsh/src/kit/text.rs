//! Text builders: mono, UI and caption text, Syntax Color, Shortcut labels.

use crate::files::reading::spans_of;
use crate::kit::tokens::{Palette, AppTheme};
use nsh_base::theme;
use nsh_core::prelude::*;
use super::*;

pub(crate) fn mono(s: impl IntoReactive<SharedString>) -> Text {
    text(s).font_family(mono_family()).text_size(px(data_font::size())).whitespace_nowrap()
}

pub(crate) fn ui(s: impl IntoReactive<SharedString>) -> Text {
    text(s).font_family(sans()).text_xs().whitespace_nowrap()
}

/// A small caps-like caption (column headers, section headings).
pub(crate) fn cap(s: impl IntoReactive<SharedString>) -> Text {
    text(s)
        .font_family(sans())
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme().muted_foreground)
        .whitespace_nowrap()
}

/// A section caption (`text_xs()`, `FontWeight::SEMIBOLD`, `MUTED`).
pub(crate) fn section_cap(title: impl IntoReactive<SharedString>) -> Text {
    cap(title)
}

/// Text with Syntax Color: stretches of it in the color of their token.
pub(crate) fn colored(line: &str, size: f32) -> Text {
    let mut out = mono("").text_size(px(size)).text_color(theme().syn_text());
    let mut at = 0usize;
    let pal = Palette::now();
    for s in spans_of(line, &pal) {
        if s.start > at {
            out = out.child(SharedString::from(line[at..s.start].to_string()));
        }
        out = out.child(text(SharedString::from(line[s.start..s.end].to_string())).text_color(rgb(s.color)));
        at = s.end;
    }
    if at < line.len() {
        out = out.child(SharedString::from(line[at..].to_string()));
    }
    out
}

/// A stroke as nsh writes it (`mod+alt+b`) as `platform` writes it, from
/// `Keystroke::label`: Apple HIG on macOS (`⌥⌘B`, order ⌃⌥⇧⌘, ↩, ⎋), else
/// `Ctrl+Alt+B` (`mod` is Ctrl, never Win/Super: `pressed(true)`). A text nsh
/// cannot parse is shown as written.
pub fn shortcut_label(stroke: &str, platform: crate::files::paths::Platform) -> String {
    use crate::files::paths::Platform;
    use nsh_core::keymap::Keystroke;
    use nsh_core::platform::Os;
    let (os, apple) = match platform {
        Platform::MacOs => (Os::MacOs, true),
        Platform::Windows => (Os::Windows, false),
        Platform::Linux => (Os::Linux, false),
    };
    match Keystroke::parse_with(stroke, apple) {
        Ok(k) => k.pressed(!apple).label(os, apple),
        Err(_) => stroke.to_string(),
    }
}
