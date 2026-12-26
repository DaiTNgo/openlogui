//! Text builders: mono, UI and caption text, Syntax Color, Shortcut labels.

use super::text;
use log_core::model::LogLevel;
use log_core::syntax_color::{Scope, TokenKind, tokenize};
use log_core::files::picker::Platform;
use crate::kit::tokens::{Palette, AppTheme};
use nsh_base::theme;
use nsh_core::prelude::*;
use crate::kit::data_font;
use crate::kit::mono_family;
use crate::kit::sans;

/// The interface's monospace text: `text_xs()`, whatever the Data Font Size is.
pub(crate) fn mono(s: impl IntoReactive<SharedString>) -> Text {
    text(s).font_family(mono_family()).text_xs().whitespace_nowrap()
}

/// The text of a log line: the data font at the Data Font Size.
pub(crate) fn log_mono(s: impl IntoReactive<SharedString>) -> Text {
    text(s).font_family(mono_family()).text_size(px(data_font::size())).whitespace_nowrap()
}

pub(crate) fn ui(s: impl IntoReactive<SharedString>) -> Text {
    text(s).font_family(sans()).text_xs().whitespace_nowrap()
}

/// The view that is the selectable area of one text ([`selectable_area`]).
#[cfg(target_os = "windows")]
pub(crate) type SelectableArea = View;
#[cfg(not(target_os = "windows"))]
pub(crate) type SelectableArea = Text;

/// What to call `.selectable(true)` on to select in `t` alone. The text itself, so a log row has no view more; but
/// on Windows a view around it: nsh 0.11 looks for an area's texts among its children there
/// (`selectable_view.rs`, `Texts::of`), so a text that is its own area has nothing to select.
#[cfg(target_os = "windows")]
pub(crate) fn selectable_area(t: Text) -> SelectableArea {
    view().flex_none().child(t)
}
#[cfg(not(target_os = "windows"))]
pub(crate) fn selectable_area(t: Text) -> SelectableArea {
    t
}

/// `s` as it is, or cut in the middle with `…` so that it holds `max` characters: for a name inside a
/// sentence or a label, where the text's own ellipsis cannot reach.
pub(crate) fn cut_middle(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        return s.to_string();
    }
    let head = (max - 1) / 2;
    let tail = max - 1 - head;
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(&chars[chars.len() - tail..]);
    out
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

/// "2 on", the summary of a [`crate::kit::panel_head`] and of a card's head: how many conditions or rules are on.
/// `held`: the word for them being kept but not applied now ("off", "paused"). Nothing at zero.
pub(crate) fn on_count(n: usize, held: Option<&str>) -> SharedString {
    match (n, held) {
        (0, _) => SharedString::default(),
        (n, None) => format!("{n} on").into(),
        (n, Some(held)) => format!("{n} on · {held}").into(),
    }
}

