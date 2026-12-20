//! Bookmarks as Markdown and PNG exports, off the UI thread.

use crate::files::reading::clock;
use crate::ws::SharedSpace;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use super::{Bookmark};

// ----- exports, off the UI thread ----------------------------------------------

/// The files an Export… of the Bookmarks writes, from the path the user picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportNames {
    /// The path without its `.md` or `.png` (any other extension stays part of the name).
    pub stem: std::path::PathBuf,
    /// `<stem>.md`.
    pub markdown: std::path::PathBuf,
}

impl ExportNames {
    /// `<stem>-<n>.png`, `n` from 1.
    pub fn image(&self, n: usize) -> std::path::PathBuf {
        let mut s = self.stem.clone().into_os_string();
        s.push(format!("-{n}.png"));
        s.into()
    }
}

/// The names of an Export… to `picked`: a `.md` or `.png` the user typed is
/// dropped, so `incident.md` gives `incident.md` and `incident-1.png`, never
/// `incident.md.png`; the extension does not choose what is written.
pub fn export_names(picked: &std::path::Path) -> ExportNames {
    let drop = picked.extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("png"));
    let stem = if drop { picked.with_extension("") } else { picked.to_path_buf() };
    let mut md = stem.clone().into_os_string();
    md.push(".md");
    ExportNames { stem, markdown: md.into() }
}

/// Rows `rows` of `sp` as stored, one a line (blocking: they are read).
pub fn lines_text_in(sp: &SharedSpace, rows: &[usize]) -> String {
    rows.iter().filter_map(|&r| sp.space.raw(r).map(|(t, _)| t)).collect::<Vec<_>>().join("\n")
}

/// A Bookmark's file and its first and last line numbers ([`Ws::range_of`]).
pub fn range_in(sp: &SharedSpace, b: &Bookmark) -> (String, usize, usize) {
    let line = |r: usize| sp.space.place(r).map_or(r + 1, |(_, l)| l + 1);
    let mut nums: Vec<usize> = b.gone.iter().map(|g| g.line).chain(b.rows.iter().map(|&r| line(r))).collect();
    nums.sort_unstable();
    let file = match b.rows.first() {
        Some(&r) => sp.space.place(r).map(|(f, _)| sp.space.files[f].name.clone()).unwrap_or_default(),
        None => b.gone.first().map(|g| g.name.clone()).unwrap_or_default(),
    };
    (file, nums.first().copied().unwrap_or(0), nums.last().copied().unwrap_or(0))
}

/// "10:00:12 · 2.4 s": the time of a card's first line held, then the Δt of
/// its lines when two of them or more have a timestamp. What the card's head
/// shows ([`crate::marks::bookmarks`]) and the Markdown's step heading (blocking:
/// it reads the lines).
pub fn card_time_in(sp: &SharedSpace, b: &Bookmark) -> String {
    let time = b.rows.first().and_then(|&r| sp.space.parsed(r, 1).first().map(|r| clock(r.time()))).unwrap_or_default();
    match crate::inspector::time_band::card_span(&sp.space, &b.rows) {
        Some(span) if time.is_empty() => span.text(),
        Some(span) => format!("{time} · {}", span.text()),
        None => time,
    }
}

/// A code fence longer than any run of backticks in `body`, so a log line
/// with ``` in it does not end the block.
pub(super) fn fence_for(body: &str) -> String {
    let (mut run, mut longest) = (0usize, 0usize);
    for c in body.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    "`".repeat((longest + 1).max(3))
}

/// The Bookmarks `list` as Markdown (what Export… writes; blocking):
/// one step per Bookmark, in the order of the Bookmarks tab. Its heading has
/// the number, the file and line range, the time and the Δt; the note is its
/// own quote, "Why these lines matter", not part of the heading; the lines
/// still held follow in a code block with their numbers in the file, whole
/// (lines no longer held are left out). `images` are the files of the
/// list's picture ([`crate::marks::export`]), linked at the top; none for
/// the clipboard, which has no files beside it.
pub fn bookmarks_markdown_in(sp: &SharedSpace, list: &[Bookmark], title: &str, images: &[String]) -> String {
    let mut out = format!("# {title} — Bookmarks\n\n");
    for image in images {
        out.push_str(&format!("![Bookmarks]({image})\n\n"));
    }
    for (i, b) in list.iter().enumerate() {
        let (file, lo, hi) = range_in(sp, b);
        let range = if hi != lo { format!("{lo}–{hi}") } else { lo.to_string() };
        out.push_str(&format!("## Step {} · {file} : {range}", i + 1));
        let time = card_time_in(sp, b);
        if !time.is_empty() {
            out.push_str(&format!(" · {time}"));
        }
        if let Some(by) = &b.by {
            out.push_str(&format!(" · by {by}"));
        }
        out.push_str("\n\n");
        if !b.note.trim().is_empty() {
            for (n, line) in b.note.lines().enumerate() {
                let head = if n == 0 { "**Why these lines matter:** " } else { "" };
                out.push_str(&format!("> {head}{line}\n"));
            }
            out.push('\n');
        }
        if !b.rows.is_empty() {
            let numbered: Vec<(usize, String)> = b.rows.iter().filter_map(|&r| sp.space.raw(r).map(|(t, _)| (sp.space.place(r).map_or(r + 1, |(_, l)| l + 1), t.to_string()))).collect();
            let width = numbered.iter().map(|(n, _)| n.to_string().len()).max().unwrap_or(1);
            let body = numbered.iter().map(|(n, t)| format!("{n:>width$}  {t}")).collect::<Vec<_>>().join("\n");
            let fence = fence_for(&body);
            out.push_str(&format!("{fence}\n{body}\n{fence}\n\n"));
        }
    }
    out
}

/// Runs `write` (reading lines and writing a file) on a thread of the
/// blocking pool, not the UI thread: an export of many lines does not
/// freeze the window. A write that could not run says so as an error.
pub async fn write_off_ui(write: impl FnOnce() -> std::io::Result<()> + Send + 'static) -> std::io::Result<()> {
    #[cfg(any(test, feature = "testing"))]
    let write = {
        let ui = std::thread::current().id();
        move || {
            crate::diagnostics::probe::export_on(std::thread::current().id() != ui);
            write()
        }
    };
    blocking(write).await.unwrap_or_else(|e| Err(std::io::Error::other(e.to_string())))
}
