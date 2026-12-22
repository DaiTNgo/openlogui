//! Device Files: Transfer Rows. A Transfer shown on the row of its file or folder, from the same
//! `Rt::transfers` as the Transfers panel (an agent's too): what each row shows ([`marks`]), and
//! the parts of a row that show it.

use crate::devices::Rt;
use crate::devices::Transfer;
use crate::devices::xfer;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::Ws;
use log_core::units::format_bytes;
use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use super::META_COL_W;
use super::super::files_view::FilesView;
use super::{OWNER_COL_W, PERM_COL_W};

/// The most files of one upload that get a row each; more are one "N files" row.
const TEMP_ROWS_MAX: usize = 20;
/// Where a Transfer Row's words stand: the Size and Modified columns and the gap between them.
const META_SPAN: f32 = META_COL_W * 2.0 + sp::SM;
/// A bar just started still shows a sliver.
const BAR_MIN: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum RowState {
    /// Copying, or waiting its turn.
    Running,
    Error,
    /// Ended well a moment ago.
    Done,
}

/// What one row shows of its Transfer (or of the Transfers it stands for).
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Mark {
    pub state: RowState,
    pub up: bool,
    /// The Transfers it stands for: × and Retry act on each.
    pub ids: Vec<u64>,
    pub done: u64,
    pub total: u64,
    /// A folder's, or an "N files" row's: (files ended, of).
    pub files: Option<(usize, usize)>,
}

impl Mark {
    fn pct(&self) -> u8 {
        let (d, n) = match (self.total, self.files) {
            (0, Some((d, n))) => (d as u64, n as u64),
            (t, _) => (self.done, t),
        };
        if n == 0 { 0 } else { (d.saturating_mul(100) / n).min(100) as u8 }
    }
}

/// What a row of an upload not listed yet is: it is made once, for as long as this stays.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Head {
    pub key: String,
    /// What the row says: a name (a folder's without `/`), or "N files".
    pub name: String,
    pub dir: bool,
    /// What its parts' test ids end with.
    pub id: String,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Temp {
    pub head: Head,
    pub mark: Mark,
}

/// The Transfer Rows of the folder shown.
#[derive(Clone, PartialEq, Debug, Default)]
pub(super) struct Marks {
    /// By the name of a listed file or folder.
    pub rows: HashMap<String, Mark>,
    /// Uploads not listed yet, in the order they were added.
    pub temps: Vec<Temp>,
}

/// What a row shows of `ts`; None when there is nothing to show (cancelled, or done a while ago).
/// `many`: the files are counted even for one (an "N files" row).
fn mark(ts: &[&Transfer], many: bool) -> Option<Mark> {
    let live: Vec<&&Transfer> = ts.iter().filter(|t| !t.cancelled).collect();
    let state = if live.iter().any(|t| !t.finished) {
        RowState::Running
    } else if live.iter().any(|t| t.error.is_some()) {
        RowState::Error
    } else if live.iter().any(|t| t.fresh) {
        RowState::Done
    } else {
        return None;
    };
    let ok = |t: &Transfer| t.finished && t.error.is_none();
    Some(Mark {
        state,
        up: live[0].up,
        ids: live.iter().map(|t| t.id).collect(),
        done: live.iter().map(|t| if ok(t) { t.total.max(t.done) } else { t.done }).sum(),
        total: live.iter().map(|t| t.total).sum(),
        files: if many { Some((live.iter().filter(|t| ok(t)).count(), live.len())) } else { live[0].files },
    })
}

/// The name of `remote` when it is directly in the folder `dir` (ending in `/`), and whether it is a folder.
fn name_in<'a>(remote: &'a str, dir: &str) -> Option<(&'a str, bool)> {
    let path = remote.strip_suffix('/').unwrap_or(remote);
    let name = path.strip_prefix(dir)?;
    (!name.is_empty() && !name.contains('/')).then_some((name, path.len() != remote.len()))
}

