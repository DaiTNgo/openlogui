//! The columns of the Main View and the Bottom View: which are switched off, how wide each is, in what order they show (a Log Space keeps its own, in its `ViewState`).

use std::collections::BTreeMap;

/// The columns switched off in Columns, one switch for the Main View and
/// the Bottom View both, by the name of the column in the Log Format the
/// Log Space reads with (`level`, `module`, `pid`, …; ADR-0022): every
/// column of the format not listed here shows. TIMESTAMP and MESSAGE have
/// no switch: they always show. A Log Space keeps its own (in its `ViewState`).
#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(from = "SavedCols")]
pub struct Cols {
    /// The file of each row: shown only in a Log Space of several files.
    pub source: bool,
    /// SOURCE was switched in Columns: Settings' Source Column no longer sets it.
    pub source_own: bool,
    /// The columns of the Log Format switched off, by field name.
    pub off: Vec<String>,
    /// The widths the user set by hand (Column Resize Handle), by
    /// [`ViewCol::key`]; a column not listed is Auto-fit. One width for both
    /// views, kept with the Log Space, and kept while the column is switched off.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub widths: BTreeMap<String, ManualWidth>,
    /// The order the user dragged columns into, by [`ViewCol::key`]. Listed columns trade places
    /// among themselves; the others stay where the Log Format puts them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
}

/// A width the user set by hand: `px` wide at text size `font` (the Main
/// View's mono size then), so it follows the text size (`px * font_now /
/// font`) and still holds about as many characters.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct ManualWidth {
    pub px: f32,
    pub font: f32,
}

impl Eq for ManualWidth {}

/// `Cols` as kept, also as kept before the columns followed the Log Format
/// (`level` and `module` switches), which become the same columns off.
#[derive(serde::Deserialize)]
struct SavedCols {
    #[serde(default = "yes")]
    source: bool,
    #[serde(default)]
    source_own: bool,
    #[serde(default)]
    off: Vec<String>,
    #[serde(default)]
    level: Option<bool>,
    #[serde(default)]
    module: Option<bool>,
    #[serde(default)]
    widths: BTreeMap<String, ManualWidth>,
    #[serde(default)]
    order: Vec<String>,
}

fn yes() -> bool {
    true
}

impl From<SavedCols> for Cols {
    fn from(s: SavedCols) -> Self {
        let mut off = s.off;
        for (key, on) in [("level", s.level), ("module", s.module)] {
            if on == Some(false) && !off.iter().any(|k| k == key) {
                off.push(key.to_string());
            }
        }
        Cols { source: s.source, source_own: s.source_own, off, widths: s.widths, order: s.order }
    }
}

/// A column the Main View and the Bottom View draw, besides the gutter and
/// MESSAGE (always last, stretching): in the order of [`Cols::layout`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ViewCol {
    Time,
    Source,
    Level,
    Module,
    /// A field of the Log Format that is not a fixed column (`pid`, `thread`).
    Field(String),
    /// A Detected Field switched on.
    Detected(String),
}

impl ViewCol {
    /// Its key: the test ids' and `Cols::off`'s (`time`, `source`, `level`, `module`, the field's name).
    pub fn key(&self) -> &str {
        match self {
            ViewCol::Time => "time",
            ViewCol::Source => "source",
            ViewCol::Level => "level",
            ViewCol::Module => "module",
            ViewCol::Field(k) | ViewCol::Detected(k) => k,
        }
    }

    /// Its name in the Column Headers and in Columns: as the Log Format names it.
    pub fn name(&self) -> String {
        match self {
            ViewCol::Time => "TIMESTAMP".into(),
            ViewCol::Detected(k) => k.clone(),
            other => other.key().to_uppercase(),
        }
    }
}

/// A column of the Log Format (or SOURCE) as Columns lists it, from the
/// format's fields: `timestamp` -> TIMESTAMP, `message` -> None (MESSAGE
/// is listed last on its own).
fn format_col(field: &str) -> Option<ViewCol> {
    Some(match field {
        "timestamp" => ViewCol::Time,
        "level" => ViewCol::Level,
        "module" => ViewCol::Module,
        "message" => return None,
        f => ViewCol::Field(f.to_string()),
    })
}

impl Cols {
    /// A new Log Space's columns: every column of its format on, SOURCE as
    /// `source` says.
    pub fn starting(source: bool) -> Self {
        Cols { source, source_own: false, off: Vec::new(), widths: BTreeMap::new(), order: Vec::new() }
    }

    /// Whether the column `key` of the format is switched on.
    pub fn on(&self, key: &str) -> bool {
        !self.off.iter().any(|k| k == key)
    }

    /// Switches the column `key` (SOURCE: `source`) on or off.
    pub fn flip(&mut self, key: &str) {
        if key == "source" {
            self.source = !self.source;
            self.source_own = true;
        } else if let Some(i) = self.off.iter().position(|k| k == key) {
            self.off.remove(i);
        } else {
            self.off.push(key.to_string());
        }
    }

    /// The width the user set for column `key` by hand (None: Auto-fit).
    pub fn manual(&self, key: &str) -> Option<ManualWidth> {
        self.widths.get(key).copied()
    }

    /// Sets column `key` to `px` wide at text size `font`. A width or size
    /// that is not a positive number sets nothing.
    pub fn set_width(&mut self, key: &str, px: f32, font: f32) {
        if px.is_finite() && px > 0.0 && font.is_finite() && font > 0.0 {
            self.widths.insert(key.to_string(), ManualWidth { px, font });
        }
    }

    /// Column `key` back to Auto-fit.
    pub fn auto_fit(&mut self, key: &str) {
        self.widths.remove(key);
    }

