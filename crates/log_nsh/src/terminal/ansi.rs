//! A line as a command printed it, its ANSI colors in the palette's.

use crate::kit::*;
use crate::kit::tokens::Palette;
use nsh_core::prelude::*;

/// A line as a command printed it: its ANSI colors in the palette's
/// (`crate::kit::ansi`), the rest in `color`, no escape shown.
/// Parsed once per line and color (`ansi::parse_cached`): a row scrolled
/// back into sight does not parse it again.
pub(crate) fn ansi_text(p: &Palette, raw: &str, color: u32) -> Text {
    let parsed = crate::kit::ansi::parse_cached(p, raw, color);
    let (plain, spans) = (&parsed.0, &parsed.1);
    if spans.is_empty() {
        return mono(plain.clone()).text_color(rgb(color));
    }
    let mut out = mono("").text_color(rgb(color));
    let mut at = 0;
    for &(ref r, look) in spans {
        if r.start > at {
            out = out.child(SharedString::from(plain[at..r.start].to_string()));
        }
        let mut t = text(SharedString::from(plain[r.clone()].to_string())).text_color(rgb(look.fg));
        if let Some(bg) = look.bg {
            t = t.bg(rgb(bg));
        }
        if look.bold {
            t = t.font_weight(FontWeight::BOLD);
        }
        if look.italic {
            t = t.italic();
        }
        if look.underline {
            t = t.underline();
        }
        out = out.child(t);
        at = r.end;
    }
    if at < plain.len() {
        out = out.child(SharedString::from(plain[at..].to_string()));
    }
    out
}