/// The Transfer Rows of the folder `dir`, which lists the names `listed`.
pub(super) fn marks(transfers: &[Transfer], dir: &str, listed: &HashSet<&str>) -> Marks {
    let here: Vec<(&Transfer, &str, bool)> = transfers
        .iter()
        .filter(|t| !t.editing && !t.install)
        .filter_map(|t| name_in(&t.remote, dir).map(|(n, d)| (t, n, d)))
        .collect();
    let mut batches: BTreeMap<u64, Vec<&Transfer>> = BTreeMap::new();
    for (t, _, _) in here.iter().filter(|(t, ..)| t.up && t.batch != 0) {
        batches.entry(t.batch).or_default().push(t);
    }
    batches.retain(|_, v| v.len() > TEMP_ROWS_MAX);
    // One per name: the latest, but a running one over a later one that ended.
    let mut latest: HashMap<&str, (&Transfer, bool)> = HashMap::new();
    for (t, name, is_dir) in here.iter().filter(|(t, ..)| !(t.up && batches.contains_key(&t.batch))) {
        if !latest.get(name).is_some_and(|(old, _)| !old.finished && t.finished) {
            latest.insert(name, (t, *is_dir));
        }
    }
    let mut out = Marks::default();
    let mut temps: Vec<(u64, Temp)> = Vec::new();
    for (name, (t, is_dir)) in latest {
        let Some(m) = mark(&[t], false) else { continue };
        if listed.contains(name) {
            out.rows.insert(name.to_string(), m);
        } else if t.up {
            let head = Head { key: t.remote.clone(), name: name.to_string(), dir: is_dir, id: name.to_string() };
            temps.push((t.id, Temp { head, mark: m }));
        }
    }
    for (batch, ts) in batches {
        if let Some(m) = mark(&ts, true) {
            let head = Head { key: format!("batch:{batch}"), name: format!("{} files", ts.len()), dir: false, id: "batch".into() };
            temps.push((batch, Temp { head, mark: m }));
        }
    }
    temps.sort_by_key(|(id, _)| *id);
    out.temps = temps.into_iter().map(|(_, t)| t).collect();
    out
}

/// [`marks`] of what Files shows of a Device.
pub(super) fn marks_of(rt: &Rt) -> Marks {
    if rt.transfers.is_empty() {
        return Marks::default();
    }
    let listed = match &rt.entries {
        Some(Ok(v)) => v.iter().map(|e| e.name.as_str()).collect(),
        _ => HashSet::new(),
    };
    marks(&rt.transfers, &rt.dir, &listed)
}

/// Only the state: what a row's parts are made again for. A tick of the progress is not one.
fn state_of(mark: Memo<Option<Mark>>) -> Memo<Option<RowState>> {
    computed(move || mark.with(|m| m.as_ref().map(|m| m.state)))
}

/// The row's icon: the file's or folder's, a warning after a failure, a check just after it ended well.
pub(super) fn row_icon(mark: Memo<Option<Mark>>, is_dir: bool, id: String) -> View {
    let state = state_of(mark);
    view().child(dynamic(move || match state.get() {
        Some(RowState::Error) => icon(Lucide::CircleAlert, size::ICON).text_color(theme().destructive).label("Transfer failed").test_id(&format!("dev-row-error-{id}")),
        Some(RowState::Done) => icon(Lucide::Check, size::ICON).text_color(theme().ok_text()).label("Transfer done").test_id(&format!("dev-row-done-{id}")),
        _ => icon(if is_dir { Lucide::Folder } else { Lucide::File }, size::ICON).text_color(if is_dir { theme().muted_foreground } else { theme().fg_2() }),
    }))
}

/// `3/10 files` beside the name of a folder (or an "N files" row) being copied.
pub(super) fn files_note(mark: Memo<Option<Mark>>, id: String) -> View {
    let shows = computed(move || mark.with(|m| m.as_ref().is_some_and(|m| m.state != RowState::Done && m.files.is_some())));
    view().flex_none().child(when(move || shows.get(), move || {
        let words = move || SharedString::from(mark.with(|m| m.as_ref().and_then(|m| m.files).map(|(d, n)| format!("{d}/{n} files")).unwrap_or_default()));
        mono(words).text_xs().text_color(theme().faint()).test_id(&format!("dev-row-files-{id}"))
    }))
}

