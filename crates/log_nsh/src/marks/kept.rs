//! Bookmarks kept with their Log Space. A Static Log Space keeps its
//! Bookmarks (those of its File Views too) in `SpaceEntry::bookmarks`, by the
//! files they were made on and their lines in them ([`Saved`]), not by rows
//! of a view: while a tab shows the Log Space they follow every change (in
//! `spaces::bookmark_mirror`, folded into the entry where it is saved or its tab closes), and
//! when its lines are read again (its tab closed and opened again, or files
//! added) they come back from there, in their Bookmarks list, with their
//! note. A Live Log Space's lines leave its window, so its Bookmarks are not
//! kept.
//!
//! What is left of `bookmarks.tsv` (where the app kept Bookmarks by file
//! before Log Spaces were kept) is a move, once: read at start, each of its
//! Bookmarks goes to the first Static Log Space of exactly its files, and
//! the file is renamed `bookmarks.tsv.migrated` when all are placed or the
//! app quits. It is not read again after that.

use log_core::files::config_file::unesc;
#[cfg(test)]
use log_core::files::config_file::esc;
use crate::marks::{Bookmark, Gone};
use log_core::bookmarks::Saved;
use crate::spaces::entry::{SourceSpec, SpaceEntry, SpaceKind};
use crate::spaces::timeline::Space;
use crate::ws::Ws;
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Weak};

#[derive(Default)]
struct State {
    /// Bookmarks of `bookmarks.tsv` not yet in a Log Space.
    waiting: Vec<Saved>,
    /// `bookmarks.tsv` was read and is still to be renamed.
    migrating: bool,
    /// The lines each Log Space showed when its Bookmarks were last put
    /// back: other lines (read again) put them back again.
    shown: HashMap<u64, Weak<Space>>,
}

thread_local! {
    static ST: RefCell<State> = RefCell::new(State::default());
}

pub fn file() -> PathBuf {
    log_core::files::config_file::path("bookmarks.tsv")
}

/// Where `bookmarks.tsv` goes once its Bookmarks are moved.
pub fn migrated_file() -> PathBuf {
    log_core::files::config_file::path("bookmarks.tsv.migrated")
}

/// `bookmark<TAB>list<TAB>note`, then a `file<TAB>path` line for each file
/// of its view, then a `line<TAB>file<TAB>line` line for each line.
#[cfg(test)]
pub fn to_text(v: &[Saved]) -> String {
    let mut s = String::new();
    for b in v {
        s += &format!("bookmark\t{}\t{}\n", b.list, esc(&b.note));
        for p in &b.paths {
            s += &format!("file\t{}\n", esc(&p.to_string_lossy()));
        }
        for (f, l) in &b.lines {
            s += &format!("line\t{f}\t{l}\n");
        }
    }
    s
}

/// What `bookmarks.tsv` holds; a Bookmark with no file or no line is left out.
pub fn from_text(text: &str) -> Vec<Saved> {
    let mut out: Vec<Saved> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f.as_slice() {
            ["bookmark", list, note] => out.push(Saved { list: list.parse().unwrap_or(1).max(1), note: unesc(note), paths: Vec::new(), lines: Vec::new(), ..Saved::default() }),
            ["file", p] => {
                if let Some(b) = out.last_mut() {
                    b.paths.push(PathBuf::from(unesc(p)));
                }
            }
            ["line", f, l] => {
                if let (Some(b), Ok(f), Ok(l)) = (out.last_mut(), f.parse::<usize>(), l.parse::<usize>()) {
                    if f < b.paths.len() {
                        b.lines.push((f, l));
                    }
                }
            }
            _ => {}
        }
    }
    out.retain(|b| !b.paths.is_empty() && !b.lines.is_empty());
    out
}

/// A line with no row, as one number for its card: its line number and record.
/// Only Static Log Spaces make these (a Live one's `seq` is its place in the file).
fn lost_seq(line: usize, record: Option<u32>) -> i64 {
    ((line as i64) << 32) | record.map_or(0, |r| i64::from(r) + 1)
}

fn lost_record(seq: i64) -> Option<u32> {
    (seq as u32).checked_sub(1)
}

