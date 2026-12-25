//! Saving and reading back the Log Spaces list: `spaces.json` under the config folder is written
//! (gathered, half a second after a change, and at quit); `shell/start_spaces.rs` reads it at start.

use super::entry::{SPACES_VERSION, SpacesFile, UPGRADED};
use crate::ws::Ws;
use log_core::files::config_file::ConfigFile;
use nsh_core::prelude::*;
use std::path::PathBuf;

/// How long changes are gathered before `spaces.json` is written.
const SAVE_AFTER: std::time::Duration = std::time::Duration::from_millis(500);

pub fn spaces_file() -> PathBuf {
    crate::files::paths::config_dir().join("spaces.json")
}

/// `spaces.json` as it is read and written: a newer version's is not written over.
fn file() -> ConfigFile {
    ConfigFile::at(spaces_file(), "saved Log Spaces").version(SPACES_VERSION)
}

/// Whether nothing is saved because `spaces.json` is a newer version's, since the start or since
/// that version wrote it.
pub(crate) fn left_to_newer() -> bool {
    file().left_to_newer()
}

/// What the saving of this window knows: its run (a window made again
/// starts a new one, and a write scheduled by the one before is dropped),
/// whether a write is waiting, and what `spaces.json` held when it was read
/// (None once a save was given to the writer, which looks at the file itself).
struct Saver {
    run: u64,
    waiting: bool,
    written: Option<String>,
}

thread_local! {
    static SAVER: std::cell::RefCell<Saver> = const { std::cell::RefCell::new(Saver { run: 0, waiting: false, written: None }) };
}

/// Called on every change to the Log Spaces, the tabs or the view shown:
/// writes `spaces.json` [`SAVE_AFTER`] later, with every change made by
/// then (a Live Log Space changes many times a second: one write gathers
/// them). Nothing is written when the text is what the file holds.
pub fn schedule_save(w: Ws) {
    let run = SAVER.with(|s| {
        let mut s = s.borrow_mut();
        if s.waiting || s.run == 0 {
            return None;
        }
        s.waiting = true;
        Some(s.run)
    });
    let Some(run) = run else { return };
    w.root.run(|| {
        set_timeout(SAVE_AFTER, move || {
            if SAVER.with(|s| s.borrow().run) != run {
                return;
            }
            SAVER.with(|s| s.borrow_mut().waiting = false);
            save_now(w);
        })
    });
}

/// Gives `spaces.json` to the writer thread now, if it would change. It is on disk after
/// `config_file::flush`.
pub fn save_now(w: Ws) {
    #[cfg(any(test, feature = "testing"))]
    crate::diagnostics::probe::ran(|c| &mut c.saves_made);
    let text = {
        let _t = crate::diagnostics::probe::timed("write.spaces_json_made");
        SpacesFile::now(w).to_json()
    };
    if SAVER.with(|s| s.borrow().written.as_ref() == Some(&text)) {
        return;
    }
    let _t = crate::diagnostics::probe::timed("write.spaces_json");
    // Whether this write succeeds is not known here: from now on the writer compares with the
    // file, so one that failed is tried again at the next change.
    SAVER.with(|s| s.borrow_mut().written = None);
    file().save_later(text);
}

/// Reads `spaces.json`: None when there is none. A file that does not read
/// is renamed `spaces.json.bad` (Err with what to say). One whose text cannot
/// be read is kept by the next save (`log_core::damaged`). A newer version's
/// is read as far as it can be and stays where it is ([`left_to_newer`]).
fn read_file() -> Result<Option<SpacesFile>, String> {
    let file = file();
    let Some(text) = file.read().ok() else { return Ok(None) };
    let path = file.path();
    match SpacesFile::from_json(&text) {
        Ok(mut f) => {
            // What moved to the cache folder is read from there.
            crate::spaces::cache_move::follow_saved(&mut f);
            Ok(Some(f))
        }
        Err(e) if file.left_to_newer() => {
            log::warn!("read saved Log Spaces failed: spaces.json of a newer version ({}): {}", path.display(), log_core::fail::json(&e));
            Ok(None)
        }
        Err(e) => {
            log::warn!("read saved Log Spaces failed: spaces.json ({}): {}", path.display(), log_core::fail::json(&e));
            let kept = match log_core::damaged::set_aside(path) {
                Ok(bad) => format!("kept as {}", log_core::fail::file_name(&bad)),
                Err(re) => {
                    log::warn!("set aside saved Log Spaces failed: spaces.json ({}): {}", path.display(), log_core::fail::describe(&re));
                    // Tried again before the first save, which fails when it still cannot move.
                    log_core::damaged::found(path, log_core::fail::json(&e));
                    "left as it is".to_string()
                }
            };
            Err(format!("Could not read the saved Log Spaces ({e}): {kept}"))
        }
    }
}

/// A new run of this window's saving begins: a write scheduled by an earlier run is dropped.
pub(crate) fn begin_run() -> u64 {
    SAVER.with(|s| {
        let mut s = s.borrow_mut();
        s.run += 1;
        s.waiting = false;
        s.run
    })
}

/// `spaces.json` is read for the run `run`: what it holds is `text` (the first save writes only if it differs).
pub(crate) fn set_written(run: u64, text: String) {
    SAVER.with(|s| {
        let mut s = s.borrow_mut();
        if s.run == run {
            s.written = Some(text);
        }
    });
}