/// The Size and Modified cells: `idle`, or while copying `done / total`, or Retry after a failure.
/// `known`: the file's size as listed, for a download that has not said its size yet.
pub(super) fn meta(w: Ws, name: &str, mark: Memo<Option<Mark>>, id: String, known: u64, idle: impl Fn() -> View + 'static) -> View {
    let state = state_of(mark);
    let n = name.to_string();
    view().flex_none().flex_row().items_center().justify_end().min_w(px(META_SPAN)).child(dynamic(move || match state.get() {
        Some(RowState::Running) => {
            let words = move || {
                SharedString::from(mark.with(|m| {
                    m.as_ref().map(|m| format!("{} / {}", format_bytes(m.done), format_bytes(if m.total == 0 { known } else { m.total }))).unwrap_or_default()
                }))
            };
            view().child(mono(words).text_xs().text_color(theme().faint()).test_id(&format!("dev-row-meta-{id}")))
        }
        Some(RowState::Error) => {
            let ids = untracked(|| mark.with(|m| m.as_ref().map(|m| m.ids.clone()).unwrap_or_default()));
            let again: Vec<u64> = ids.into_iter().filter(|t| xfer::can_retry(*t)).collect();
            if again.is_empty() {
                view()
            } else {
                let n = n.clone();
                view().child(link_btn("Retry", format!("dev-row-retry-{id}")).in_row().on_press(move || again.iter().for_each(|t| xfer::retry(w, &n, *t))))
            }
        }
        _ => idle(),
    }))
}

/// × while copying: cancels as Transfers does (the files already copied stay).
fn cancel_btn(w: Ws, name: &str, mark: Memo<Option<Mark>>, label: &str, id: &str) -> impl IntoElement {
    let n = name.to_string();
    ibtn(Lucide::X, format!("Cancel {label}"), format!("dev-row-cancel-{id}")).no_tip().icon_size(size::ICON).in_row().on_press(move || {
        let ids = mark.with_untracked(|m| m.as_ref().map(|m| m.ids.clone()).unwrap_or_default());
        ids.into_iter().for_each(|t| xfer::cancel(w, &n, t));
    })
}

/// The end of a file's row: × while it is copied, else its ⋯ (`idle`).
pub(super) fn row_end<E: IntoElement + 'static>(w: Ws, name: &str, mark: Memo<Option<Mark>>, id: String, idle: impl Fn() -> E + 'static) -> View {
    let running = computed(move || mark.with(|m| m.as_ref().is_some_and(|m| m.state == RowState::Running)));
    let n = name.to_string();
    view().flex_none().child(dynamic(move || if running.get() { view().child(cancel_btn(w, &n, mark, &id, &id)) } else { view().child(idle()) }))
}

/// The bar along the bottom edge of a row being copied: it takes no room.
pub(super) fn row_bar(mark: Memo<Option<Mark>>, what: String, id: String) -> View {
    let running = computed(move || mark.with(|m| m.as_ref().is_some_and(|m| m.state == RowState::Running)));
    view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).bottom(px(0.0)).pointer_events(PointerEvents::None).child(when(move || running.get(), move || {
        let pct = move || mark.with(|m| m.as_ref().map_or(0, Mark::pct));
        let what = what.clone();
        let label = move || {
            let verb = if mark.with(|m| m.as_ref().is_some_and(|m| m.up)) { "Uploading" } else { "Downloading" };
            SharedString::from(format!("{verb} {what}, {} percent", pct()))
        };
        live_loading_bar(&format!("dev-row-bar-{id}"), pct, BAR_MIN, false, label)
    }))
}

/// The rows of the uploads not listed yet. Kept by their key: a tick of the progress changes the
/// text and the bar only.
pub(super) fn temp_rows(w: Ws, name: &str, marks: Memo<Marks>, heads: Memo<Vec<Head>>, fv: FilesView) -> View {
    let n = name.to_string();
    view().flex_none().child(each(
        move || heads.get(),
        |h: &Head| h.key.clone(),
        move |h: ReadSignal<Head>, _| temp_row(w, &n, marks, h.get_untracked(), fv),
    ))
}