/// The Bookmark `b` of the view `view` (a Log Space, or one file alone), as kept.
fn saved_of(view: &Space, b: &Bookmark) -> Option<Saved> {
    let (lines, at): (Vec<(usize, usize)>, Vec<(usize, Option<u32>)>) = b
        .rows
        .iter()
        .filter_map(|&r| {
            let (file, pos) = view.at(r)?;
            Some(((file, pos), (view.line_in_file(r).unwrap_or(pos + 1), view.record_number(r).map(|(n, _)| n))))
        })
        .unzip();
    let lost: Vec<(usize, usize, Option<u32>)> = b.gone.iter().map(|g| (g.file, (g.seq >> 32) as usize, lost_record(g.seq))).collect();
    (!lines.is_empty() || !lost.is_empty()).then(|| Saved { list: b.list, note: b.note.clone(), paths: view.files.iter().map(|f| f.path.clone()).collect(), lines, at, lost, by: b.by.clone() })
}

/// Where `s` goes in the Log Space `sp` (id `id`): the key of its view, its
/// rows there, and its lines that have none. A Bookmark of one file of several
/// is the File View's; any other is the Log Space's, its lines found by file
/// (files added since keep it; a line of a file no longer there leaves it).
///
/// A line is found by its number and record. One kept before that was written
/// is found by its row, or by the first record of its line where lines became
/// several rows; where that cannot be told it has no row, and is not put on
/// another line.
fn place_in(id: u64, sp: &Space, s: &Saved) -> Option<(u64, Vec<usize>, Vec<Gone>)> {
    let mine: Vec<&PathBuf> = sp.files.iter().map(|f| &f.path).collect();
    let alone = (s.paths.len() == 1 && mine.len() > 1).then(|| mine.iter().position(|m| **m == s.paths[0])).flatten();
    let (key, view, files): (u64, Option<Arc<Space>>, Vec<Option<usize>>) = match alone {
        Some(p) => (id << 16 | (p as u64 + 1), Some(sp.alone(p)?), vec![Some(0)]),
        None => (id << 16, None, s.paths.iter().map(|p| mine.iter().position(|m| *m == p)).collect()),
    };
    let view: &Space = view.as_deref().unwrap_or(sp);
    let mut rows: Vec<usize> = Vec::new();
    let mut gone: Vec<Gone> = Vec::new();
    let mut lose = |file: usize, line: usize, record: Option<u32>| {
        gone.push(Gone { file, seq: lost_seq(line, record), line, name: view.files[file].name.clone() });
    };
    // Kept by its row alone; None: nothing says where it is now.
    let by_row = |file: usize, pos: usize| view.row_of_unsplit(file, pos);
    for (i, &(f, pos)) in s.lines.iter().enumerate() {
        let Some(file) = files.get(f).copied().flatten() else { continue };
        match s.at.get(i) {
            Some(&(line, record)) => match view.row_of_file_line(file, line, record) {
                Some(row) => rows.push(row),
                None => lose(file, line, record),
            },
            None => match by_row(file, pos) {
                // Past the end of the file: left out.
                Some(pos) => rows.extend(view.row_of(file, pos)),
                None => lose(file, pos + 1, Some(0)),
            },
        }
    }
    for &(f, line, record) in &s.lost {
        let Some(file) = files.get(f).copied().flatten() else { continue };
        let row = match record {
            Some(0) => line.checked_sub(1).and_then(|pos| by_row(file, pos)).and_then(|pos| view.row_of(file, pos)),
            _ => view.row_of_file_line(file, line, record),
        };
        match row {
            Some(row) => rows.push(row),
            None => lose(file, line, record),
        }
    }
    rows.sort_unstable();
    rows.dedup();
    gone.sort_by_key(|g| (g.file, g.seq));
    gone.dedup();
    (!rows.is_empty() || !gone.is_empty()).then_some((key, rows, gone))
}

/// The Bookmarks of the Log Space `id` now, as kept, in their order.
fn saved_now(id: u64, sp: &Arc<Space>, bookmarks: &[Bookmark]) -> Vec<Saved> {
    bookmarks
        .iter()
        .filter(|b| b.space >> 16 == id)
        .filter_map(|b| {
            let part = (b.space & 0xffff) as usize;
            let view = if part == 0 { sp.clone() } else { sp.alone(part - 1)? };
            saved_of(&view, b)
        })
        .collect()
}

/// The files of `e` (as read, while read).
fn files_of(e: &SpaceEntry) -> Vec<PathBuf> {
    match &e.loaded {
        Some(sp) => sp.files.iter().map(|f| f.path.clone()).collect(),
        None => e.sources.iter().filter_map(|s| s.local_path()).collect(),
    }
}

