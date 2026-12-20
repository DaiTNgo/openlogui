//! Ranking by the typed words: where each lands in a name. No `Ws`, no window.

/// Where each typed word first lands in `name` (any case), the letters they
/// cover, and the first place; `None` when a word is not in it.
pub fn hits(name: &str, words: &[String]) -> Option<(Vec<bool>, usize)> {
    let lower: Vec<char> = name.to_lowercase().chars().collect();
    let mut mask = vec![false; lower.len()];
    let mut first = usize::MAX;
    for w in words {
        let wc: Vec<char> = w.chars().collect();
        let at = (0..=lower.len().saturating_sub(wc.len())).find(|&i| lower.len() >= wc.len() && lower[i..i + wc.len()] == wc[..])?;
        first = first.min(at);
        for m in &mut mask[at..at + wc.len()] {
            *m = true;
        }
    }
    Some((mask, first))
}

pub fn words_of(q: &str) -> Vec<String> {
    q.to_lowercase().split_whitespace().map(str::to_string).collect()
}
