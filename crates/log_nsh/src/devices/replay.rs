//! Devices: the output of a Shell kept for a Terminal made later: how much is kept, and what of it
//! is fed to that Terminal.

use vte::{Params, Parser, Perform};

/// Keeps the last `max` bytes of `kept`, from the beginning of a line on. Where they hold no line
/// break (a full-screen program), from an escape sequence on, else from a whole character.
pub(super) fn keep_last(kept: &mut Vec<u8>, max: usize) {
    if kept.len() <= max {
        return;
    }
    let at = kept.len() - max;
    // From the byte before: a break there means that `at` begins a line already.
    let from = match kept[at - 1..].iter().position(|&b| b == b'\n') {
        Some(i) => at + i,
        None => {
            let rest = &kept[at..];
            let i = rest.iter().position(|&b| b == 0x1b).or_else(|| rest.iter().position(|&b| b & 0xC0 != 0x80));
            at + i.unwrap_or(0)
        }
    };
    kept.drain(..from);
}

/// `bytes` without the questions a program asked the terminal (where the cursor is, what terminal
/// it is, …). A Terminal fed old output would answer them again, as if the answer were typed. It
/// cannot be told apart once it comes: a component's events are delivered after the call that fed it.
pub(super) fn without_questions(bytes: &[u8]) -> Vec<u8> {
    let mut parser = Parser::new();
    let mut asked = Asked::default();
    let mut out = Vec::with_capacity(bytes.len());
    // Where the last escape sequence begins in `out`.
    let mut from = 0;
    for &b in bytes {
        if b == 0x1b {
            // An ESC also ends a string (`ESC \`): it stays, for the sequence it begins.
            parser.advance(&mut asked, &[b]);
            if std::mem::take(&mut asked.now) {
                out.truncate(from);
            }
            from = out.len();
            out.push(b);
        } else {
            out.push(b);
            parser.advance(&mut asked, &[b]);
            if std::mem::take(&mut asked.now) {
                out.truncate(from);
            }
        }
    }
    out
}

/// Notes a sequence that asks something. nsh's emulator answers only `n` and `c`; the others are
/// those that emulators commonly answer.
#[derive(Default)]
struct Asked {
    /// The byte just read ended a question.
    now: bool,
    /// Inside a device control string that asks.
    string: bool,
}

impl Perform for Asked {
    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _ignore: bool, action: char) {
        let first = params.iter().next().and_then(|p| p.first()).copied().unwrap_or(0);
        self.now = match (intermediates, action) {
            // The cursor's place and the status; what terminal it is and its version.
            ([] | [b'?'], 'n') | (_, 'c') | ([b'>'], 'q') => true,
            // Whether a mode is on; the keyboard's mode.
            ([.., b'$'], 'p') | ([b'?'], 'u') => true,
            // The window's place and size.
            ([], 't') => matches!(first, 11 | 13..=21),
            _ => false,
        };
    }

    // A color, or the clipboard: `ESC ] 11 ; ? BEL`.
    fn osc_dispatch(&mut self, params: &[&[u8]], _bell_terminated: bool) {
        self.now = params.iter().skip(1).any(|p| *p == b"?");
    }

    fn hook(&mut self, _params: &Params, intermediates: &[u8], _ignore: bool, action: char) {
        self.string = action == 'q' && matches!(intermediates, [b'$'] | [b'+']);
    }

    fn unhook(&mut self) {
        self.now = std::mem::take(&mut self.string);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(text: &str, max: usize) -> String {
        let mut v = text.as_bytes().to_vec();
        keep_last(&mut v, max);
        String::from_utf8(v).expect("whole characters")
    }

    fn replayed(text: &str) -> String {
        String::from_utf8(without_questions(text.as_bytes())).expect("whole characters")
    }

    #[test]
    fn what_is_kept_begins_a_line() {
        assert_eq!(kept("one\r\ntwo\r\n", 100), "one\r\ntwo\r\n", "under the limit");
        assert_eq!(kept("one\r\ntwo\r\nthree", 9), "three", "the cut falls in `two`");
        assert_eq!(kept("one\r\ntwo\r\n", 5), "two\r\n", "the cut falls on a line's beginning");
        assert_eq!(kept("one\r\n\x1b[31mred\x1b[0m\r\nend", 12), "end", "never inside an escape sequence");
    }

    #[test]
    fn with_no_line_break_nothing_is_cut_in_half() {
        assert_eq!(kept("\x1b[1;1Habc\x1b[2;1Hdef", 13), "\x1b[2;1Hdef");
        assert_eq!(kept("ệệệ", 5), "ệ");
    }

    #[test]
    fn questions_are_not_replayed() {
        assert_eq!(replayed("a\x1b[6nb\x1b[5nc\x1b[cd\x1b[0ce"), "abcde");
        assert_eq!(replayed("a\x1b[?6nb\x1b[>cc\x1b[>qd\x1b[?2004$pe\x1b[?uf\x1b[18tg"), "abcdefg");
        assert_eq!(replayed("a\x1b]11;?\x07b"), "ab");
        // The end of a string is a sequence of its own, which shows nothing.
        assert_eq!(replayed("a\x1b]11;?\x1b\\b"), "a\x1b\\b");
        assert_eq!(replayed("a\x1bP$qm\x1b\\b"), "a\x1b\\b");
    }

    #[test]
    fn everything_else_is_replayed_as_it_came() {
        for text in ["plain ệ 中 text\r\n", "\x1b[1;31mred\x1b[0m", "\x1b[?1049h\x1b[2J\x1b[3;4H", "\x1b]0;title\x07x", "\x1b[u\x1b[2t\x1b7\x1b8", "cut \x1b[6"] {
            assert_eq!(replayed(text), text);
        }
    }

    /// Run: `cargo nextest run --lib --run-ignored only --no-capture leaving_out_the_questions_takes`.
    #[test]
    #[ignore = "a measurement"]
    fn leaving_out_the_questions_takes() {
        let bytes = "\x1b[32m12:34:56.789\x1b[0m INFO request completed in 12 ms, 200 OK, 4312 bytes sent to the client\r\n".repeat(12_500);
        let start = std::time::Instant::now();
        let out = without_questions(bytes.as_bytes());
        eprintln!("{} bytes: {:?}", out.len(), start.elapsed());
    }
}
