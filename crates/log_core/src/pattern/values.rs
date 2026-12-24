//! The values behind a wildcard (design D11, change `line-patterns`): grouping
//! must not hide what it grouped. `connection closed by peer` and
//! `connection reset by peer` become `connection ∅ by peer`; this lists
//! `closed · 12` and `reset · 3` (Datadog's Pattern Inspector).
//!
//! Values are what the wildcard covers in the *original* message: the masked
//! value (`214ms`) for a masked `∅`, the word (`bob`) for a position Drain
//! made a wildcard. They are tallied on demand from the pattern's lines, at
//! most [`MAX_LINES`] of them, and kept nowhere.

use super::mask::{Analyzed, WILD};
use super::slots::ValueKind;
use super::template::{SlotKind, Template, Token};
use std::collections::HashMap;

/// Lines of a pattern read for its values, at most.
pub const MAX_LINES: usize = 100_000;

/// Values listed per wildcard, unless more are asked for.
pub const TOP: usize = 10;

/// Values that can be asked for per wildcard, at most.
pub const MAX_VALUES: usize = 1_000;

/// One value of a wildcard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueCount {
    /// The value as the line has it.
    pub text: String,
    pub count: usize,
    /// What `Template::fixed` takes to make the wildcard this value (Focus on
    /// this value).
    pub fix: Option<Token>,
}

/// The values of one wildcard.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SlotValues {
    /// The most frequent, most first (ties by text).
    pub values: Vec<ValueCount>,
    /// Distinct values not listed ("+n more values").
    pub more: usize,
    /// Lines tallied for this wildcard: the shares are over it.
    pub total: usize,
    /// Distinct values, the listed ones and the `more`.
    pub distinct: usize,
    /// The value of the first line read; empty when `total` is 0.
    pub first: String,
    /// How the values differ over those `total` lines.
    pub kind: ValueKind,
}

/// The values of every wildcard of a template.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Values {
    /// One entry per `∅` chip of the template's text, in order.
    pub slots: Vec<SlotValues>,
    /// Lines read, and the lines the pattern has: "from the first 100 000 of
    /// 3 214 000 lines" when they differ.
    pub read: usize,
    pub of: usize,
}

#[derive(Debug, Clone)]
struct Entry {
    text: String,
    count: usize,
    fix: Option<Token>,
}

/// Tallying the values of one template, one message at a time.
#[derive(Debug)]
pub struct ValueTally {
    template: Template,
    slots: Vec<SlotKind>,
    maps: Vec<HashMap<String, Entry>>,
    totals: Vec<usize>,
    firsts: Vec<String>,
    read: usize,
}

impl ValueTally {
    pub fn new(template: Template) -> Self {
        let slots = template.slots();
        let maps = vec![HashMap::new(); slots.len()];
        let totals = vec![0; slots.len()];
        let firsts = vec![String::new(); slots.len()];
        Self { template, slots, maps, totals, firsts, read: 0 }
    }

    /// Lines taken in so far.
    pub fn read(&self) -> usize {
        self.read
    }

    /// Whether `MAX_LINES` lines were taken in.
    pub fn is_full(&self) -> bool {
        self.read >= MAX_LINES
    }

    /// Take in a line of the pattern. A message that does not meet the
    /// template is skipped; whether it was taken in.
    pub fn add(&mut self, message: &str) -> bool {
        if self.is_full() {
            return false;
        }
        let line = Analyzed::new(message);
        if !self.template.matches(&line, message) {
            return false;
        }
        self.read += 1;
        for (n, slot) in self.slots.iter().enumerate() {
            let (key, text, fix) = match *slot {
                SlotKind::Token(i) => {
                    let original = line.original_token(message, i);
                    let masked = line.token(i);
                    // A token with a masked value in it cannot be told apart
                    // by its masked text: fix it to the text it has.
                    if masked.contains(WILD) {
                        (original.to_string(), original.to_string(), Some(Token::Exact(original.to_string())))
                    } else {
                        (masked.to_string(), original.to_string(), Some(Token::Const(masked.to_string())))
                    }
                }
                SlotKind::Inner { token, nth } => {
                    let Some(value) = line.original_wild(message, token, nth) else { continue };
                    let text = value.to_string();
                    (text.clone(), text.clone(), Some(Token::Exact(text)))
                }
            };
            if self.totals[n] == 0 {
                self.firsts[n] = text.clone();
            }
            self.totals[n] += 1;
            self.maps[n]
                .entry(key)
                .and_modify(|e| e.count += 1)
                .or_insert(Entry { text, count: 1, fix });
        }
        true
    }

    /// The values tallied, `of` being the lines the pattern has: the [`TOP`] of each wildcard.
    pub fn finish(self, of: usize) -> Values {
        self.finish_top(of, TOP)
    }