/// The lists of the Bookmarks of `bookmarks.tsv` whose Log Space has not opened yet.
pub(super) fn waiting_lists() -> Vec<u32> {
    ST.with(|st| st.borrow().waiting.iter().map(|b| b.list).collect())
}

/// Moves each waiting Bookmark of `bookmarks.tsv` into the first Static Log
/// Space of exactly its files. Returns the Log Spaces read now that got one.
fn place_waiting(spaces: &mut [SpaceEntry]) -> HashSet<u64> {
    let mut got = HashSet::new();
    ST.with(|st| {
        let mut st = st.borrow_mut();
        if st.waiting.is_empty() {
            return;
        }
        let statics: Vec<(usize, HashSet<PathBuf>)> = spaces.iter().enumerate().filter(|(_, e)| e.kind == SpaceKind::Static).map(|(i, e)| (i, files_of(e).into_iter().collect())).collect();
        let waiting = std::mem::take(&mut st.waiting);
        for saved in waiting {
            let theirs: HashSet<PathBuf> = saved.paths.iter().cloned().collect();
            match statics.iter().find(|(_, files)| !files.is_empty() && *files == theirs) {
                Some(&(i, _)) => {
                    let e = &mut spaces[i];
                    if e.loaded.is_some() {
                        got.insert(e.id);
                    }
                    // What it holds now is in the entry first, so it is put back with this one.
                    if let Some(now) = crate::spaces::bookmark_mirror::take(e.id) {
                        e.bookmarks = now;
                    }
                    e.bookmarks.push(saved);
                }
                None => st.waiting.push(saved),
            }
        }
    });
    got
}

/// Renames `bookmarks.tsv` to `bookmarks.tsv.migrated` if it was read and
/// not yet renamed: the app quits, or all its Bookmarks are placed.
pub fn finish_migration() {
    let go = ST.with(|st| std::mem::replace(&mut st.borrow_mut().migrating, false));
    if go {
        if let Err(e) = std::fs::rename(file(), migrated_file()) {
            log::warn!("migrate bookmarks failed: bookmarks.tsv ({}): {}", file().display(), log_core::fail::describe(&e));
        }
    }
}

/// Puts Bookmarks back into Log Spaces read again (or read the first time,
/// from `bookmarks.tsv`), and keeps those of Log Spaces read now in
/// `SpaceEntry::bookmarks`.
fn sync(w: Ws) {
    let mut spaces = w.spaces.get_untracked();
    let before = spaces.clone();
    let mut kept = w.marks.kept().get_untracked();
    let kept_before = kept.clone();
    // Read again (or first): its Bookmarks come back from its entry.
    let mut back: HashSet<u64> = ST.with(|st| {
        let mut st = st.borrow_mut();
        st.shown.retain(|id, weak| spaces.iter().any(|e| e.id == *id && e.loaded.as_ref().is_some_and(|sp| std::ptr::eq(Arc::as_ptr(sp), weak.as_ptr()))));
        let mut back = HashSet::new();
        for e in spaces.iter().filter(|e| e.kind == SpaceKind::Static) {
            if let Some(sp) = &e.loaded {
                if !st.shown.contains_key(&e.id) {
                    st.shown.insert(e.id, Arc::downgrade(sp));
                    back.insert(e.id);
                }
            }
        }
        back
    });
    back.extend(place_waiting(&mut spaces));
    let mut lists: Vec<u32> = Vec::new();
    for e in spaces.iter().filter(|e| back.contains(&e.id)) {
        let Some(sp) = &e.loaded else { continue };
        kept.bookmarks.retain(|b| b.space >> 16 != e.id);
        // As kept the last time (read again), else as the entry holds them (read first).
        let held = crate::spaces::bookmark_mirror::take(e.id).unwrap_or_else(|| e.bookmarks.clone());
        for saved in &held {
            if let Some((key, rows, gone)) = place_in(e.id, sp, saved) {
                let id = kept.next_id;
                kept.next_id += 1;
                lists.push(saved.list);
                kept.bookmarks.push(Bookmark { id, space: key, rows: rows.into(), note: saved.note.clone(), list: saved.list, gone: gone.into(), by: saved.by.clone() });
            }
        }
    }
    // A Static Log Space no tab shows keeps its Bookmarks in its entry only.
    let resting: HashSet<u64> = spaces.iter().filter(|e| e.kind == SpaceKind::Static && e.loaded.is_none()).map(|e| e.id).collect();
    kept.bookmarks.retain(|b| !resting.contains(&(b.space >> 16)));
    for t in [&mut kept.target, &mut kept.last] {
        if t.is_some_and(|id| !kept.bookmarks.iter().any(|b| b.id == id)) {
            *t = None;
        }
    }
    // Kept as they are now, for every Static Log Space read now (in the mirror, not in
    // the entries: see `spaces::bookmark_mirror`).
    crate::spaces::bookmark_mirror::keep_only(|id| spaces.iter().any(|e| e.id == id && e.loaded.is_some() && e.kind == SpaceKind::Static));
    for e in spaces.iter_mut() {
        match (&e.loaded, e.kind) {
            (Some(sp), SpaceKind::Static) => crate::spaces::bookmark_mirror::set(e.id, saved_now(e.id, sp, &kept.bookmarks)),
            (_, SpaceKind::Live) => e.bookmarks.clear(),
            _ => {}
        }
    }
    if kept != kept_before {
        // A list they were in that is not there now comes back too.
        let mut have = w.marks.lists().get_untracked();
        let n = have.len();
        for l in lists {
            if !have.contains(&l) {
                have.push(l);
            }
        }
        if have.len() != n {
            have.sort_unstable();
            w.marks.lists.set(have);
        }
        w.marks.kept.set(kept);
    }
    if spaces != before {
        crate::spaces::set_entries(w, spaces);
    }
    if ST.with(|st| st.borrow().waiting.is_empty()) {
        finish_migration();
    }
}

