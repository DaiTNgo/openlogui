//! A template: the tokens of a Pattern, some of them wildcards, and how a
//! line is matched against one (design D6: a condition matches lines, not a
//! cluster, so it means the same whatever Drain does later).

use super::mask::{Analyzed, WILD};
use serde::{Deserialize, Deserializer, Serialize};
use std::borrow::Cow;

/// What the list says for a pattern of the empty message.
pub const EMPTY_MESSAGE: &str = "(empty message)";

/// One token of a template.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Token {
    /// A token that is the same in every line, as the masked message has it.
    /// A token that is just [`WILD`] is the masked value of a line: it takes
    /// any token when a line is matched.
    Const(String),
    /// A position that differs between the lines Drain joined.
    Wild,
    /// A token fixed to the value it has in the original message (a value
    /// chosen from the values behind a wildcard whose masked token is `∅`).
    Exact(String),
    /// A token with other text around its `∅` (`user=∅`, `∅/∅`), some of
    /// them fixed to a value.
    Inner {
        /// The token as the masked message has it.
        masked: String,
        /// One entry per `∅` of `masked`, in order: the value the original
        /// message must have there, or `None` for any.
        fixed: Vec<Option<String>>,
    },
}

impl Token {
    /// Whether this token takes any token of a line.
    pub fn is_any(&self) -> bool {
        match self {
            Token::Wild => true,
            Token::Const(c) => c.chars().eq([WILD]),
            Token::Exact(_) | Token::Inner { .. } => false,
        }
    }

    /// The text of the token on screen: a wildcard is `∅`, a fixed one its
    /// value.
    pub fn text(&self) -> Cow<'_, str> {
        match self {
            Token::Const(c) | Token::Exact(c) => Cow::Borrowed(c),
            Token::Wild => Cow::Borrowed("\u{2205}"),
            Token::Inner { masked, fixed } => {
                let mut parts = masked.split(WILD);
                let mut out = parts.next().unwrap_or_default().to_string();
                for (nth, part) in parts.enumerate() {
                    match fixed.get(nth).and_then(Option::as_deref) {
                        Some(value) => out.push_str(value),
                        None => out.push(WILD),
                    }
                    out.push_str(part);
                }
                Cow::Owned(out)
            }
        }
    }
}

/// Reads saved pattern conditions, leaving out one that cannot be read (a
/// token written by a newer version) instead of failing the Filter or the
/// Scope that holds it.
pub(crate) fn known_templates<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Template>, D::Error> {
    let values: Vec<serde_json::Value> = Vec::deserialize(d)?;
    Ok(values.into_iter().filter_map(|v| serde_json::from_value::<Template>(v).ok()).collect())
}

/// Where two templates, a condition and a cluster, stand: every line of the
/// cluster meets the condition, none can, or some may.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    All,
    None,
    Some,
}

/// A wildcard of a template: one `∅` chip in its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    /// A whole token: a position that differs, or one that is only `∅`.
    Token(usize),
    /// The `nth` `∅` inside token `token`, which also holds other text
    /// (`∅/∅`, `user=∅`).
    Inner { token: usize, nth: usize },
}

/// The tokens of a Pattern.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Template {
    pub tokens: Vec<Token>,
}

impl Template {
    /// The template of a line: every token constant.
    pub fn of_line(line: &Analyzed) -> Self {
        Self { tokens: line.iter().map(|t| Token::Const(t.to_string())).collect() }
    }

