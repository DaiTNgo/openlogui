//! A flood of output made into a bounded number of lines: the bytes a command prints cut into
//! lines ([`Lines`]), their colors carried ([`Colors`]), and the lines a console keeps ([`keep`]).

use super::Kind;
use crate::kit::ansi::Carry;
use std::time::Duration;

/// How long the app draws and hears keys (a Stop) between two pieces of a flood: the next one
/// takes all that came until then.
pub(crate) const FLOOD_PAUSE: Duration = Duration::from_millis(8);

/// The longest line, in bytes: one with no end to it is shown in pieces of this.
const LONGEST: usize = 64 * 1024;

/// The longest mark of the Terminal's own shell: a folder's path and `$HOME`.
const MARK: usize = 10 * 1024;

/// The most lines a console keeps (the Terminal's, the result view of a Commands tab), and the
/// most bytes of them: past it the oldest go.
pub(crate) const LINES_KEPT: usize = 10_000;
const BYTES_KEPT: usize = 8 * 1024 * 1024;

/// The first line of a console that dropped lines.
pub(crate) const OLDER_GONE: &str = "Older lines are gone: a console keeps the newest 10,000 (8 MB at most)";

/// Bytes as they come, cut into lines.
#[derive(Default)]
pub(crate) struct Lines {
    buf: Vec<u8>,
}

impl Lines {
    /// The lines `b` ends, without their `\n` and the `\r` before it, and the pieces of one that
    /// got too long. Such a piece ends before a mark (`\x1e`), so no mark is cut, else after a
    /// `\r` (a progress bar), else between two characters.
    pub(crate) fn feed(&mut self, b: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(b);
        let mut got = Vec::new();
        let mut from = 0;
        while let Some(i) = self.buf[from..].iter().position(|&c| c == b'\n') {
            got.push(text(&self.buf[from..from + i]));
            from += i + 1;
        }
        while self.buf.len() - from > LONGEST {
            let at = from + cut(&self.buf[from..from + LONGEST]);
            got.push(text(&self.buf[from..at]));
            from = at;
        }
        self.buf.drain(..from);
        got
    }

    /// The output ended: the line left with no `\n`.
    pub(crate) fn rest(&mut self) -> Option<String> {
        (!self.buf.is_empty()).then(|| text(&std::mem::take(&mut self.buf)))
    }
}

/// Where the long line `b` is cut: 1 to all of it.
fn cut(b: &[u8]) -> usize {
    let last = |what: u8| b.iter().rposition(|&c| c == what);
    if let Some(i) = last(0x1e).filter(|&i| i > 0 && b.len() - i < MARK) {
        return i;
    }
    if let Some(i) = last(b'\r') {
        return i + 1;
    }
    match std::str::from_utf8(b) {
        // The last character goes on after `b`.
        Err(e) if e.error_len().is_none() && e.valid_up_to() > 0 => e.valid_up_to(),
        _ => b.len(),
    }
}

fn text(b: &[u8]) -> String {
    let end = b.iter().rposition(|&c| c != b'\r').map_or(0, |i| i + 1);
    String::from_utf8_lossy(&b[..end]).into_owned()
}

/// [`Carry`], at no cost while the output has no color (most floods).
#[derive(Default)]
pub(crate) struct Colors {
    carry: Carry,
    seen: bool,
}

impl Colors {
    pub(crate) fn carry(&mut self, lines: Vec<String>) -> Vec<String> {
        lines
            .into_iter()
            .map(|l| {
                self.seen = self.seen || l.contains(['\u{1b}', '\u{9b}']);
                if self.seen { self.carry.carry(&l) } else { l }
            })
            .collect()
    }
}

/// A line a console keeps.
pub(crate) trait Said {
    fn said(kind: Kind, text: String) -> Self;
    fn text(&self) -> &str;
}

impl Said for (Kind, String) {
    fn said(kind: Kind, text: String) -> Self {
        (kind, text)
    }
    fn text(&self) -> &str {
        &self.1
    }
}