    /// [`ValueTally::finish`] with the `limit` most frequent values of each wildcard, at most [`MAX_VALUES`].
    pub fn finish_top(self, of: usize, limit: usize) -> Values {
        let limit = limit.min(MAX_VALUES);
        let slots = self
            .maps
            .into_iter()
            .zip(self.totals)
            .zip(self.firsts)
            .map(|((map, total), first)| {
                let mut all: Vec<Entry> = map.into_values().collect();
                all.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.text.cmp(&b.text)));
                let distinct = all.len();
                let more = distinct.saturating_sub(limit);
                all.truncate(limit);
                SlotValues {
                    values: all.into_iter().map(|e| ValueCount { text: e.text, count: e.count, fix: e.fix }).collect(),
                    more,
                    total,
                    distinct,
                    first,
                    kind: ValueKind::of(distinct, total),
                }
            })
            .collect();
        Values { slots, read: self.read, of }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tally(template: &str, messages: &[&str]) -> Values {
        let mut t = ValueTally::new(Template::from_text(template));
        for m in messages {
            t.add(m);
        }
        t.finish(messages.len())
    }

    #[test]
    fn two_errors_grouped_by_a_word_are_listed_with_counts() {
        let mut lines = vec!["connection closed by peer"; 12];
        lines.extend(vec!["connection reset by peer"; 3]);
        let v = tally("connection ∅ by peer", &lines);
        assert_eq!(v.slots.len(), 1);
        let s = &v.slots[0];
        assert_eq!((s.values[0].text.as_str(), s.values[0].count), ("closed", 12));
        assert_eq!((s.values[1].text.as_str(), s.values[1].count), ("reset", 3));
        assert_eq!(s.total, 15);
        assert_eq!(s.more, 0);
        // 12 of 15 is 80%, 3 of 15 is 20%.
        assert_eq!(s.values[0].count * 100 / s.total, 80);
        assert_eq!(s.values[1].count * 100 / s.total, 20);
    }

    #[test]
    fn a_masked_value_shows_its_original_text() {
        let v = tally("retry after ∅", &["retry after 214ms", "retry after 1.5s", "retry after 214ms"]);
        let s = &v.slots[0];
        assert_eq!(s.values[0].text, "214ms");
        assert_eq!(s.values[0].count, 2);
        assert_eq!(s.values[0].fix, Some(Token::Exact("214ms".into())));
        assert_eq!(s.values[1].text, "1.5s");
    }

    #[test]
    fn a_value_inside_a_token_is_listed_and_can_be_fixed() {
        let v = tally("retry ∅/∅", &["retry 3/5", "retry 4/5"]);
        assert_eq!(v.slots.len(), 2);
        let first: Vec<_> = v.slots[0].values.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(first, ["3", "4"]);
        assert_eq!(v.slots[1].values[0].text, "5");
        assert_eq!(v.slots[1].values[0].count, 2);
        assert_eq!(v.slots[0].values[0].fix, Some(Token::Exact("3".into())));
        let fixed = Template::from_text("retry ∅/∅").fixed(0, Token::Exact("3".into())).unwrap();
        // The values left are those of the lines the fixed one takes.
        let mut t = ValueTally::new(fixed);
        assert!(t.add("retry 3/5"));
        assert!(!t.add("retry 4/5"));
        let left = t.finish(1);
        assert_eq!(left.slots.len(), 1);
        assert_eq!(left.slots[0].values[0].text, "5");
    }

    #[test]
    fn a_word_wildcard_is_fixed_by_its_token() {
        let v = tally("connection ∅ by peer", &["connection reset by peer"]);
        assert_eq!(v.slots[0].values[0].fix, Some(Token::Const("reset".into())));
    }

    #[test]
    fn only_ten_values_are_listed_and_the_rest_counted() {
        let lines: Vec<String> = (0..13).map(|i| format!("user n{i} in")).collect();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let v = tally("user ∅ in", &refs);
        assert_eq!(v.slots[0].values.len(), TOP);
        assert_eq!(v.slots[0].more, 3);
        assert_eq!(v.slots[0].total, 13);
    }

    /// `count` lines `user nNNNN in`, and `n0000` once more, so that it comes first.
    fn many(count: usize) -> ValueTally {
        let mut t = ValueTally::new(Template::from_text("user ∅ in"));
        for i in 0..count {
            t.add(&format!("user n{i:04} in"));
        }
        t.add("user n0000 in");
        t
    }

    #[test]
    fn a_limit_lists_that_many_and_counts_the_rest() {
        let s = many(25).finish_top(26, 20).slots.remove(0);
        assert_eq!((s.values.len(), s.more, s.distinct, s.total), (20, 5, 25, 26));
        assert_eq!((s.values[0].text.as_str(), s.values[0].count), ("n0000", 2));
        assert_eq!(s.values[19].text, "n0019");
        let all = many(25).finish_top(26, 100).slots.remove(0);
        assert_eq!((all.values.len(), all.more), (25, 0));
    }

    #[test]
    fn a_limit_is_at_most_the_most_values() {
        let s = many(MAX_VALUES + 7).finish_top(MAX_VALUES + 8, usize::MAX).slots.remove(0);
        assert_eq!((s.values.len(), s.more, s.distinct), (MAX_VALUES, 7, MAX_VALUES + 7));
    }

    #[test]
    fn lines_that_do_not_meet_the_template_are_skipped() {
        let mut t = ValueTally::new(Template::from_text("user ∅ in"));
        assert!(t.add("user bob in"));
        assert!(!t.add("user bob out"));
        assert_eq!(t.read(), 1);
    }

    #[test]
    fn the_read_stops_at_the_limit() {
        let mut t = ValueTally::new(Template::from_text("a ∅"));
        for i in 0..MAX_LINES + 5 {
            t.add(&format!("a w{i}"));
        }
        assert!(t.is_full());
        assert_eq!(t.read(), MAX_LINES);
        let v = t.finish(MAX_LINES + 5);
        assert_eq!((v.read, v.of), (MAX_LINES, MAX_LINES + 5));
    }
}
