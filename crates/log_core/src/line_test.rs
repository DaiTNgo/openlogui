//! Testing the lines of a block of bytes read from a file.

use crate::index::RowSpans;
use crate::search_candidates::Candidates;

/// Candidates looked at before a block may be given up on.
const TRIED: usize = 64;
/// A block goes on line by line once more than one line in this many is a
/// candidate: finding each one then costs more than testing every line.
const DENSE: usize = 4;

/// Whether a line is wanted, and where in a block of lines to look for one.
pub(crate) struct LineTest<'a> {
    line: &'a (dyn Fn(&str) -> bool + Sync),
    /// `None`: every line is tested.
    candidates: Option<&'a Candidates>,
}

impl<'a> LineTest<'a> {
    /// Tests every line.
    pub(crate) fn each(line: &'a (dyn Fn(&str) -> bool + Sync)) -> Self {
        Self { line, candidates: None }
    }

    /// Tests the lines `candidates` finds; it must find every line `line` holds for.
    pub(crate) fn at(line: &'a (dyn Fn(&str) -> bool + Sync), candidates: Option<&'a Candidates>) -> Self {
        Self { line, candidates }
    }

    pub(crate) fn text(&self, line: &str) -> bool {
        (self.line)(line)
    }

    /// Whether the text whose bytes are `raw` is wanted.
    fn bytes(&self, raw: &[u8]) -> bool {
        match std::str::from_utf8(raw) {
            Ok(s) => self.text(s),
            Err(_) => self.text(&String::from_utf8_lossy(raw)),
        }
    }

