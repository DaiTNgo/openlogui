//! Masking: the first step of a Pattern (design D3, change `line-patterns`).
//!
//! Values that are values whatever the log are replaced by [`WILD`] before
//! Drain sees the message, so Drain never spends its similarity on them:
//! Compare's normalizer as it is (`compare::normalize`: UUIDs, long hex,
//! numbers with their unit, dates and times), plus two rules for Patterns
//! only (Compare must show every difference, so it does not get them):
//!
//! - the value after `name=`: it starts with a letter or `_` and runs to
//!   whitespace or one of `, ; & ) ] }`, or to the closing quote when it
//!   starts with one; an empty value is left as it is;
//! - URLs (`scheme://…`) and paths of two segments or more
//!   (`/api/v1/orders/52`, `~/x/y`, `./a/b`), a trailing `.`, `,`, `;` or
//!   `:` outside. A single segment (`/health`) is left.
//!
//! Words that merely hold a digit and quoted strings are not masked: Drain
//! decides for them from the data.

use crate::compare::{self, BLANK};
use std::ops::Range;

/// What stands for "a value that changes here" in a masked message, in a
/// template and on screen: the same character Compare blanks with.
pub const WILD: char = BLANK;

/// Bytes of [`WILD`] in UTF-8.
const WILD_LEN: usize = WILD.len_utf8();

/// A message with its values masked, and where they were.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Masked {
    /// The message with every value replaced by [`WILD`].
    pub text: String,
    /// The byte range in the original message of each value, in order: the
    /// n-th is the n-th [`WILD`] that masking put in `text`.
    pub values: Vec<Range<usize>>,
}

impl Masked {
    /// The byte range of the original message that the bytes `masked` of
    /// `text` stand for. `masked` starts and ends between characters.
    pub fn original(&self, masked: Range<usize>) -> Range<usize> {
        self.original_at(masked.start, true)..self.original_at(masked.end, false)
    }

    /// Where byte `pos` of `text` is in the original message. A position
    /// inside a masked value (it has none on a character boundary) goes to
    /// the value's start when `start`, else to its end.
    fn original_at(&self, pos: usize, start: bool) -> usize {
        // Bytes the original has beyond `text` before the value looked at
        // (negative: a value shorter than the `∅` that replaced it).
        let mut extra = 0isize;
        let shift = |pos: usize, extra: isize| (pos as isize + extra) as usize;
        for v in &self.values {
            let at = (v.start as isize - extra) as usize;
            let end = at + WILD_LEN;
            if pos <= at {
                return shift(pos, extra);
            }
            if pos < end {
                return if start { v.start } else { v.end };
            }
            extra += v.len() as isize - WILD_LEN as isize;
        }
        shift(pos, extra)
    }
}

/// Mask the values of `message`.
pub fn mask(message: &str) -> Masked {
    let mut ranges = compare::normalize(message).values;
    let own = ranges.len();
    extra_ranges(message, &mut ranges);
    if ranges.len() > own {
        ranges.sort_by_key(|r| (r.start, r.end));
        ranges = merge(ranges);
    }
    let mut text = String::with_capacity(message.len());
    let mut at = 0;
    for r in &ranges {
        text.push_str(&message[at..r.start]);
        text.push(WILD);
        at = r.end;
    }
    text.push_str(&message[at..]);
    Masked { text, values: ranges }
}