/// Text with Syntax Color: stretches of it in the color of their token.
pub(crate) fn colored(line: &str, size: f32) -> Text {
    let mut out = log_mono("").text_size(px(size)).text_color(theme().syn_text());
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
pub fn shortcut_label(stroke: &str, platform: Platform) -> String {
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

/// The keys of `stroke` one by one, as a [`crate::kit::key_caps`] writes them: `⇧`, `⌘`, `P`, or `Ctrl`,
/// `Shift`, `P`. They are [`shortcut_label`]'s, but a cap has room for `Esc`, `Tab` and `Enter` in place of
/// their glyphs. A text nsh cannot parse is one key.
pub(crate) fn stroke_keys(stroke: &str, platform: Platform) -> Vec<String> {
    use nsh_core::keymap::{Keystroke, Modifiers};
    use nsh_core::platform::Os;
    let (os, apple) = match platform {
        Platform::MacOs => (Os::MacOs, true),
        Platform::Windows => (Os::Windows, false),
        Platform::Linux => (Os::Linux, false),
    };
    let Ok(k) = Keystroke::parse_with(stroke, apple) else { return vec![stroke.to_string()] };
    let k = k.pressed(!apple);
    let m = k.modifiers;
    let held: [(bool, &str); 4] = if apple {
        [(m.ctrl, "⌃"), (m.alt, "⌥"), (m.shift, "⇧"), (m.cmd, "⌘")] // key-sign-ok: macOS only
    } else {
        [(m.ctrl, "Ctrl"), (m.alt, "Alt"), (m.shift, "Shift"), (m.cmd, if os == Os::Windows { "Win" } else { "Super" })]
    };
    let mut keys: Vec<String> = held.into_iter().filter(|(on, _)| *on).map(|(_, name)| name.to_string()).collect();
    let key = Keystroke { modifiers: Modifiers::default(), ..k }.label(os, apple);
    keys.push(match key.as_str() {
        "⎋" => "Esc".to_string(),
        "⇥" => "Tab".to_string(),
        "↩" => "Enter".to_string(),
        _ => key,
    });
    keys
}

/// A colored stretch of a row: byte offsets in the row's text, `0xRRGGBB`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub color: u32,
}

/// The text color of a level: only Error / Fatal and Warn are colored, so
/// that they stand out of the lines around them.
pub fn level_color(p: &Palette, level: LogLevel) -> u32 {
    match level {
        LogLevel::Fatal | LogLevel::Error => p.lv_error(),
        LogLevel::Warn => p.lv_warn(),
        LogLevel::Info => p.lv_info(),
        _ => p.lv_debug(),
    }
}

pub(crate) fn token_color(p: &Palette, kind: TokenKind) -> u32 {
    match kind {
        TokenKind::Timestamp => p.syn_time(),
        TokenKind::Level(l) => level_color(p, l),
        TokenKind::StackTrace => p.syn_stack(),
        TokenKind::CausedBy => p.syn_caused(),
        TokenKind::Module => p.syn_module(),
        TokenKind::Number => p.syn_number(),
        TokenKind::String => p.syn_string(),
        TokenKind::Identifier => p.syn_ident(),
        TokenKind::Key => p.syn_key(),
    }
}

/// Syntax Color of a whole stored line (Raw View).
pub fn spans_of(line: &str, p: &Palette) -> Vec<Span> {
    tokenize(line, Scope::Line).into_iter().map(|t| Span { start: t.range.start, end: t.range.end, color: token_color(p, t.kind) }).collect()
}

/// A Keymap shortcut as nsh writes keystrokes (`cmd-alt-b` -> `mod+alt+b`).
pub(crate) fn stroke_of(s: &log_core::keymap::Shortcut) -> String {
    let mut out = String::new();
    if s.cmd {
        out.push_str("mod+");
    }
    if s.ctrl {
        out.push_str("ctrl+");
    }
    if s.alt {
        out.push_str("alt+");
    }
    if s.shift {
        out.push_str("shift+");
    }
    // nsh writes the plus key as `plus`.
    out.push_str(if s.key == "+" { "plus" } else { &s.key });
    out
}

/// The Shortcut of `c` in `km` as `platform` writes it (its first one), or "" when it has none.
pub(crate) fn shortcut_in(km: &log_core::keymap::Keymap, c: log_core::keymap::Command, platform: Platform) -> String {
    km.shortcuts(c).first().map(|s| shortcut_label(&stroke_of(s), platform)).unwrap_or_default()
}

/// `name` with its shortcut after it, as a tooltip or a menu item says it: `Bottom View  ⌘J`.
pub(crate) fn with_key(name: &str, key: &str) -> String {
    if key.is_empty() { name.to_string() } else { format!("{name}  {key}") }
}

/// [`with_key`] for a text that says more after " — ": the key goes after the name, before the rest.
pub(crate) fn keyed(text: &str, key: &str) -> String {
    match text.split_once(" — ") {
        Some((name, rest)) => format!("{} — {rest}", with_key(name, key)),
        None => with_key(text, key),
    }
}

/// `mod+alt+b` -> `⌥⌘B` on macOS, `Ctrl+Alt+B` on Windows and Linux, as the
/// running platform writes it (one label path: `kit::shortcut_label`).
pub fn key_label(stroke: &str) -> String {
    shortcut_label(stroke, log_core::files::picker::Platform::current())
}
