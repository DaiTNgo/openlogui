//! What the details of a pattern say about each wildcard: the name it goes
//! by, whether its values differ, and the order the wildcards are listed in.
//!
//! A wildcard is numbered by its place in the template's text ("∅ 2" is
//! `slots()[1]`); nothing here renumbers one.

use super::mask::WILD;
use super::template::{SlotKind, Template};
use super::values::SlotValues;

/// How the values of a wildcard differ over the lines read for them. The
/// order of the variants is the order of the groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ValueKind {
    /// At least two values, and one of them on several lines.
    Varied,
    /// One value on every line (also a pattern with one line, and a wildcard
    /// no line was read for).
    #[default]
    Same,
    /// Two lines or more, each with a value of its own.
    Different,
}

impl ValueKind {
    /// The kind of a wildcard with `distinct` values over `lines` lines.
    pub fn of(distinct: usize, lines: usize) -> Self {
        if distinct <= 1 {
            ValueKind::Same
        } else if distinct >= lines {
            ValueKind::Different
        } else {
            ValueKind::Varied
        }
    }

    /// `varied`, `same` or `different`.
    pub fn as_str(self) -> &'static str {
        match self {
            ValueKind::Varied => "varied",
            ValueKind::Same => "same",
            ValueKind::Different => "different",
        }
    }
}

/// The name of each wildcard of `template`, one per `slots()` entry, taken
/// from the template's text only:
///
/// - `user=∅`, `order=#∅`: the name before the `=`;
/// - else `after WORD`, the nearest constant word before it;
/// - else `start`.
///
/// A name already taken gets its place: `after POST, 2nd`.
pub fn slot_names(template: &Template) -> Vec<String> {
    let mut bases: Vec<String> = Vec::new();
    let mut names = Vec::new();
    for slot in template.slots() {
        let (token, key) = match slot {
            SlotKind::Token(i) => (i, None),
            SlotKind::Inner { token, nth } => (token, key_of(&template.tokens[token].text(), nth)),
        };
        let base = match key {
            Some(k) => k,
            None => match word_before(template, token) {
                Some(w) => format!("after {w}"),
                None => "start".to_string(),
            },
        };
        let nth = 1 + bases.iter().filter(|b| **b == base).count();
        names.push(if nth == 1 { base.clone() } else { format!("{base}, {}", ordinal(nth)) });
        bases.push(base);
    }
    names
}

/// The indexes of `slots` in the order the details list them: Varied, Same,
/// Different, and inside a group the order of the text. Index `i` is the
/// wildcard `∅ i+1`.
pub fn group_order(slots: &[SlotValues]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..slots.len()).collect();
    order.sort_by_key(|&i| slots[i].kind);
    order
}

/// The `name` of `name=` before the `nth` `∅` of `token`.
fn key_of(token: &str, nth: usize) -> Option<String> {
    let (at, _) = token.match_indices(WILD).nth(nth)?;
    let before = &token[..at];
    let before = &before[..before.rfind('=')?];
    let start = before
        .char_indices()
        .rev()
        .take_while(|&(_, c)| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .last()?
        .0;
    Some(before[start..].to_string())
}

/// The nearest token before `token` that is a word with no `∅` in it,
/// without the punctuation around it.
fn word_before(template: &Template, token: usize) -> Option<String> {
    template.tokens[..token].iter().rev().map(|t| t.text()).filter(|t| !t.contains(WILD)).find_map(|t| {
        let word = t.trim_matches(|c: char| !(c.is_alphanumeric() || c == '_'));
        (!word.is_empty()).then(|| word.to_string())
    })
}

fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::super::values::ValueTally;
    use super::*;

    fn names(template: &str) -> Vec<String> {
        slot_names(&Template::from_text(template))
    }

    #[test]
    fn a_wildcard_is_named_by_its_key() {
        assert_eq!(names("request user=∅"), ["user"]);
        assert_eq!(names("paid order=#∅"), ["order"]);
        assert_eq!(names("ids=∅/∅"), ["ids", "ids, 2nd"]);
    }

    #[test]
    fn a_wildcard_is_named_by_the_word_before_it() {
        assert_eq!(names("queue depth ∅"), ["after depth"]);
        assert_eq!(names("status: ∅"), ["after status"]);
        assert_eq!(names("retry ∅/∅ after ∅"), ["after retry", "after retry, 2nd", "after after"]);
        assert_eq!(
            names("∅ ERROR ∅ POST ∅ ∅ in ∅"),
            ["start", "after ERROR", "after POST", "after POST, 2nd", "after in"]
        );
    }

    #[test]
    fn a_pattern_that_is_only_a_wildcard_is_start() {
        assert_eq!(names("∅"), ["start"]);
        assert_eq!(names("∅ - ∅"), ["start", "start, 2nd"]);
        assert!(names("no wildcard").is_empty());
    }

    #[test]
    fn places_are_said_in_english() {
        let said: Vec<String> = [2, 3, 4, 11, 12, 13, 21, 22].into_iter().map(ordinal).collect();
        assert_eq!(said, ["2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd"]);
    }

    fn tally(template: &str, messages: &[&str]) -> Vec<SlotValues> {
        let mut t = ValueTally::new(Template::from_text(template));
        for m in messages {
            t.add(m);
        }
        t.finish(messages.len()).slots
    }

    #[test]
    fn each_wildcard_has_a_kind_a_count_and_its_first_value() {
        let slots = tally("a ∅ b ∅ c ∅", &["a z b on c one", "a y b on c two", "a z b on c three"]);
        let said: Vec<_> = slots.iter().map(|s| (s.kind, s.distinct, s.first.as_str())).collect();
        assert_eq!(
            said,
            [(ValueKind::Varied, 2, "z"), (ValueKind::Same, 1, "on"), (ValueKind::Different, 3, "one")]
        );
    }

    #[test]
    fn a_pattern_with_one_line_is_all_same() {
        let slots = tally("a ∅ ∅", &["a x y"]);
        assert!(slots.iter().all(|s| s.kind == ValueKind::Same && s.distinct == 1));
    }

    #[test]
    fn the_values_not_listed_are_counted_as_distinct() {
        let lines: Vec<String> = (0..13).map(|i| format!("user n{i} in")).collect();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let slots = tally("user ∅ in", &refs);
        assert_eq!((slots[0].distinct, slots[0].kind), (13, ValueKind::Different));
    }

    #[test]
    fn the_groups_keep_the_numbers_of_the_text() {
        let slots = tally("∅ ∅ ∅ ∅", &["1st on x k", "2nd on x k", "3rd on y k"]);
        // ∅1 differs, ∅2 is the same, ∅3 varies, ∅4 is the same.
        assert_eq!(group_order(&slots), [2, 1, 3, 0]);
    }
}