/// `spaces.json` read, and whether it was an older version that was upgraded while reading.
pub(crate) fn read_saved() -> (Result<Option<SpacesFile>, String>, bool) {
    UPGRADED.with(|u| u.set(false));
    let read = read_file();
    let upgraded = UPGRADED.with(|u| u.replace(false));
    (read, upgraded)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every type `spaces.json` is written from, by the source it is declared in.
    const WRITTEN: [(&str, &[&str]); 14] = [
        (include_str!("entry.rs"), &["SpacesFile", "SpaceEntry", "SpaceKind", "SourceSpec", "ViewState", "TabRef", "KeptTab", "CompareSpec", "CompareSide", "StartKeyword"]),
        (include_str!("../../../log_core/src/filter.rs"), &["FilterState", "ColumnFilter", "ColumnCondition", "TimeRange"]),
        (include_str!("../../../log_core/src/pattern/template.rs"), &["Template", "Token"]),
        (include_str!("../../../log_core/src/scope.rs"), &["Scope"]),
        (include_str!("../../../log_core/src/view_cols.rs"), &["Cols", "ManualWidth"]),
        (include_str!("../../../log_core/src/workspace/log_space.rs"), &["ViewMode"]),
        (include_str!("../../../log_core/src/hl_template.rs"), &["SpaceHighlights", "Source", "HlRule"]),
        (include_str!("../../../log_core/src/hl_rule.rs"), &["RuleKind"]),
        (include_str!("../../../log_core/src/highlight.rs"), &["HighlightRule"]),
        (include_str!("../../../log_core/src/palette.rs"), &["HighlightColor", "Hue", "Shade"]),
        (include_str!("../../../log_core/src/bookmarks.rs"), &["Saved"]),
        (include_str!("../../../log_core/src/log_format.rs"), &["FormatChoice"]),
        (include_str!("../../../log_core/src/row_order.rs"), &["RowOrder", "RotationNumbering"]),
        (include_str!("../../../log_core/src/adb/advanced.rs"), &["LogcatAdvanced", "LogcatTime", "LogcatLayout"]),
    ];

    /// The version and the names as they were last looked at.
    const KEPT: &str = include_str!("../../tests/spaces_fields.txt");

    /// The word `s` ends with.
    fn last_word(s: &str) -> &str {
        s.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or(s)
    }

    /// The fields and variants of the type `ty` declared in `src`, in their order, without those
    /// that are never written. Read from the source: a field left out of the file while it is
    /// empty shows in no example.
    fn names<'a>(src: &'a str, ty: &str) -> Vec<&'a str> {
        let (a_struct, an_enum) = (format!("pub struct {ty} {{"), format!("pub enum {ty} {{"));
        let mut lines = src.lines().skip_while(|l| *l != a_struct && *l != an_enum);
        assert!(lines.next().is_some(), "{ty} is not declared where WRITTEN (spaces/store.rs) says");
        let mut names = Vec::new();
        let mut unwritten = false;
        for line in lines.take_while(|l| *l != "}") {
            let line = line.split("//").next().unwrap_or("").trim();
            if line.starts_with("#[") {
                unwritten |= matches!(line, "#[serde(skip)]" | "#[serde(skip_serializing)]" | "#[serde(default, skip_serializing)]");
                continue;
            }
            if line.is_empty() || std::mem::take(&mut unwritten) {
                continue;
            }
            if line.starts_with(|c: char| c.is_uppercase()) {
                let end = line.find(|c: char| !c.is_alphanumeric()).unwrap_or(line.len());
                names.push(&line[..end]);
            }
            let b = line.as_bytes();
            // `name: Type`, not the `::` of a path.
            let fields = line.match_indices(':').filter(|&(i, _)| b.get(i + 1) != Some(&b':') && (i == 0 || b[i - 1] != b':'));
            names.extend(fields.map(|(i, _)| last_word(&line[..i])));
        }
        names
    }

    #[test]
    fn a_change_of_what_spaces_json_holds_raises_its_version() {
        let mut now = format!("version {SPACES_VERSION}\n");
        for (src, types) in WRITTEN {
            for ty in types {
                now += &format!("{ty}: {}\n", names(src, ty).join(" "));
            }
        }
        if now.lines().eq(KEPT.lines()) {
            return;
        }
        let changed: Vec<&str> = now.lines().filter(|l| !KEPT.lines().any(|k| k == *l)).collect();
        let raised = KEPT.lines().next() != now.lines().next();
        let first = if raised {
            String::new()
        } else {
            format!(
                "SPACES_VERSION is still {SPACES_VERSION}: an app without the new field would read spaces.json, drop the field and write the file again. \
                 Raise SPACES_VERSION in spaces/entry.rs, and such an app leaves the file alone. (Keep the version only when nothing is lost that way.) Then: "
            )
        };
        panic!("What spaces.json holds changed: {changed:#?}\n{first}write this to crates/log_nsh/tests/spaces_fields.txt:\n\n{now}");
    }

    #[test]
    fn the_names_are_those_written() {
        let src = "pub struct A {\n    pub gone: u8,\n}\n\
                   #[serde(default)]\npub struct Ab {\n    /// Not: this.\n    #[serde(default)]\n    pub one: a::B<c::D>, // nor: this\n    #[serde(skip)]\n    pub left: u8,\n    pub(crate) two: u8,\n}\n\
                   pub enum E {\n    #[default]\n    Unit,\n    Tuple(x::Y),\n    Inline { a: u8, b_c: z::W },\n    Lines {\n        d: u8,\n    },\n}\n";
        assert_eq!(names(src, "Ab"), ["one", "two"]);
        assert_eq!(names(src, "E"), ["Unit", "Tuple", "Inline", "a", "b_c", "Lines", "d"]);
    }
}