fn temp_row(w: Ws, name: &str, marks: Memo<Marks>, head: Head, fv: FilesView) -> View {
    let key = head.key.clone();
    let mark = computed(move || marks.with(|m| m.temps.iter().find(|t| t.head.key == key).map(|t| t.mark.clone())));
    let Head { name: what, dir, id, .. } = head;
    let shown = if dir { format!("{what}/") } else { what.clone() };
    let mut row = list_row(format!("dev-xrow-{id}"))
        .appearance(RowAppearance::Sidebar)
        .inert()
        .face()
        .relative()
        .child(row_icon(mark, dir, id.clone()))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(mono(shown).flex_shrink(1.0).min_w(px(0.0)).truncate().text_color(theme().foreground))
                .child(files_note(mark, id.clone())),
        );
    // The columns turned on stay empty: its words line up with the other rows'.
    if fv.perm {
        row = row.child(view().w(px(PERM_COL_W)).flex_none());
    }
    if fv.owner {
        row = row.child(view().w(px(OWNER_COL_W)).flex_none());
    }
    // ×: cancels a running one; an ended one leaves the list, as in Transfers.
    let (n, idx, what_x) = (name.to_string(), id.clone(), what.clone());
    let end = {
        let running = computed(move || mark.with(|m| m.as_ref().is_some_and(|m| m.state == RowState::Running)));
        view().flex_none().child(dynamic(move || {
            if running.get() {
                return view().child(cancel_btn(w, &n, mark, &what_x, &idx));
            }
            let n = n.clone();
            view().child(ibtn(Lucide::X, format!("Remove {what_x} from the list"), format!("dev-row-close-{idx}")).no_tip().icon_size(size::ICON).in_row().on_press(move || {
                let ids = mark.with_untracked(|m| m.as_ref().map(|m| m.ids.clone()).unwrap_or_default());
                ids.into_iter().for_each(|t| xfer::close(w, &n, t));
            }))
        }))
    };
    row.child(meta(w, name, mark, id.clone(), 0, || view())).child(end).child(row_bar(mark, what, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(id: u64, remote: &str) -> Transfer {
        Transfer { id, up: true, remote: remote.to_string(), total: 100, ..Transfer::default() }
    }

    fn done(mut t: Transfer) -> Transfer {
        t.finished = true;
        t.fresh = true;
        t.done = t.total;
        t
    }

    fn of(t: Transfer) -> Option<Mark> {
        marks(&[t], "/a/", &HashSet::from(["x"])).rows.remove("x")
    }

    #[test]
    fn a_rows_state_follows_its_transfer() {
        let mut running = up(1, "/a/x");
        running.done = 45;
        let m = of(running.clone()).unwrap();
        assert_eq!((m.state, m.done, m.total, m.pct()), (RowState::Running, 45, 100, 45));
        let mut failed = running.clone();
        failed.finished = true;
        failed.error = Some("no".into());
        assert_eq!(of(failed).unwrap().state, RowState::Error);
        assert_eq!(of(done(running.clone())).unwrap().state, RowState::Done);
        // A while after it ended, and when cancelled, the row is as any other.
        let mut old = done(running.clone());
        old.fresh = false;
        assert_eq!(of(old), None);
        let mut cancelled = running.clone();
        cancelled.finished = true;
        cancelled.cancelled = true;
        assert_eq!(of(cancelled), None);
        // An Edit… and an install are not copies of a row.
        let mut editing = running;
        editing.editing = true;
        assert_eq!(of(editing), None);
    }

    #[test]
    fn a_download_marks_its_source_and_a_folder_counts_its_files() {
        let mut t = up(1, "/a/x/");
        t.up = false;
        t.files = Some((3, 10));
        let m = of(t).unwrap();
        assert_eq!((m.up, m.files), (false, Some((3, 10))));
        // Not listed, a download has no row; another folder's transfer none either.
        let mut gone = up(2, "/a/y");
        gone.up = false;
        assert_eq!(marks(&[gone, up(3, "/a/b/z"), up(4, "/c/z")], "/a/", &HashSet::new()), Marks::default());
    }

    #[test]
    fn up_to_twenty_uploaded_files_get_a_row_each_and_more_get_one() {
        let batch = |n: u64| -> Vec<Transfer> {
            (1..=n).map(|i| Transfer { batch: 1, ..up(i, &format!("/a/f{i}")) }).collect()
        };
        let twenty = marks(&batch(20), "/a/", &HashSet::new());
        assert_eq!(twenty.temps.len(), 20);
        assert_eq!(twenty.temps[0].head.name, "f1");

        let mut many = batch(21);
        many[0] = done(many[0].clone());
        let m = marks(&many, "/a/", &HashSet::from(["f1"]));
        assert!(m.rows.is_empty(), "the one row stands for them all");
        assert_eq!(m.temps.len(), 1);
        assert_eq!(m.temps[0].head.name, "21 files");
        assert_eq!((m.temps[0].mark.files, m.temps[0].mark.done, m.temps[0].mark.total), (Some((1, 21)), 100, 2100));
        assert_eq!(m.temps[0].mark.ids.len(), 21);
    }

    #[test]
    fn a_listed_name_is_marked_in_place_of_a_row_of_its_own() {
        let t = [up(1, "/a/x"), up(2, "/a/dir/")];
        let m = marks(&t, "/a/", &HashSet::from(["x"]));
        assert!(m.rows.contains_key("x"));
        assert_eq!(m.temps.iter().map(|t| (t.head.name.as_str(), t.head.dir)).collect::<Vec<_>>(), [("dir", true)]);
    }
}