    /// A template read from its text: tokens split on whitespace, a token
    /// that is just `∅` a wildcard.
    pub fn from_text(text: &str) -> Self {
        let tokens = text
            .split_whitespace()
            .map(|t| if t.chars().eq([WILD]) { Token::Wild } else { Token::Const(t.to_string()) })
            .collect();
        Self { tokens }
    }

    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    /// The template as the list shows it: tokens joined by one space, every
    /// wildcard `∅`.
    pub fn text(&self) -> String {
        if self.tokens.is_empty() {
            return EMPTY_MESSAGE.to_string();
        }
        let mut out = String::new();
        for (i, t) in self.tokens.iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(&t.text());
        }
        out
    }

    /// The `∅` chips of the text, in order: a fixed one is not among them.
    pub fn slots(&self) -> Vec<SlotKind> {
        let mut out = Vec::new();
        for (i, t) in self.tokens.iter().enumerate() {
            match t {
                Token::Wild => out.push(SlotKind::Token(i)),
                Token::Const(c) if t.is_any() => {
                    let _ = c;
                    out.push(SlotKind::Token(i));
                }
                Token::Const(c) => {
                    for nth in 0..c.matches(WILD).count() {
                        out.push(SlotKind::Inner { token: i, nth });
                    }
                }
                Token::Exact(_) => {}
                Token::Inner { masked, fixed } => {
                    for nth in 0..masked.matches(WILD).count() {
                        if fixed.get(nth).is_none_or(Option::is_none) {
                            out.push(SlotKind::Inner { token: i, nth });
                        }
                    }
                }
            }
        }
        out
    }

    /// Whether `line` meets the template: the same number of tokens, and
    /// every constant token equal at its position (a wildcard takes any).
    /// `message` is the message `line` was made from.
    pub fn matches(&self, line: &Analyzed, message: &str) -> bool {
        self.tokens.len() == line.len()
            && self.tokens.iter().enumerate().all(|(i, t)| match t {
                Token::Wild => true,
                Token::Const(c) => t.is_any() || line.token(i) == c,
                Token::Exact(x) => line.original_token(message, i) == x,
                // The word by its masked text, each fixed `∅` by what the
                // message has there.
                Token::Inner { masked, fixed } => {
                    line.token(i) == masked
                        && fixed.iter().enumerate().all(|(nth, value)| {
                            value.as_deref().is_none_or(|v| line.original_wild(message, i, nth) == Some(v))
                        })
                }
            })
    }

    /// Where the lines of `cluster` stand against `self` taken as a
    /// condition. Lines of a cluster always meet its own template, so this
    /// holds for all of them.
    pub fn relation(&self, cluster: &Template) -> Relation {
        if self.tokens.len() != cluster.tokens.len() {
            return Relation::None;
        }
        let mut all = true;
        for (c, t) in self.tokens.iter().zip(&cluster.tokens) {
            match c {
                _ if c.is_any() => {}
                Token::Const(x) => match t {
                    Token::Const(y) if !t.is_any() => {
                        if x != y {
                            return Relation::None;
                        }
                    }
                    _ => all = false,
                },
                // A fixed value is known only from the line.
                Token::Exact(_) => all = false,
                Token::Inner { masked, fixed } => match t {
                    Token::Const(y) if !t.is_any() && masked != y => return Relation::None,
                    Token::Const(_) if !t.is_any() && fixed.iter().all(Option::is_none) => {}
                    _ => all = false,
                },
                Token::Wild => {}
            }
        }
        if all { Relation::All } else { Relation::Some }
    }

    /// This template with wildcard `slot` (an index into `slots()`) fixed to
    /// `to`. A `∅` inside a token with other text takes `Token::Exact` only
    /// (the value of that `∅`, not of the token); `None` for another. The
    /// slots after it move down by one.
    pub fn fixed(&self, slot: usize, to: Token) -> Option<Template> {
        let kind = *self.slots().get(slot)?;
        let mut out = self.clone();
        match kind {
            SlotKind::Token(i) => out.tokens[i] = to,
            SlotKind::Inner { token, nth } => {
                let Token::Exact(value) = to else { return None };
                let (masked, mut fixed) = match &self.tokens[token] {
                    Token::Const(c) => (c.clone(), vec![None; c.matches(WILD).count()]),
                    Token::Inner { masked, fixed } => (masked.clone(), fixed.clone()),
                    Token::Wild | Token::Exact(_) => return None,
                };
                *fixed.get_mut(nth)? = Some(value);
                out.tokens[token] = Token::Inner { masked, fixed };
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(m: &str) -> (Analyzed, String) {
        (Analyzed::new(m), m.to_string())
    }

    #[test]
    fn a_wildcard_takes_any_token_and_a_constant_must_be_equal() {
        let t = Template::from_text("user ∅ logged in");
        let (a, m) = line("user bob logged in");
        assert!(t.matches(&a, &m));
        let (a, m) = line("user alice logged in");
        assert!(t.matches(&a, &m));
        let (a, m) = line("user alice logged out");
        assert!(!t.matches(&a, &m));
        let (a, m) = line("user alice logged in now");
        assert!(!t.matches(&a, &m));
    }

    #[test]
    fn a_masked_value_matches_a_masked_value_and_a_word() {
        let t = Template::from_text("retry ∅/∅ after ∅");
        let (a, m) = line("retry 3/5 after 214ms");
        assert!(t.matches(&a, &m));
        let (a, m) = line("retry 3/5 after soon");
        assert!(t.matches(&a, &m));
        // `∅/∅` is a constant token holding two values.
        let (a, m) = line("retry later after 214ms");
        assert!(!t.matches(&a, &m));
    }

    #[test]
    fn text_and_slots_agree() {
        let t = Template::from_text("retry ∅/∅ after ∅");
        assert_eq!(t.text(), "retry ∅/∅ after ∅");
        assert_eq!(
            t.slots(),
            [
                SlotKind::Inner { token: 1, nth: 0 },
                SlotKind::Inner { token: 1, nth: 1 },
                SlotKind::Token(3)
            ]
        );
        assert_eq!(Template::default().text(), EMPTY_MESSAGE);
    }

    #[test]
    fn a_fixed_value_matches_the_original_token() {
        let wide = Template::from_text("connection ∅ by peer");
        let closed = wide.fixed(0, Token::Const("closed".into())).unwrap();
        let (a, m) = line("connection closed by peer");
        assert!(closed.matches(&a, &m));
        let (a, m) = line("connection reset by peer");
        assert!(!closed.matches(&a, &m));

        let exact = Template::from_text("after ∅").fixed(0, Token::Exact("214ms".into())).unwrap();
        let (a, m) = line("after 214ms");
        assert!(exact.matches(&a, &m));
        let (a, m) = line("after 215ms");
        assert!(!exact.matches(&a, &m));
    }

    #[test]
    fn relation_says_all_none_or_some() {
        let cond = Template::from_text("user ∅ logged in");
        assert_eq!(cond.relation(&Template::from_text("user bob logged in")), Relation::All);
        assert_eq!(cond.relation(&Template::from_text("user ∅ logged in")), Relation::All);
        assert_eq!(cond.relation(&Template::from_text("user bob logged out")), Relation::None);
        assert_eq!(cond.relation(&Template::from_text("user bob logged")), Relation::None);

        let narrow = Template::from_text("user bob logged in");
        assert_eq!(narrow.relation(&Template::from_text("user ∅ logged in")), Relation::Some);
        assert_eq!(narrow.relation(&Template::from_text("user alice logged in")), Relation::None);
    }

    fn meets(t: &Template, message: &str) -> bool {
        let (a, m) = line(message);
        t.matches(&a, &m)
    }

    #[test]
    fn a_value_inside_a_word_takes_that_value_only() {
        let t = Template::from_text("request user=∅ path=∅");
        let one = t.fixed(0, Token::Exact("u41".into())).unwrap();
        assert!(meets(&one, "request user=u41 path=/api/v1/orders/52"));
        assert!(!meets(&one, "request user=u4 path=/api/v1/orders/52"));
        assert!(!meets(&one, "request user=u410 path=/api/v1/orders/52"));
        assert!(!meets(&one, "request uid=u41 path=/api/v1/orders/52"));
        assert_eq!(one.text(), "request user=u41 path=∅");
        assert_eq!(one.slots(), [SlotKind::Inner { token: 2, nth: 0 }]);
    }

    #[test]
    fn each_value_of_a_word_is_fixed_on_its_own() {
        let t = Template::from_text("retry ∅/∅");
        let first = t.fixed(0, Token::Exact("3".into())).unwrap();
        assert!(meets(&first, "retry 3/5"));
        assert!(meets(&first, "retry 3/4"));
        assert!(!meets(&first, "retry 4/5"));
        assert_eq!(first.text(), "retry 3/∅");
        // The second is the only slot left.
        let both = first.fixed(0, Token::Exact("5".into())).unwrap();
        assert!(meets(&both, "retry 3/5"));
        assert!(!meets(&both, "retry 3/4"));
        assert!(both.slots().is_empty());
        assert_eq!(both.text(), "retry 3/5");
        // The second first.
        let second = t.fixed(1, Token::Exact("5".into())).unwrap();
        assert_eq!(second.text(), "retry ∅/5");
        assert_eq!(second.fixed(0, Token::Exact("3".into())), Some(both));
        assert_eq!(t.fixed(0, Token::Const("3".into())), None);
    }

    #[test]
    fn a_quoted_value_and_a_written_wildcard_sign_are_compared_as_written() {
        let t = Template::from_text("msg=∅ end").fixed(0, Token::Exact("\"a ∅ b\"".into())).unwrap();
        assert!(meets(&t, "msg=\"a ∅ b\" end"));
        assert!(!meets(&t, "msg=\"a b\" end"));
        assert_eq!(t.text(), "msg=\"a ∅ b\" end");
        // A `∅` the message itself has is a slot like the others.
        let t = Template::from_text("∅:∅").fixed(1, Token::Exact("7".into())).unwrap();
        assert!(meets(&t, "∅:7"));
        assert!(!meets(&t, "∅:8"));
    }

    #[test]
    fn a_value_inside_a_word_is_known_only_from_the_line() {
        let cond = Template::from_text("user=∅ in").fixed(0, Token::Exact("bob".into())).unwrap();
        assert_eq!(cond.relation(&Template::from_text("user=∅ in")), Relation::Some);
        assert_eq!(cond.relation(&Template::from_text("∅ in")), Relation::Some);
        assert_eq!(cond.relation(&Template { tokens: vec![Token::Wild, Token::Const("in".into())] }), Relation::Some);
        assert_eq!(cond.relation(&Template::from_text("uid=∅ in")), Relation::None);
    }

    #[test]
    fn a_saved_condition_with_an_unknown_token_is_left_out() {
        #[derive(Deserialize)]
        struct Saved {
            #[serde(deserialize_with = "known_templates")]
            patterns: Vec<Template>,
        }
        let saved: Saved = serde_json::from_str(r#"{"patterns":[["Wild",{"Const":"a"}],[{"Later":"x"}],[{"Exact":"b"}]]}"#).unwrap();
        assert_eq!(saved.patterns.len(), 2);
        assert_eq!(saved.patterns[1].tokens, [Token::Exact("b".into())]);
    }

    #[test]
    fn a_template_is_stored_as_its_tokens() {
        let inner = Token::Inner { masked: "∅/∅".into(), fixed: vec![Some("3".into()), None] };
        let t = Template { tokens: vec![Token::Const("a".into()), Token::Wild, Token::Exact("x".into()), inner] };
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::from_str::<Template>(&json).unwrap(), t);
    }
}
