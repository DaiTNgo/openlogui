//! The Main View's columns: which are switched off, how wide each is, in what order they show.

use nsh_core::prelude::*;
use crate::ws::*;
use crate::kit::*;
use crate::filter::compute::{ColInfo, Latest, Paints, Passing};
use crate::focus::tabs::{FTab, Listed};
use log_core::search::{Bad, Matches};
use crate::spaces::entry::ViewState;
use crate::spaces::timeline::Space;
use log_core::filter::FilterState;
use nsh_core::element::reactive::create_root;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::collections::BTreeMap;
use std::path::PathBuf;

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
        Cols { source: s.source, source_own: s.source_own, off, widths: s.widths }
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
    /// Settings' Source Column says.
    pub fn starting(source: bool) -> Self {
        Cols { source, source_own: false, off: Vec::new(), widths: BTreeMap::new() }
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
        if !out.contains(&ViewCol::Time) {
            out.insert(0, ViewCol::Time);
        }
        if merged {
            let at = out.iter().position(|c| *c == ViewCol::Time).map_or(0, |i| i + 1);
            out.insert(at, ViewCol::Source);
        }
        out
    }

    /// The columns both views draw, in order (ADR-0022): those of
    /// [`Cols::listed`] switched on, then the Detected Fields switched on
    /// (`det`) that are not the format's own; MESSAGE comes after them all.
    pub fn layout(&self, fields: &[String], merged: bool, det: &[String]) -> Vec<ViewCol> {
        let mut out: Vec<ViewCol> = Cols::listed(fields, merged)
            .into_iter()
            .filter(|c| match c {
                ViewCol::Time => true,
                ViewCol::Source => self.source,
                c => self.on(c.key()),
            })
            .collect();
        for d in det {
            if !fields.iter().any(|f| f == d) {
                out.push(ViewCol::Detected(d.clone()));
            }
        }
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
    !log_core::columns::BUILT_IN.iter().any(|(k, _)| *k == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    fn keys(cols: &[ViewCol]) -> Vec<String> {
        cols.iter().map(|c| c.name()).collect()
    }

    #[test]
    fn columns_follow_the_log_format_in_its_order() {
        let fields = v(&["timestamp", "pid", "level", "thread", "message"]);
        let c = Cols::starting(true);
        assert_eq!(keys(&Cols::listed(&fields, false)), v(&["TIMESTAMP", "PID", "LEVEL", "THREAD"]));
        // SOURCE right after TIMESTAMP in a Log Space of several files.
        assert_eq!(keys(&c.layout(&fields, true, &[])), v(&["TIMESTAMP", "SOURCE", "PID", "LEVEL", "THREAD"]));
        // A format without MODULE: no MODULE; a new Log Space: nothing hidden.
        assert!(!keys(&c.layout(&fields, true, &[])).contains(&"MODULE".to_string()));
        assert_eq!(c.hidden(&fields, true), 0);
        // Detected Fields switched on come after the format's columns; one of the format's is not detected twice.
        assert_eq!(keys(&c.layout(&fields, false, &v(&["region", "pid"]))), v(&["TIMESTAMP", "PID", "LEVEL", "THREAD", "region"]));
        // Auto-detect: TIMESTAMP, LEVEL, MODULE.
        assert_eq!(keys(&Cols::listed(&crate::formats::fields_of(None), false)), v(&["TIMESTAMP", "LEVEL", "MODULE"]));
        // A format without a timestamp still has TIMESTAMP first.
        assert_eq!(keys(&Cols::listed(&v(&["client", "status"]), true)), v(&["TIMESTAMP", "SOURCE", "CLIENT", "STATUS"]));
    }

    #[test]
    fn switches_are_kept_by_column_name() {
        let mut c = Cols::starting(true);
        c.flip("level");
        let fields = v(&["timestamp", "level", "module", "message"]);
        assert_eq!(c.hidden(&fields, false), 1);
        assert!(!keys(&c.layout(&fields, false, &[])).contains(&"LEVEL".to_string()));
        // Another format with LEVEL and HOST: LEVEL stays off, HOST shows; MODULE's switch is forgotten.
        c.flip("module");
        let other = v(&["timestamp", "host", "level", "message"]);
        c.keep_only(&other);
        assert_eq!(c.off, v(&["level"]));
        assert_eq!(keys(&c.layout(&other, false, &[])), v(&["TIMESTAMP", "HOST"]));
        // Show all: the format's columns and SOURCE on, Detected Fields untouched.
        c.source = false;
        assert_eq!(c.hidden(&other, true), 2);
        c.show_all(true);
        assert_eq!((c.hidden(&other, true), c.source, c.source_own), (0, true, true));
        assert_eq!(keys(&c.layout(&other, true, &[])), v(&["TIMESTAMP", "SOURCE", "HOST", "LEVEL"]));
    }

    #[test]
    fn columns_kept_before_they_followed_the_format_still_read() {
        let old: Cols = serde_json::from_str(r#"{"source":false,"level":false,"module":true,"source_own":true}"#).unwrap();
        assert_eq!(old, Cols { source: false, source_own: true, off: v(&["level"]), ..Cols::starting(false) });
        let new = Cols { source: true, source_own: false, off: v(&["pid"]), ..Cols::starting(true) };
        assert_eq!(serde_json::from_str::<Cols>(&serde_json::to_string(&new).unwrap()).unwrap(), new);
        assert_eq!(serde_json::from_str::<Cols>("{}").unwrap(), Cols::starting(true));
    }

    #[test]
    fn manual_widths_are_kept_and_old_files_read_as_all_auto() {
        let mut c = Cols::starting(true);
        assert_eq!(c.manual("module"), None);
        c.set_width("module", 140.0, 12.0);
        c.set_width("pid", 55.5, 12.0);
        assert_eq!(c.manual("module"), Some(ManualWidth { px: 140.0, font: 12.0 }));
        // Kept with the Log Space: written, then read back.
        let back: Cols = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        assert_eq!(back.manual("pid"), Some(ManualWidth { px: 55.5, font: 12.0 }));
        // A file from before widths has none: every column Auto-fit.
        let old: Cols = serde_json::from_str(r#"{"source":true,"source_own":false,"off":["level"]}"#).unwrap();
        assert!(old.widths.is_empty() && old.manual("module").is_none());
        // Cols with no widths do not write the field.
        assert!(!serde_json::to_string(&Cols::starting(true)).unwrap().contains("widths"));
    }

    #[test]
    fn widths_stay_while_a_column_is_off_and_auto_fit_takes_them_away() {
        let mut c = Cols::starting(true);
        c.set_width("module", 140.0, 12.0);
        c.set_width("level", 70.0, 12.0);
        c.flip("module");
        assert!(!c.on("module") && c.manual("module").is_some());
        c.flip("module");
        assert_eq!(c.manual("module"), Some(ManualWidth { px: 140.0, font: 12.0 }));
        // A new width for the same column replaces the old one.
        c.set_width("module", 90.0, 12.0);
        assert_eq!(c.widths.len(), 2);
        assert_eq!(c.manual("module").map(|m| m.px), Some(90.0));
        c.auto_fit("module");
        assert!(c.manual("module").is_none() && c.manual("level").is_some());
        c.auto_fit_all();
        assert!(c.widths.is_empty());
        // Not a width: nothing set.
        c.set_width("time", f32::NAN, 12.0);
        c.set_width("time", 0.0, 12.0);
        c.set_width("time", 100.0, 0.0);
        assert!(c.widths.is_empty());
    }
}
