//! A Highlight Rule as the list and the painter hold it: what it tests (a column value or a
//! Search Expression), its swatch, and how a typed rule is read. No UI in here.

use crate::column_key::ColumnKey;
use crate::filter_index::ColumnIndex;
use crate::highlight::{HighlightRule, MESSAGE_COLUMN};
use crate::palette::{HighlightColor, Hue, Shade, Tone};
use crate::search_expr::parse;

/// At most this many Highlight Rules are pinned to the ruler.
pub const MAX_PINNED: usize = 3;

/// The six hues of a new Highlight Rule's swatches, from the Highlight Palette.
pub const RULE_HUES: [Hue; 6] = [Hue::Orange, Hue::Amber, Hue::Green, Hue::Blue, Hue::Purple, Hue::Pink];

/// The names of [`RULE_HUES`], in their order (an agent picks a swatch by name).
pub const RULE_COLOR_NAMES: [&str; 6] = ["Orange", "Amber", "Green", "Blue", "Purple", "Pink"];

/// The six swatches of a new Highlight Rule for `tone`.
pub fn rule_colors_for(tone: Tone) -> [u32; 6] {
    RULE_HUES.map(|hue| HighlightColor::palette(hue, Shade::Medium).rgb(tone))
}

/// A column the Filter can use, with its values and how many rows hold each.
#[derive(Clone, PartialEq, Debug)]
pub struct ColInfo {
    pub key: String,
    /// As the panel writes it: LEVEL, MODULE, SOURCE, or the field's name.
    pub name: String,
    /// (as shown, folded, rows).
    pub values: Vec<(String, String, usize)>,
    /// More values than a Filter can tick (log_core's `MAX_DISTINCT`).
    pub overflow: bool,
    /// Lines that hold the field: Columns lists Detected Fields by it (never shown).
    pub lines: usize,
}

impl ColInfo {
    pub fn of(c: &ColumnIndex) -> Self {
        // log_nsh has no Log Name Column: that one keeps the index's label.
        let name = match ColumnKey::parse(&c.key) {
            Some(k) if k != ColumnKey::LogName => k.header().to_string(),
            _ => c.label.clone(),
        };
        let mut values: Vec<_> = c.values.iter().filter(|v| v.count > 0).map(|v| (v.display.clone(), v.folded.clone(), v.count)).collect();
        values.sort_by(|a, b| b.2.cmp(&a.2));
        ColInfo { key: c.key.clone(), name, values, overflow: c.overflow, lines: c.covered() }
    }

    /// A Filter Value as the column shows it.
    pub fn display(&self, folded: &str) -> String {
        self.values.iter().find(|v| v.1 == folded).map_or_else(|| folded.to_string(), |v| v.0.clone())
    }
}

/// What a Highlight Rule tests.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum RuleKind {
    /// A value of one column (`LEVEL = ERROR`), on `log_core::highlight`.
    Column(HighlightRule),
    /// A Search Expression over the whole line (`timeout && payment`).
    Expr(String),
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Rule {
    pub id: u64,
    pub kind: RuleKind,
    /// As the list writes it.
    pub text: String,
    /// One of the swatches (`rule_colors`).
    pub color: u32,
    pub on: bool,
    /// Pinned to the overview ruler (the Log Space's, as `on` is: worked out from its Highlight state, not kept in the rule).
    #[serde(default)]
    pub pinned: bool,
}

/// Reads what was typed in New rule: `COLUMN = value` (or `COLUMN: value`)
/// for a column of the space, else a Search Expression over the line.
pub fn parse_rule(id: u64, typed: &str, color: u32, columns: &[ColInfo]) -> Result<Rule, String> {
    let t = typed.trim();
    if t.is_empty() {
        return Err("Type a column value (LEVEL = ERROR) or words to find".to_string());
    }
    let hc = HighlightColor::Custom(crate::palette::format_hex(color));
    if let Some((left, right)) = t.split_once(['=', ':']) {
        let raw_right = right.trim();
        let (left, right) = (left.trim(), raw_right.trim_matches('"'));
        let key = left.to_lowercase().replace(' ', "_");
        let known = key == MESSAGE_COLUMN || columns.iter().any(|c| c.key == key || c.name.eq_ignore_ascii_case(left));
        // A column value is one literal: `LEVEL = ERROR && timeout` would
        // otherwise match the text "ERROR && timeout" and nothing else.
        let quoted = raw_right.len() >= 2 && raw_right.starts_with('"') && raw_right.ends_with('"');
        if known && !right.is_empty() && !quoted && raw_right.contains(['&', '|', '(', ')']) {
            return Err("A column value is one value: LEVEL = ERROR. For words, use && or || (timeout && payment)".to_string());
        }
        if known && !right.is_empty() {
            let key = columns.iter().find(|c| c.name.eq_ignore_ascii_case(left)).map_or(key, |c| c.key.clone());
            let (values, custom) = if key == MESSAGE_COLUMN { (vec![], vec![right.to_string()]) } else { (vec![right.to_string()], vec![]) };
            let rule = HighlightRule::new(id, &key, &values, &custom, hc).map_err(|e| format!("{e:?}"))?;
            let name = columns.iter().find(|c| c.key == key).map_or_else(|| key.to_uppercase(), |c| c.name.clone());
            return Ok(Rule { id, kind: RuleKind::Column(rule), text: format!("{name} = {right}"), color, on: true, pinned: false });
        }
    }
    match parse(t) {
        Ok(Some(_)) => Ok(Rule { id, kind: RuleKind::Expr(t.to_string()), text: t.to_string(), color, on: true, pinned: false }),
        Ok(None) => Err("Type a column value (LEVEL = ERROR) or words to find".to_string()),
        Err(e) => Err(e.message()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cols() -> Vec<ColInfo> {
        vec![ColInfo { key: "level".into(), name: "LEVEL".into(), values: vec![], overflow: false, lines: 1 }]
    }

    #[test]
    fn column_value_with_operator_is_refused_not_misread() {
        let err = parse_rule(1, "LEVEL = ERROR && timeout", 0xff0000, &cols()).unwrap_err();
        assert!(err.contains("one value"), "{err}");
        assert!(parse_rule(2, "LEVEL = ERROR || WARN", 0xff0000, &cols()).is_err());
        assert!(parse_rule(3, "LEVEL = (ERROR)", 0xff0000, &cols()).is_err());
    }

    #[test]
    fn plain_column_value_and_expression_still_parse() {
        assert!(matches!(parse_rule(1, "LEVEL = ERROR", 0xff0000, &cols()).unwrap().kind, RuleKind::Column(_)));
        assert!(matches!(parse_rule(2, "timeout && payment", 0xff0000, &cols()).unwrap().kind, RuleKind::Expr(_)));
        assert!(matches!(parse_rule(3, "LEVEL = \"a && b\"", 0xff0000, &cols()).unwrap().kind, RuleKind::Column(_)));
    }
}
