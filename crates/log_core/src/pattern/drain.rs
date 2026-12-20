//! Drain (He et al., 2017; as in Loki's pattern ingester): an online miner of
//! log templates (design D3, change `line-patterns`).
//!
//! A masked message is split into tokens and goes down a fixed-depth tree:
//! by its **token count**, then by its **first token** (a first token that
//! holds `∅` or a digit goes down a wildcard branch, as does any after 100
//! children). The wildcard branch is told apart once more, by the line's first
//! token that holds neither (and its place): a log whose lines all start with
//! a thread, an id or an address would otherwise put every template of a
//! length in one list (measured: 0.1 M lines/s with 3 000 templates, against
//! 2 M with the lists split). In the leaf it is compared with each template: the
//! **similarity** is the equal constant tokens at the same position divided
//! by the token count; a wildcard of the template does not count as equal
//! (Drain3's way, measured in `measurements.md`: counting it lets a template
//! that grew general swallow anything of its length). The line joins the most
//! similar template when the similarity is at least [`THRESHOLD`], else it
//! starts a new one. Joining makes every position where line and template
//! differ a wildcard: a template only ever becomes more general.
//!
//! The constants are the app's, not settings.

use super::mask::{Analyzed, WILD};
use super::template::{Template, Token};
use std::collections::HashMap;

/// Patterns a Log Space holds at most; lines of a new message after it go
/// to one "Other messages" pattern.
pub const MAX_PATTERNS: usize = 10_000;

/// Children of a node of the tree, past which a first token goes down the
/// wildcard branch.
const MAX_CHILDREN: usize = 100;

/// A line joins a template when its similarity is at least 1 / `THRESHOLD_DIV`
/// × `THRESHOLD_NUM` (0.5), compared in integers.
const THRESHOLD_NUM: usize = 1;
const THRESHOLD_DIV: usize = 2;

/// A Pattern of a Log Space: its place in the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PatternId(pub u32);

impl PatternId {
    /// The pattern of every message after the cap: "Other messages".
    pub const OTHER: PatternId = PatternId(u32::MAX - 1);

    pub fn index(self) -> usize {
        self.0 as usize
    }

    pub fn is_other(self) -> bool {
        self == Self::OTHER
    }
}

/// What feeding a line did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fed {
    pub id: PatternId,
    /// The line started a new pattern.
    pub created: bool,
    /// The line made its pattern's template more general.
    pub grew: bool,
}

/// Keys of the wildcard branch of one leaf, past which a new key shares the rest list.
const MAX_WILD_KEYS: usize = 2000;

#[derive(Debug, Default)]
struct Leaf {
    by_first: HashMap<Box<str>, Vec<u32>>,
    /// The wildcard branch, by the place of the line's first token with no
    /// digit or `∅` in it, then by that token.
    wild_by: Vec<HashMap<Box<str>, Vec<u32>>>,
    wild_keys: usize,
    /// Lines of the wildcard branch with no such token, or past the keys' cap.
    wild_rest: Vec<u32>,
}

/// The list of a leaf a line is looked up in and added to.
#[derive(Debug, Clone, Copy)]
enum Route {
    First,
    /// The wildcard branch, by the token at this place.
    Wild(usize),
    Rest,
}

impl Leaf {
    fn list(&self, route: Route, line: &Analyzed) -> &[u32] {
        match route {
            Route::First => self.by_first.get(line.token(0)).map_or(&[], Vec::as_slice),
            Route::Wild(p) => self.wild_by.get(p).and_then(|m| m.get(line.token(p))).map_or(&[], Vec::as_slice),
            Route::Rest => &self.wild_rest,
        }
    }

    fn push(&mut self, route: Route, line: &Analyzed, id: u32) {
        match route {
            Route::First => self.by_first.entry(line.token(0).into()).or_default().push(id),
            Route::Wild(p) => {
                if self.wild_by.len() <= p {
                    self.wild_by.resize_with(p + 1, HashMap::new);
                }
                let list = self.wild_by[p].entry(line.token(p).into()).or_default();
                if list.is_empty() {
                    self.wild_keys += 1;
                }
                list.push(id);
            }
            Route::Rest => self.wild_rest.push(id),
        }
    }

    /// Where `line` goes in this leaf.
    fn route(&self, line: &Analyzed) -> Route {
        let first = line.token(0);
        if !wild_first(first) && (self.by_first.contains_key(first) || self.by_first.len() < MAX_CHILDREN) {
            return Route::First;
        }
        match (0..line.len()).find(|&p| !wild_first(line.token(p))) {
            Some(p) => {
                let known = self.wild_by.get(p).is_some_and(|m| m.contains_key(line.token(p)));
                if known || self.wild_keys < MAX_WILD_KEYS { Route::Wild(p) } else { Route::Rest }
            }
            None => Route::Rest,
        }
    }
}