/// Adds `new` to the end of `lines`; past [`LINES_KEPT`] the oldest go and [`OLDER_GONE`] is the
/// first line. How many places the lines still there moved up.
pub(crate) fn keep<T: Said>(lines: &mut Vec<T>, new: impl IntoIterator<Item = T>) -> usize {
    lines.extend(new);
    let mut bytes: usize = lines.iter().map(|l| l.text().len()).sum();
    if lines.len() <= LINES_KEPT && bytes <= BYTES_KEPT {
        return 0;
    }
    // The first line kept; the note takes a place too.
    let mut at = 0;
    while at + 1 < lines.len() && (lines.len() - at >= LINES_KEPT || bytes > BYTES_KEPT) {
        bytes -= lines[at].text().len();
        at += 1;
    }
    if at == 0 {
        return 0;
    }
    lines.drain(1..at);
    lines[0] = T::said(Kind::Note, OLDER_GONE.to_string());
    at - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_come_in_pieces() {
        let mut l = Lines::default();
        assert!(l.feed(b"one").is_empty());
        assert_eq!(l.feed(b" line\r\n\ntwo\nthr"), vec!["one line", "", "two"]);
        assert_eq!(l.rest().as_deref(), Some("thr"));
        assert_eq!(l.rest(), None);
        // A character cut between two pieces.
        assert!(l.feed(&"é".as_bytes()[..1]).is_empty());
        assert_eq!(l.feed(&[&"é".as_bytes()[1..], b"\n"].concat()), vec!["é"]);
    }

    #[test]
    fn a_line_with_no_end_is_given_in_pieces_and_nothing_is_lost() {
        let mut l = Lines::default();
        let (mut got, mut fed) = (String::new(), String::new());
        for _ in 0..40 {
            // 3 bytes a character: no piece ends inside one.
            let b = "€".repeat(5_001);
            for p in l.feed(b.as_bytes()) {
                assert!(p.len() <= LONGEST);
                got.push_str(&p);
            }
            assert!(l.buf.len() <= LONGEST);
            fed.push_str(&b);
        }
        got.push_str(&l.rest().unwrap());
        assert!(got == fed);
        // Bytes that are no text at all go through too.
        assert_eq!(l.feed(&vec![0xff; LONGEST + 1]).len(), 1);
    }

    #[test]
    fn a_long_line_is_not_cut_inside_a_mark_or_a_progress_bar() {
        let mut l = Lines::default();
        let long = "x".repeat(LONGEST - 4);
        assert_eq!(l.feed(format!("{long}\u{1e}LNSabR 7").as_bytes()), vec![long.clone()]);
        assert_eq!(l.feed(b"7\n"), vec!["\u{1e}LNSabR 77"]);
        assert_eq!(l.feed(format!("{long}\r50%   ").as_bytes()), vec![long]);
        assert_eq!(l.feed(b"\r100%\n"), vec!["50%   \r100%"]);
    }

    #[test]
    fn a_color_goes_on_to_the_next_lines() {
        let mut c = Colors::default();
        let mut one = |t: &str| c.carry(vec![t.to_string()]).remove(0);
        assert_eq!(one("plain"), "plain");
        assert_eq!(one("\u{1b}[31mred"), "\u{1b}[31mred");
        let next = one("still");
        assert!(next.starts_with('\u{1b}') && next.ends_with("still"), "{next:?}");
    }

    #[test]
    fn a_console_keeps_the_newest_lines_and_says_so() {
        let line = |i: usize| (Kind::Out, format!("line {i}"));
        let mut v: Vec<(Kind, String)> = Vec::new();
        assert_eq!(keep(&mut v, (0..LINES_KEPT).map(line)), 0);
        assert_eq!(v.len(), LINES_KEPT);
        // One more: two go, the note takes one place.
        let old = v.iter().position(|l| l.1 == "line 500").unwrap();
        let moved = keep(&mut v, [line(LINES_KEPT)]);
        assert_eq!((v.len(), moved), (LINES_KEPT, 1));
        assert_eq!(v[0], (Kind::Note, OLDER_GONE.to_string()));
        assert_eq!(v[old - moved].1, "line 500");
        // Again: one goes, and the note is there once.
        assert_eq!(keep(&mut v, [line(LINES_KEPT + 1)]), 1);
        assert_eq!((v.len(), v.iter().filter(|l| l.1 == OLDER_GONE).count()), (LINES_KEPT, 1));
        assert_eq!(v[1].1, "line 3");
        // A piece far over the most.
        keep(&mut v, (0..50_000).map(line));
        assert_eq!((v.len(), v.last().unwrap().1.as_str()), (LINES_KEPT, "line 49999"));
        // Few lines, but long ones.
        keep(&mut v, (0..1_000).map(|_| (Kind::Out, "x".repeat(LONGEST))));
        assert!(v.iter().map(|l| l.1.len()).sum::<usize>() <= BYTES_KEPT + OLDER_GONE.len());
        assert!(v.len() > 100);
    }
}