/// What `sync` works out from the entries of `w.spaces`: for each, its id and
/// kind, which lines it holds (a Static one is read once, so the pointer says;
/// a Live one only whether it is read: its lines change with every batch), and
/// the sources of a Static one (the files `bookmarks.tsv` is matched to).
type Inputs = Vec<(u64, SpaceKind, usize, Vec<SourceSpec>)>;

fn sync_inputs(w: Ws) -> Inputs {
    let _t = crate::diagnostics::probe::timed("spaces.kept");
    w.spaces.with(|v| {
        v.iter()
            .map(|e| match e.kind {
                SpaceKind::Live => (e.id, e.kind, usize::from(e.loaded.is_some()), Vec::new()),
                SpaceKind::Static => (e.id, e.kind, e.loaded.as_ref().map_or(0, |sp| Arc::as_ptr(sp) as usize), e.sources.clone()),
            })
            .collect()
    })
}

/// Reads `bookmarks.tsv` once, if it is there; keeps Bookmarks with their
/// Log Space whenever either changes.
pub fn install(w: Ws) {
    // The Terminal's `/bookmark [note]` is plain data in `live`'s state; this reads it (move 6).
    effect(move || {
        let Some((_, note)) = w.term.bookmark_asked().get() else { return };
        untracked(|| {
            if let Err(e) = crate::marks::cmds::last_command(w, &note) {
                crate::live::console::note(w, e);
            }
        });
    });
    if let Ok(text) = std::fs::read_to_string(file()) {
        ST.with(|st| {
            let mut st = st.borrow_mut();
            st.waiting = from_text(&text);
            st.migrating = true;
        });
        nsh_core::element::desktop::on_app_quit(|| {
            finish_migration();
            async {}
        });
    }
    // `sync` reads from the entries only what `Inputs` holds; a Live batch
    // (a new `loaded` of a Live entry on every one) or a rename leaves it
    // equal, so the effect does not run, clone every entry and compare them.
    let inputs = computed(move || sync_inputs(w));
    effect(move || {
        inputs.with(|_| ());
        w.marks.kept().with(|_| ());
        untracked(|| sync(w));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trip() {
        let v = vec![
            Saved { list: 2, note: "a\tnote\nhere".into(), paths: vec!["/x/api.log".into(), "/x/db.log".into()], lines: vec![(0, 3), (1, 4)], ..Saved::default() },
            Saved { list: 1, note: String::new(), paths: vec!["/y/one.log".into()], lines: vec![(0, 0)], ..Saved::default() },
        ];
        assert_eq!(from_text(&to_text(&v)), v);
        // No line, or a line of a file not listed: left out.
        assert_eq!(from_text("bookmark\t1\tn\nfile\t/a\nline\t1\t2\n"), vec![]);
    }

    #[test]
    fn who_made_a_bookmark_is_kept_and_old_files_read_as_the_user() {
        let s = Saved { list: 1, note: "n".into(), paths: vec!["/x/api.log".into()], lines: vec![(0, 3)], by: Some("Claude Code".into()), ..Saved::default() };
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Saved>(&json).unwrap(), s);
        // Made by the user: not written.
        assert!(!serde_json::to_string(&Saved { by: None, ..s }).unwrap().contains("\"by\""));
        let old: Saved = serde_json::from_str(r#"{"list":1,"note":"","paths":["/a"],"lines":[[0,1]]}"#).unwrap();
        assert_eq!(old.by, None);
        assert!(old.at.is_empty() && old.lost.is_empty());
    }

    #[test]
    fn bookmarks_kept_by_row_go_to_the_first_record_and_new_ones_keep_theirs() {
        use crate::spaces::timeline::{Reading, SpaceFile};
        use log_core::parsed_file::ParsedFile;
        let line = r#"{"resourceLogs":[{"scopeLogs":[{"logRecords":[{"body":{"stringValue":"one"}},{"body":{"stringValue":"two"}}]}]}]}"#;
        let files = vec![SpaceFile::read("api.log".to_string(), "/x/api.log".into(), ParsedFile::from_text(&format!("plain\n{line}\nlast\n")))];
        let sp = Space::of_read("s".into(), files, Reading::default(), 4, 2);
        let kept = |lines: Vec<(usize, usize)>, at: Vec<(usize, Option<u32>)>| Saved { list: 1, paths: vec!["/x/api.log".into()], lines, at, ..Saved::default() };
        // Before records were rows: rows 1 and 2 were the lines 2 and 3.
        let (_, rows, gone) = place_in(1, &sp, &kept(vec![(0, 1), (0, 2)], Vec::new())).unwrap();
        assert_eq!((rows, gone.len()), (vec![1, 3], 0));
        // Kept now: the second record of line 2, and a line the file does not have.
        let (_, rows, gone) = place_in(1, &sp, &kept(vec![(0, 9), (0, 9)], vec![(2, Some(2)), (7, None)])).unwrap();
        assert_eq!(rows, vec![2]);
        assert_eq!(gone.iter().map(|g| (g.line, lost_record(g.seq))).collect::<Vec<_>>(), vec![(7, None)]);
        // As written again: the lost line stays with its Bookmark.
        let mut b = Bookmark::new(1, 1 << 16, rows, String::new(), 1, None);
        b.gone = gone.into();
        let again = saved_of(&sp, &b).unwrap();
        assert_eq!((again.at.clone(), again.lost.clone()), (vec![(2, Some(2))], vec![(0, 7, None)]));
    }

    #[test]
    fn a_waiting_bookmark_goes_to_the_first_static_space_of_exactly_its_files() {
        use crate::spaces::entry::{SourceSpec, ViewState};
        let entry = |id: u64, kind: SpaceKind, files: &[&str]| {
            let mut e = SpaceEntry::new(id, format!("s{id}"), kind, ViewState::default());
            e.sources = files.iter().map(|f| SourceSpec::Local(PathBuf::from(f))).collect();
            e
        };
        let mut spaces = vec![
            entry(1, SpaceKind::Static, &["/x/api.log"]),
            entry(2, SpaceKind::Live, &["/x/api.log", "/x/worker.log"]),
            entry(3, SpaceKind::Static, &["/x/worker.log", "/x/api.log"]),
            entry(4, SpaceKind::Static, &["/x/api.log", "/x/worker.log"]),
        ];
        let both = Saved { list: 1, note: "n".into(), paths: vec!["/x/api.log".into(), "/x/worker.log".into()], lines: vec![(1, 2)], ..Saved::default() };
        let other = Saved { list: 1, note: String::new(), paths: vec!["/x/db.log".into()], lines: vec![(0, 0)], ..Saved::default() };
        ST.with(|st| st.borrow_mut().waiting = vec![both.clone(), other.clone()]);
        // Not read: nothing to put back now.
        assert!(place_waiting(&mut spaces).is_empty());
        assert_eq!(spaces[2].bookmarks, vec![both]);
        assert!(spaces[0].bookmarks.is_empty() && spaces[1].bookmarks.is_empty() && spaces[3].bookmarks.is_empty());
        assert_eq!(ST.with(|st| st.borrow().waiting.clone()), vec![other]);
    }
}