/// The tree and the templates under it.
#[derive(Debug, Default)]
pub struct Drain {
    templates: Vec<Template>,
    by_len: HashMap<usize, Leaf>,
    /// The pattern of the empty message, once there is one.
    empty: Option<u32>,
}

/// Whether a first token goes down the wildcard branch.
fn wild_first(token: &str) -> bool {
    token.chars().any(|c| c == WILD || c.is_ascii_digit())
}

impl Drain {
    pub fn new() -> Self {
        Self::default()
    }

    /// Patterns so far (not counting "Other messages").
    pub fn len(&self) -> usize {
        self.templates.len()
    }

    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    /// Whether a new message would go to "Other messages".
    pub fn is_full(&self) -> bool {
        self.templates.len() >= MAX_PATTERNS
    }

    /// The template of `id`.
    pub fn template(&self, id: PatternId) -> Option<&Template> {
        self.templates.get(id.index())
    }

    /// Every template, by id.
    pub fn templates(&self) -> &[Template] {
        &self.templates
    }

    /// Put `line` in its pattern.
    pub fn add(&mut self, line: &Analyzed) -> Fed {
        let n = line.len();
        if n == 0 {
            return match self.empty {
                Some(id) => Fed { id: PatternId(id), created: false, grew: false },
                None if self.is_full() => Fed { id: PatternId::OTHER, created: false, grew: false },
                None => {
                    let id = self.templates.len() as u32;
                    self.templates.push(Template::default());
                    self.empty = Some(id);
                    Fed { id: PatternId(id), created: true, grew: false }
                }
            };
        }
        let leaf = self.by_len.entry(n).or_default();
        // Which list of the leaf the line is looked up in and added to.
        let route = leaf.route(line);
        let list: &[u32] = leaf.list(route, line);

        // The most similar template; among equals the one with fewer
        // wildcards, then the older.
        let mut best: Option<(usize, usize, u32)> = None;
        for &id in list {
            let t = &self.templates[id as usize].tokens;
            let (mut equal, mut wilds) = (0usize, 0usize);
            for (i, tok) in t.iter().enumerate() {
                match tok {
                    Token::Const(c) if c == line.token(i) => equal += 1,
                    Token::Wild => wilds += 1,
                    _ => {}
                }
            }
            if best.is_none_or(|(e, w, _)| equal > e || (equal == e && wilds < w)) {
                best = Some((equal, wilds, id));
            }
        }
        if let Some((equal, _, id)) = best
            && equal * THRESHOLD_DIV >= n * THRESHOLD_NUM
        {
            let mut grew = false;
            for (i, tok) in self.templates[id as usize].tokens.iter_mut().enumerate() {
                if matches!(tok, Token::Const(c) if c != line.token(i)) {
                    *tok = Token::Wild;
                    grew = true;
                }
            }
            return Fed { id: PatternId(id), created: false, grew };
        }
        if self.templates.len() >= MAX_PATTERNS {
            return Fed { id: PatternId::OTHER, created: false, grew: false };
        }
        let id = self.templates.len() as u32;
        self.templates.push(Template::of_line(line));
        leaf.push(route, line, id);
        Fed { id: PatternId(id), created: true, grew: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A word of letters only for `i`, so no two are alike and none holds a digit.
    fn word(mut i: usize) -> String {
        let mut s = String::new();
        loop {
            s.push((b'a' + (i % 26) as u8) as char);
            i /= 26;
            if i == 0 {
                return s;
            }
        }
    }

    fn feed(d: &mut Drain, messages: &[&str]) -> Vec<Fed> {
        messages.iter().map(|m| d.add(&Analyzed::new(m))).collect()
    }

    #[test]
    fn numbers_and_ids_fold_by_masking() {
        let mut d = Drain::new();
        let f = feed(
            &mut d,
            &[
                "retry 3/5 after 214ms for order 7f3a9c2e-1b4d-4e8a-9f00-2c1d3e4f5a6b",
                "retry 4/5 after 1.5s for order 0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0",
            ],
        );
        assert_eq!(f[0].id, f[1].id);
        assert_eq!(d.len(), 1);
        assert_eq!(d.templates()[0].text(), "retry ∅/∅ after ∅ for order ∅");
    }

    #[test]
    fn a_word_that_changes_becomes_a_wildcard() {
        let mut d = Drain::new();
        let f = feed(&mut d, &["user bob logged in", "user alice logged in"]);
        assert_eq!(f[0].id, f[1].id);
        assert!(f[1].grew && !f[1].created);
        assert_eq!(d.templates()[0].text(), "user ∅ logged in");
    }

    #[test]
    fn values_after_names_and_urls_are_one_pattern() {
        let mut d = Drain::new();
        let f = feed(
            &mut d,
            &[
                "request user=u41 path=/api/v1/orders/52",
                "request user=u4 path=/api/v1/orders/7",
                "request user=bob path=/api/v1/cart/3",
            ],
        );
        assert!(f.iter().all(|x| x.id == f[0].id));
        assert_eq!(d.templates()[0].text(), "request user=∅ path=∅");
    }

    #[test]
    fn different_sentences_stay_apart() {
        let mut d = Drain::new();
        let f = feed(&mut d, &["login ok for bob", "login failed: quota exceeded"]);
        assert_ne!(f[0].id, f[1].id);
    }

    #[test]
    fn different_token_counts_stay_apart() {
        let mut d = Drain::new();
        let f = feed(&mut d, &["args: a b", "args: a b c"]);
        assert_ne!(f[0].id, f[1].id);
    }

    #[test]
    fn the_empty_message_is_one_pattern() {
        let mut d = Drain::new();
        let f = feed(&mut d, &["", "   ", "x y"]);
        assert_eq!(f[0].id, f[1].id);
        assert_ne!(f[0].id, f[2].id);
        assert_eq!(d.template(f[0].id).unwrap().text(), "(empty message)");
    }

    #[test]
    fn identical_masked_lines_always_join() {
        // Every token is a masked value: a masked `∅` is a constant, so the
        // same message is not a new pattern each time.
        let mut d = Drain::new();
        let f = feed(&mut d, &["12 34 56", "7 8 9", "100 200 300"]);
        assert!(f.iter().all(|x| x.id == f[0].id));
        assert_eq!(d.len(), 1);
    }

    #[test]
    fn a_general_template_does_not_swallow_other_messages() {
        let mut d = Drain::new();
        feed(&mut d, &["a b c d", "a x c d", "a y z d"]);
        // `a ∅ ∅ d` matches nothing else of its length by its wildcards.
        let f = feed(&mut d, &["a q r s"]);
        assert!(f[0].created);
    }

    #[test]
    fn a_template_only_grows() {
        let mut d = Drain::new();
        feed(&mut d, &["cache miss for key a1", "cache miss for key b2"]);
        let before = d.templates()[0].clone();
        feed(&mut d, &["cache miss for key c3", "cache miss for item c3"]);
        assert_eq!(d.len(), 1);
        assert_eq!(before.text(), "cache miss for key ∅");
        assert_eq!(d.templates()[0].text(), "cache miss for ∅ ∅");
    }

    #[test]
    fn the_result_does_not_depend_on_who_asks_twice() {
        let lines = ["a b c", "a b d", "x y z", "a q c", "x y w"];
        let run = || {
            let mut d = Drain::new();
            feed(&mut d, &lines);
            d.templates().iter().map(Template::text).collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn past_the_cap_lines_go_to_other_messages() {
        let mut d = Drain::new();
        for i in 0..MAX_PATTERNS {
            // Three tokens of their own, nothing in common with another.
            let w = word(i);
            let m = format!("{w} {w}x {w}y");
            let f = d.add(&Analyzed::new(&m));
            assert!(f.created, "{m}");
        }
        assert!(d.is_full());
        let f = d.add(&Analyzed::new("brand new message here"));
        assert_eq!(f.id, PatternId::OTHER);
        assert_eq!(d.len(), MAX_PATTERNS);
        // A message that fits a template still joins it.
        let w = word(5);
        let f = d.add(&Analyzed::new(&format!("{w} {w}x {w}y")));
        assert_eq!(f.id, PatternId(5));
    }

    #[test]
    fn many_first_tokens_share_the_wildcard_branch() {
        let mut d = Drain::new();
        for i in 0..150 {
            let w = word(i);
            d.add(&Analyzed::new(&format!("{w} {w}x {w}y")));
        }
        // 150 distinct first tokens of one length: 100 children, the rest
        // go down the wildcard branch and are still found there.
        let w = word(149);
        let again = d.add(&Analyzed::new(&format!("{w} {w}x {w}y")));
        assert!(!again.created);
        assert_eq!(d.len(), 150);
    }
}