    /// Gives `hit` the place in `rows` of each wanted row of `block`: the
    /// bytes of `rows`, one after the other.
    pub(crate) fn block(&self, block: &[u8], rows: &RowSpans, mut hit: impl FnMut(usize)) {
        let lens = &rows.lens;
        let (mut n, mut at) = (0, 0);
        // Bytes that are no UTF-8 are read as U+FFFD, which a Search may match
        // and the block does not hold: such a block is tested line by line.
        if let Some((candidates, text)) = self.candidates.zip(std::str::from_utf8(block).ok()) {
            let mut tried = 0;
            while tried < TRIED || tried * DENSE <= n {
                let Some(found) = (at < text.len()).then(|| candidates.find(text, at)).flatten() else { return };
                // The line it is in.
                while let Some(&len) = lens.get(n).filter(|&&len| at + len as usize <= found) {
                    at += len as usize;
                    n += 1;
                }
                let Some(&len) = lens.get(n) else { return };
                let Some(line) = block.get(at..at + len as usize) else { return };
                if self.bytes(rows.text(n, line)) {
                    hit(n);
                }
                tried += 1;
                at += len as usize;
                n += 1;
            }
        }
        for (n, &len) in lens.iter().enumerate().skip(n) {
            let Some(line) = block.get(at..at + len as usize) else { break };
            if self.bytes(rows.text(n, line)) {
                hit(n);
            }
            at += len as usize;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::Tone;
    use crate::search::Compiled;

    fn compiled(text: &str, regex: bool) -> Compiled {
        Compiled::compile(text, regex, Tone::Light).unwrap_or_else(|e| panic!("{text}: {}", e.message)).unwrap()
    }

    /// The lines of `block` found with the Search's candidates, checked against testing each line.
    fn found(c: &Compiled, block: &[u8], lens: &[u64]) -> Vec<usize> {
        let line = |l: &str| c.is_match(l);
        let rows = RowSpans { offset: 0, lens: lens.to_vec(), records: Vec::new() };
        let (mut by_block, mut by_line) = (Vec::new(), Vec::new());
        LineTest::at(&line, c.candidates()).block(block, &rows, |n| by_block.push(n));
        LineTest::each(&line).block(block, &rows, |n| by_line.push(n));
        assert_eq!(by_block, by_line, "{:?} in {:?}", c.source, String::from_utf8_lossy(block));
        by_block
    }

    fn lens(block: &[u8]) -> Vec<u64> {
        block.split_inclusive(|&b| b == b'\n').map(|l| l.len() as u64).collect()
    }

    /// Lines made of pieces that are near misses of the Searches below, `sparse` of them plain.
    fn blocks() -> Vec<Vec<u8>> {
        let pieces = [
            "error", "ERROR", "Error", "e\u{301}", "\u{301}", "é", "É", "lỗi", "LỖI", "lo\u{302}\u{303}i", "l\u{f4}\u{303}i", "l\u{f5}\u{302}i", "loi", "không", "KHÔNG",
            "thể", "the\u{309}\u{302}", " ", "  ", "\t", "\u{a0}", "\u{3000}", "K", "\u{212A}", "k", "İ", "i\u{307}", "i", "I", "x", "ok", "o\u{212A}", ";", "\u{37E}", "`", "\u{1FEF}",
            "日本", "\u{2126}", "ω", "\u{212B}", "å", "\u{958}", "\u{915}\u{93C}", "timeout", "refused", "refu", "sed", "123", "12345ms", "a.b", "\r", "ß", "SS", "\u{340}", "\u{300}",
        ];
        let mut seed = 7u64;
        let mut below = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let mut out = Vec::new();
        for plain in [0, 20] {
            for end in ["\n", "\r\n"] {
                let mut text = String::new();
                for _ in 0..3000 {
                    if below(plain + 1) == 0 {
                        for _ in 0..below(7) {
                            text.push_str(pieces[below(pieces.len())]);
                        }
                    } else {
                        text.push_str("2024-05-01 plain row");
                    }
                    text.push_str(end);
                }
                text.push_str("last error, no line break");
                out.push(text.into_bytes());
            }
        }
        out
    }

    #[test]
    fn a_block_has_the_lines_that_testing_each_finds() {
        let expressions = [
            "error", "e", "k", "ok", "i", "ix", "İx", "i\u{307}", ";", "`", "é", "e\u{301}", "\u{301}", "lỗi", "LỖI", "lo\u{302}\u{303}i", "không thể", "khong", "日本", "ω", "å", "\u{958}", "ß", "ss",
            "error timeout", "error error", "\"refused 123\"", "refused || lỗi || 123", "error && lỗi", "(error || é) && (timeout || k)", "error && error timeout || 日本", "a.b", "[x]", "à", "nothing",
        ];
        let regexes = [
            "error", "^error", "error$", r"\berror\b", r"^\s*$", "^$", "x*", r"\s+", r"[^a]error", "[^a]*error", r"(?s).error", r"error.*timeout", r"\d{5}ms", r"\n", r"error\n", r"a\.b", "(refu)(sed)", "lỗi|é",
            r"\Aerror|123\z", r"(?m)^k", r"(?-i)ERROR", r"\W\w$", r"\Berror", r"[\n]", r"[\r]error", ".", r"error\s", "K", "\u{fffd}", r"[[:^ascii:]]", r"(?i-u:error)",
        ];
        let all: Vec<Compiled> = expressions.iter().map(|t| compiled(t, false)).chain(regexes.iter().map(|t| compiled(t, true))).collect();
        for block in blocks() {
            for c in &all {
                found(c, &block, &lens(&block));
            }
            // Bytes that are no UTF-8 in one line of it.
            let mut bad = block.clone();
            let at = bad.len() / 2;
            bad.splice(at..at, *b"\xff\xfeerror");
            for c in &all {
                found(c, &bad, &lens(&bad));
            }
        }
    }

    #[test]
    fn text_written_with_combining_marks_is_found() {
        let block = "lo\u{302}\u{303}i\nLỖI\nloi\nl\u{f4}\u{303}i\n\u{212A}hông  THỂ\nkhong the\n".as_bytes();
        assert_eq!(found(&compiled("lỗi", false), block, &lens(block)), [0, 1, 3]);
        assert_eq!(found(&compiled("không thể", false), block, &lens(block)), [4]);
    }

    #[test]
    fn a_line_ends_at_its_own_line_break() {
        // The second line is read with two the Scope dropped after it.
        let block = b"one\ntwo\nerror dropped\nerror too\nan error\n";
        let c = compiled("error", false);
        assert_eq!(found(&c, block, &[4, 28, 9]), [2]);
        // Lengths past the bytes read: what is there is tested.
        assert_eq!(found(&c, b"error\nerr", &[6, 20]), [0]);
        assert_eq!(found(&c, b"", &[]), [0usize; 0]);
    }

    #[test]
    fn only_a_regex_that_matches_no_text_tests_every_line() {
        for t in ["^", "x*", r"^\s*$"] {
            assert!(compiled(t, true).candidates().is_none(), "{t}");
        }
        for (t, regex) in [("^error$", true), ("error", false), ("không thể", false), ("日本 && lỗi", false)] {
            assert!(compiled(t, regex).candidates().is_some(), "{t}");
        }
    }

    #[test]
    fn plain_lines_are_skipped() {
        let block = format!("{}error\n", "plain row\n".repeat(1000)).into_bytes();
        let c = compiled("error", false);
        let tested = std::sync::atomic::AtomicUsize::new(0);
        let line = |l: &str| {
            tested.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            c.is_match(l)
        };
        let mut hits = Vec::new();
        LineTest::at(&line, c.candidates()).block(&block, &RowSpans { offset: 0, lens: lens(&block), records: Vec::new() }, |n| hits.push(n));
        assert_eq!((hits, tested.into_inner()), (vec![1000], 1));
    }
}