/// Ranges that overlap become one; ranges that only touch stay apart.
fn merge(ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for r in ranges {
        match out.last_mut() {
            Some(last) if r.start < last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

/// The ranges the two extra rules find, appended in any order.
fn extra_ranges(message: &str, out: &mut Vec<Range<usize>>) {
    let b = message.as_bytes();
    // `:` and `=` and `/` `~` `.` are the only bytes that can start one.
    if !b.iter().any(|&c| matches!(c, b'=' | b'/' | b':')) {
        return;
    }
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'=' => {
                if let Some(r) = key_value_at(message, i) {
                    out.push(r);
                }
            }
            b':' if b[i + 1..].starts_with(b"//") => {
                if let Some(r) = url_at(message, i) {
                    out.push(r);
                }
            }
            b'/' | b'~' | b'.' => {
                if let Some(r) = path_at(message, i) {
                    // The path is taken whole: nothing inside it starts one.
                    i = r.end.max(i + 1);
                    out.push(r);
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
}

/// The value of `name=value` when `eq` is the `=`.
fn key_value_at(message: &str, eq: usize) -> Option<Range<usize>> {
    let b = message.as_bytes();
    if b.get(eq + 1) == Some(&b'=') || (eq > 0 && b[eq - 1] == b'=') {
        return None;
    }
    // The key: letters, digits, `_`, `.` and `-` before the `=`, starting
    // with a letter or `_` and not inside a longer word.
    let mut k = eq;
    while k > 0 && (b[k - 1].is_ascii_alphanumeric() || matches!(b[k - 1], b'_' | b'.' | b'-')) {
        k -= 1;
    }
    if k == eq || !(b[k].is_ascii_alphabetic() || b[k] == b'_') {
        return None;
    }
    if k > 0 && b[k - 1] >= 0x80 {
        return None;
    }
    let v = eq + 1;
    let first = *b.get(v)?;
    if first == b'"' || first == b'\'' {
        let mut j = v + 1;
        while j < b.len() {
            if b[j] == b'\\' {
                j += 2;
                continue;
            }
            if b[j] == first {
                return Some(v..j + 1);
            }
            j += 1;
        }
        return None;
    }
    let c = message[v..].chars().next()?;
    if !(c.is_alphabetic() || c == '_') {
        return None;
    }
    let mut end = v;
    for (off, ch) in message[v..].char_indices() {
        if ch.is_whitespace() || matches!(ch, ',' | ';' | '&' | ')' | ']' | '}') {
            break;
        }
        end = v + off + ch.len_utf8();
    }
    let end = trim_end(message, v, end, &['.']);
    (end > v).then_some(v..end)
}

/// `end` moved back over trailing characters of `trim` (not before `from`).
fn trim_end(message: &str, from: usize, mut end: usize, trim: &[char]) -> usize {
    while end > from {
        let Some(c) = message[from..end].chars().next_back() else { break };
        if !trim.contains(&c) {
            break;
        }
        end -= c.len_utf8();
    }
    end
}

/// Whether a URL or a path stops at `c`.
fn ends_link(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '<' | '>' | ')' | ']' | '}')
}

/// The end of the run of a URL or path that starts at `from`.
fn link_end(message: &str, from: usize) -> usize {
    let mut end = from;
    for (off, ch) in message[from..].char_indices() {
        if ends_link(ch) {
            break;
        }
        end = from + off + ch.len_utf8();
    }
    trim_end(message, from, end, &['.', ',', ';', ':'])
}

/// The URL whose `://` starts at `colon`.
fn url_at(message: &str, colon: usize) -> Option<Range<usize>> {
    let b = message.as_bytes();
    let mut s = colon;
    while s > 0 && (b[s - 1].is_ascii_alphanumeric() || matches!(b[s - 1], b'+' | b'.' | b'-')) {
        s -= 1;
    }
    // A scheme starts with a letter; skip the digits and dots before it.
    while s < colon && !b[s].is_ascii_alphabetic() {
        s += 1;
    }
    if s == colon || (s > 0 && is_word_byte(b[s - 1])) {
        return None;
    }
    let end = link_end(message, colon + 3);
    (end > colon + 3).then_some(s..end)
}

/// The path that starts at byte `s` (`/…`, `~/…`, `./…`, `../…`), when it
/// has two segments or more.
fn path_at(message: &str, s: usize) -> Option<Range<usize>> {
    let b = message.as_bytes();
    if s > 0 && (is_word_byte(b[s - 1]) || matches!(b[s - 1], b'/' | b'.' | b'~')) {
        return None;
    }
    let rest = &message[s..];
    let prefix = if rest.starts_with("../") {
        3
    } else if rest.starts_with("./") || rest.starts_with("~/") {
        2
    } else if rest.starts_with('/') {
        1
    } else {
        return None;
    };
    let end = link_end(message, s);
    if end < s + prefix {
        return None;
    }
    let segments = message[s + prefix..end].split('/').filter(|p| !p.is_empty()).count();
    (segments >= 2).then_some(s..end)
}

/// The tokens of a masked message: runs of non-whitespace, as byte ranges
/// of `text`.
pub fn tokens(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        if c.is_whitespace() {
            if let Some(s) = start.take() {
                out.push(s..i);
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        out.push(s..text.len());
    }
    out
}

/// A message masked and split into tokens, kept with where each token is in
/// the original message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analyzed {
    pub masked: Masked,
    spans: Vec<Range<usize>>,
}

impl Analyzed {
    pub fn new(message: &str) -> Self {
        let masked = mask(message);
        let spans = tokens(&masked.text);
        Self { masked, spans }
    }

    /// How many tokens.
    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// The masked text of token `i`.
    pub fn token(&self, i: usize) -> &str {
        &self.masked.text[self.spans[i].clone()]
    }

    /// The masked tokens.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.spans.iter().map(|r| &self.masked.text[r.clone()])
    }

    /// The byte range of token `i` in the masked text.
    pub fn span(&self, i: usize) -> Range<usize> {
        self.spans[i].clone()
    }

    /// Token `i` as the original message `message` (the one analyzed) has it.
    pub fn original_token<'a>(&self, message: &'a str, i: usize) -> &'a str {
        &message[self.masked.original(self.spans[i].clone())]
    }

    /// What `message` (the one analyzed) has where the `nth` `∅` of token `i`
    /// stands: the masked value, or a `∅` the message itself has.
    pub fn original_wild<'a>(&self, message: &'a str, i: usize, nth: usize) -> Option<&'a str> {
        let (off, _) = self.token(i).match_indices(WILD).nth(nth)?;
        let at = self.spans[i].start + off;
        Some(&message[self.masked.original(at..at + WILD_LEN)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(s: &str) -> String {
        mask(s).text
    }

    #[test]
    fn name_values_are_masked() {
        assert_eq!(m("request user=u41"), "request user=∅");
        assert_eq!(m("request user=u4"), m("request user=u41"));
        assert_eq!(m("user=bob, ok"), "user=∅, ok");
        assert_eq!(m("(user=bob)"), "(user=∅)");
    }

    #[test]
    fn a_quoted_value_runs_to_its_closing_quote() {
        assert_eq!(m("msg=\"a b\" end"), "msg=∅ end");
        assert_eq!(m("msg='a b' end"), "msg=∅ end");
        assert_eq!(m("msg=\"a \\\" b\" end"), "msg=∅ end");
        // Unterminated: left as it is.
        assert_eq!(m("msg=\"a b end"), "msg=\"a b end");
    }

    #[test]
    fn an_empty_or_odd_value_is_kept() {
        assert_eq!(m("name= x"), "name= x");
        assert_eq!(m("name="), "name=");
        assert_eq!(m("a==b"), "a==b");
        assert_eq!(m("user=4abc"), "user=4abc");
    }

    #[test]
    fn a_trailing_dot_stays_outside() {
        assert_eq!(m("by user=bob."), "by user=∅.");
        assert_eq!(m("see https://x.io/a."), "see ∅.");
    }

    #[test]
    fn paths_of_two_segments_or_more_are_masked() {
        assert_eq!(m("GET /health 200"), "GET /health ∅");
        assert_eq!(m("GET /api/v1/orders/52 ok"), "GET ∅ ok");
        assert_eq!(m("open ~/x/y: no"), "open ∅: no");
        assert_eq!(m("open ./a/b, no"), "open ∅, no");
        assert_eq!(m("open ../a/b no"), "open ∅ no");
        assert_eq!(m("and/or, 3/5"), "and/or, ∅/∅");
    }

    #[test]
    fn urls_are_masked_whole() {
        assert_eq!(m("fetch https://x.io/a?b=c&d=e now"), "fetch ∅ now");
        assert_eq!(m("fetch (http://x.io/a) now"), "fetch (∅) now");
        assert_eq!(m("ws://host:80/p ok"), "∅ ok");
    }

    #[test]
    fn three_requests_of_one_shape_are_one_text() {
        let a = m("request user=u41 path=/api/v1/orders/52");
        assert_eq!(a, "request user=∅ path=∅");
        assert_eq!(m("request user=u4 path=/api/v1/orders/7"), a);
        assert_eq!(m("request user=bob path=/api/v1/cart/3"), a);
    }

    #[test]
    fn compares_masks_are_kept() {
        assert_eq!(
            m("retry 3/5 after 214ms for order 7f3a9c2e-1b4d-4e8a-9f00-2c1d3e4f5a6b"),
            "retry ∅/∅ after ∅ for order ∅"
        );
    }

    #[test]
    fn original_ranges_follow_the_masked_text() {
        let msg = "retry 3/5 after 214ms for bob";
        let a = Analyzed::new(msg);
        assert_eq!(a.iter().collect::<Vec<_>>(), ["retry", "∅/∅", "after", "∅", "for", "bob"]);
        assert_eq!(a.original_token(msg, 1), "3/5");
        assert_eq!(a.original_token(msg, 3), "214ms");
        assert_eq!(a.original_token(msg, 5), "bob");
        assert_eq!(a.original_token(msg, 0), "retry");
    }

    #[test]
    fn nothing_to_mask_is_the_same_text() {
        assert_eq!(m("plain words only"), "plain words only");
        assert_eq!(m(""), "");
    }
}