    /// Every column back to Auto-fit.
    pub fn auto_fit_all(&mut self) {
        self.widths.clear();
    }

    /// The columns Columns lists, in order, for a Log Format of `fields`:
    /// its columns in its order, TIMESTAMP first when it has none, SOURCE
    /// right after TIMESTAMP in a Log Space of several files (`merged`).
    /// MESSAGE is not among them: it is always last.
    pub fn listed(fields: &[String], merged: bool) -> Vec<ViewCol> {
        let mut out: Vec<ViewCol> = Vec::new();
        for f in fields {
            if let Some(c) = format_col(f) {
                if !out.contains(&c) {
                    out.push(c);
                }
            }
        }
        // A format that names no field (raw) shows each line as received: no TIMESTAMP column either.
        if !out.contains(&ViewCol::Time) && !fields.is_empty() {
            out.insert(0, ViewCol::Time);
        }
        if merged {
            let at = out.iter().position(|c| *c == ViewCol::Time).map_or(0, |i| i + 1);
            out.insert(at, ViewCol::Source);
        }
        out
    }

    /// [`Cols::listed`] in the user's order (ADR-0052). TIMESTAMP does not move.
    pub fn arranged(&self, fields: &[String], merged: bool) -> Vec<ViewCol> {
        let mut out = Cols::listed(fields, merged);
        self.arrange(&mut out, |c| c.key());
        out
    }

    /// The items `order` names trade places among themselves to follow it; the others stay.
    pub fn arrange<T: Clone>(&self, items: &mut [T], key: impl Fn(&T) -> &str) {
        let rank = |t: &T| self.order.iter().position(|k| k == key(t));
        let slots: Vec<usize> = (0..items.len()).filter(|&i| rank(&items[i]).is_some()).collect();
        let mut picked: Vec<T> = slots.iter().map(|&i| items[i].clone()).collect();
        picked.sort_by_key(|t| rank(t));
        for (i, t) in slots.into_iter().zip(picked) {
            items[i] = t;
        }
    }

    /// Moves `key` to place `to` among `group`, the keys of one part of Columns in the order it
    /// shows them; `order` keeps the whole group as it then stands. False: nothing moved.
    pub fn move_col(&mut self, group: &[String], key: &str, to: usize) -> bool {
        let Some(from) = group.iter().position(|k| k == key) else { return false };
        let to = to.min(group.len() - 1);
        if from == to {
            return false;
        }
        let mut seq = group.to_vec();
        let k = seq.remove(from);
        seq.insert(to, k);
        self.order.retain(|k| !seq.contains(k));
        self.order.extend(seq);
        true
    }

    /// The columns both views draw, in order (ADR-0022): those of
    /// [`Cols::listed`] switched on, then the Detected Fields switched on
    /// (`det`) that are not the format's own; MESSAGE comes after them all.
    pub fn layout(&self, fields: &[String], merged: bool, det: &[String]) -> Vec<ViewCol> {
        let mut out: Vec<ViewCol> = self.arranged(fields, merged)
            .into_iter()
            .filter(|c| match c {
                ViewCol::Time => true,
                ViewCol::Source => self.source,
                c => self.on(c.key()),
            })
            .collect();
        let mut det: Vec<&String> = det.iter().filter(|d| !fields.iter().any(|f| f == *d)).collect();
        self.arrange(&mut det, |d| d.as_str());
        out.extend(det.into_iter().map(|d| ViewCol::Detected(d.clone())));
        out
    }

    /// How many columns of the format (and SOURCE, in a Log Space of
    /// several files) are switched off ("+N hidden").
    pub fn hidden(&self, fields: &[String], merged: bool) -> usize {
        Cols::listed(fields, merged)
            .iter()
            .filter(|c| match c {
                ViewCol::Time => false,
                ViewCol::Source => !self.source,
                c => !self.on(c.key()),
            })
            .count()
    }

    /// "Show all": every column of the format, and SOURCE, on again.
    pub fn show_all(&mut self, merged: bool) {
        self.off.clear();
        if merged && !self.source {
            self.source = true;
            self.source_own = true;
        }
    }

    /// Keeps the switches of the columns a Log Format of `fields` has: a
    /// column it no longer has forgets its switch (ADR-0022).
    pub fn keep_only(&mut self, fields: &[String]) {
        self.off.retain(|k| fields.iter().any(|f| f == k));
    }
}

/// Whether `key` is a field of the lines (a Log Format's or Detected), not a fixed column.
pub fn is_detected(key: &str) -> bool {
    !crate::columns::BUILT_IN.iter().any(|(k, _)| *k == key)
}

#[cfg(test)]
mod order_tests {
    use super::*;

    fn v(k: &[&str]) -> Vec<String> {
        k.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn moved_columns_trade_places_and_the_others_stay() {
        let fields = v(&["timestamp", "level", "module", "pid", "message"]);
        let mut c = Cols::starting(true);
        assert!(c.move_col(&v(&["level", "module", "pid"]), "pid", 0));
        assert_eq!(c.arranged(&fields, false).iter().map(ViewCol::key).collect::<Vec<_>>(), ["time", "pid", "level", "module"]);
        // The Detected Fields keep an order of their own.
        assert!(c.move_col(&v(&["req", "res"]), "res", 0));
        let drawn = c.layout(&fields, false, &v(&["req", "res"]));
        assert_eq!(drawn.iter().map(ViewCol::key).collect::<Vec<_>>(), ["time", "pid", "level", "module", "res", "req"]);
        assert!(!c.move_col(&v(&["level"]), "level", 5), "nowhere to go");
    }
}
