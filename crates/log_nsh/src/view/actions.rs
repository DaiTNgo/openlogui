//! What the Main View does with the window: go to a line, columns, the user's View and the Agent Tabs'.

use crate::view::{TabView, ViewRuns};
use log_core::view_cols::{Cols, ViewCol};
use crate::files::reading::{GoTo, parse_go_to};
use crate::spaces::entry::{TabRef, ViewState, schedule_save};
use nsh_core::prelude::*;
use crate::ws::*;
use super::tab_view::{both_ways, copy, one_way};
use log_core::focus_tab::FTab;
use nsh_core::element::reactive::create_root;

pub fn gt_read(w: Ws) -> (GoTo, Option<(u64, u64)>) {
    let Ws { stats, gt_q, .. } = w;
    let span = stats.with(|s| s.as_ref().and_then(|s| Some((s.first_ms?, s.last_ms?))));
    (parse_go_to(&gt_q.get(), span.map(|(_, last)| last)), span)
}

pub fn gt_target(w: Ws) -> Option<u64> {
    let gt_read = move || gt_read(w);
    match gt_read() {
        (GoTo::At(t), Some((first, last))) if t >= first && t <= last => Some(t),
        _ => None,
    }
}

/// "Hide column" of a Column Header: switches column `key` off in both
/// views (`source`, `level`, `module`, or a Detected Field's key, which
/// is then no longer read), with an Undo. TIMESTAMP and MESSAGE always show.
pub fn hide_column(w: Ws, key: &str) {
    hide_column_in(w, shown_view(w), key);
}

/// The View the window shows: an Agent Tab's, or the user's (what the
/// panels, the Column Headers and the fields act on).
pub fn shown_view(w: Ws) -> TabView {
    view(w, w.shown.get_untracked()).unwrap_or_else(|| user_view(w))
}

/// "Hide column" in View `v` (shown or not): column `key` switched off,
/// its name given back (None: no such column, or one always shown). On
/// screen, with an Undo.
pub fn hide_column_in(w: Ws, v: TabView, key: &str) -> Option<String> {
    let (before, det) = (v.cols.get_untracked(), v.det_cols.get_untracked());
    let mut c = before.clone();
    let fields = v.fmt_fields();
    let listed = Cols::listed(&fields, true);
    let name = match key {
        "time" | "message" => return None,
        k if det.iter().any(|d| d == k) && !fields.iter().any(|f| f == k) => {
            v.det_cols.set(det.iter().filter(|d| *d != k).cloned().collect());
            k.to_string()
        }
        k => match listed.iter().find(|c| c.key() == k) {
            Some(col) => {
                if k == "source" {
                    c.source = false;
                    c.source_own = true;
                } else if c.on(k) {
                    c.flip(k);
                }
                col.name()
            }
            None => return None,
        },
    };
    v.cols.set(c);
    if v.on_screen(w) {
        let at = crate::spaces::show::view_key(w);
        w.did(format!("Hid {name}"), crate::view::Undo::Cols { at, cols: before, det });
    }
    Some(name)
}

/// A column switched on in View `v` (shown or not), as its switch in
/// Columns does: one of the Log Format (or SOURCE) switched off, or a
/// Detected Field the lines hold (`v.columns`). Its name given back
/// (None: no such column).
pub fn show_column_in(_w: Ws, v: TabView, key: &str) -> Option<String> {
    let fields = v.fmt_fields();
    if matches!(key, "time" | "message") {
        return Some(if key == "time" { "TIMESTAMP".into() } else { "MESSAGE".into() });
    }
    if let Some(col) = Cols::listed(&fields, true).into_iter().find(|c| c.key() == key) {
        v.cols.update(|c| {
            if key == "source" {
                c.source = true;
                c.source_own = true;
            } else if !c.on(key) {
                c.flip(key);
            }
        });
        return Some(col.name());
    }
    let detected = log_core::view_cols::is_detected(key) && crate::view::filter_run::columns_now(v).iter().any(|c| c.key == key);
    if !detected {
        return None;
    }
    if !v.det_cols.with_untracked(|d| d.iter().any(|d| d == key)) {
        v.det_cols.update(|d| d.push(key.to_string()));
    }
    Some(key.to_string())
}

/// "Show all" of Columns: every column of the Log Format (and SOURCE)
/// switched off shows again; Detected Fields stay as they are. Undone with ⌘Z.
pub fn show_all_columns(w: Ws) {
    show_all_columns_in(w, shown_view(w));
}

/// "Show all" in View `v` (shown or not): how many columns it showed
/// again. On screen, with an Undo.
pub fn show_all_columns_in(w: Ws, v: TabView) -> usize {
    let (before, det) = (v.cols.get_untracked(), v.det_cols.get_untracked());
    let (fields, merged) = (v.fmt_fields(), v.merged());
    let n = before.hidden(&fields, merged);
    if n == 0 {
        return 0;
    }
    let mut c = before.clone();
    c.show_all(merged);
    v.cols.set(c);
    if v.on_screen(w) {
        let at = crate::spaces::show::view_key(w);
        w.did(format!("Showed {}", crate::kit::plural(n, "column")), crate::view::Undo::Cols { at, cols: before, det });
    }
    n
}

/// The keys of one part of Columns in View `v`, as it lists them: the Log Format's columns (and
/// SOURCE; TIMESTAMP does not move), or (`detected`) the Detected Fields, most lines first.
pub fn column_group(v: TabView, merged: bool, detected: bool) -> Vec<String> {
    let fields = v.fmt_fields();
    let c = v.cols.get_untracked();
    if !detected {
        return c.arranged(&fields, merged).iter().filter(|c| **c != ViewCol::Time).map(|c| c.key().to_string()).collect();
    }
    let keys = v.columns.with_untracked(|cols| detected_keys(cols, &fields));
    let mut keys = keys;
    c.arrange(&mut keys, |k| k.as_str());
    keys
}

/// The Detected Fields of the lines, the one most lines hold first.
pub fn detected_keys(cols: &[log_core::hl_rule::ColInfo], fields: &[String]) -> Vec<String> {
    let mut keys: Vec<(&str, usize)> = cols.iter().filter(|c| log_core::view_cols::is_detected(&c.key) && !fields.contains(&c.key)).map(|c| (c.key.as_str(), c.lines)).collect();
    keys.sort_by(|a, b| b.1.cmp(&a.1));
    keys.into_iter().map(|(k, _)| k.to_string()).collect()
}

/// A column of Columns dragged (or moved by a Command) to place `to` of its part, in View `v`.
/// Its name given back (None: not a column that moves). On screen, with an Undo.
pub fn move_column_in(w: Ws, v: TabView, key: &str, to: usize) -> Option<String> {
    let merged = v.merged();
    let group = [false, true].into_iter().map(|d| column_group(v, merged, d)).find(|g| g.iter().any(|k| k == key))?;
    let (before, det) = (v.cols.get_untracked(), v.det_cols.get_untracked());
    let mut c = before.clone();
    let name = Cols::listed(&v.fmt_fields(), true).into_iter().find(|c| c.key() == key).map_or_else(|| key.to_string(), |c| c.name());
    if c.move_col(&group, key, to) {
        v.cols.set(c);
        if v.on_screen(w) {
            let at = crate::spaces::show::view_key(w);
            w.did(format!("Moved {name}"), crate::view::Undo::Cols { at, cols: before, det });
        }
    }
    Some(name)
}

/// The window's own signals, seen as a View: the user's View (id 0),
/// what the log tab shows. While an Agent Tab shows they mirror its View
/// (see [`TabView`]); the user's view is then kept in its Log Space.
pub fn user_view(w: Ws) -> TabView {
    TabView {
        id: ViewId::USER,
        owner: w.root,
        file: w.sp.file_binding(),
        query: w.search.mirror().query,
        regex: w.search.mirror().regex,
        filter: w.filter.mirror().filter,
        time_from: w.filter.mirror().time_from,
        time_to: w.filter.mirror().time_to,
        filter_columns: w.filter.mirror().shown,
        cols: w.vw.cols,
        det_cols: w.vw.det_cols,
        selected: w.selected,
        focus_tabs: w.fp.mirror().tabs,
        focus_active: w.fp.mirror().active,
        found: w.search.mirror().found,
        search_error: w.search.mirror().error,
        pending: w.search.mirror().pending,
        search_progress: w.search.mirror().progress,
        passing: w.filter.mirror().passing,
        paints: w.filter.mirror().paints,
        columns: w.hl.mirror().columns,
        listed: w.fp.mirror().listed,
        highlights: None,
        runs: ViewRuns { search: w.search.mirror().run, pass: w.filter.mirror().pass_run, paint: w.filter.mirror().paint_run, pass_seq: w.filter.mirror().pass_seq, pass_done: w.filter.mirror().pass_done, paint_done: w.filter.mirror().paint_done, list_seq: w.fp.mirror().seq },
    }
}

/// The View `id`: an Agent Tab's (None: no such tab now), or the user's.
pub fn view(w: Ws, id: ViewId) -> Option<TabView> {
    if id.is_user() {
        return Some(user_view(w));
    }
    w.views.with_untracked(|v| v.iter().find(|v| v.id == id).copied())
}

/// The Agent Tab of `group` on the Log Space `space` (or its file `part`
/// alone): its View id, if the group has one there.
pub fn agent_tab(w: Ws, group: GroupId, space: u64, part: Option<usize>) -> Option<ViewId> {
    w.tabs.with_untracked(|v| v.iter().find(|t| t.group == Some(group) && t.space == space && t.part == part).map(|t| t.view))
}

/// Opens an Agent Tab of `group` on the Log Space `space` (or its file
/// `part` alone), or gives the one the group has there (one per group,
/// as the user has one): its View id. The tab goes after the group's
/// other tabs, after the user's tabs. Nothing shows: its View works in
/// the background, on the Log Space's lines as read; a Log Space not read
/// gets them once it is (the caller reads it). None: no such Log Space.
pub fn open_agent_tab(w: Ws, group: GroupId, space: u64, part: Option<usize>) -> Option<ViewId> {
    if !w.spaces.with_untracked(|v| v.iter().any(|e| e.id == space)) {
        return None;
    }
    if let Some(id) = agent_tab(w, group, space, part) {
        return Some(id);
    }
    let id = ViewId(w.vw.next_view.get_untracked());
    w.vw.next_view.set(id.0 + 1);
    let tab = TabRef { view: id, group: Some(group), ..TabRef::user(space, part) };
    crate::spaces::update_tabs(w, |v| {
        let at = v.iter().rposition(|t| t.group == Some(group)).map_or(v.len(), |i| i + 1);
        v.insert(at, tab);
    });
    let v = TabView::new(w, id, &ViewState::fresh(w));
    // Its Highlight Rules start as the user's Log Space has them.
    crate::highlight::of_view::start_agent_highlights(w, v.highlights, space);
    w.vw.views.update(|vs| vs.push(v));
    Some(id)
}

/// The user's tab that showed before the Agent Tab shown now (its Log
/// Space and part); None while the user's view shows.
pub fn user_key(w: Ws) -> Option<(u64, Option<usize>)> {
    w.user_key.get()
}

/// Shows the Agent Tab of View `id` in the log tab. The user's view is
/// kept in its Log Space, as when another tab of the user's shows; the
/// window's signals take the View's, and mirror it both ways while it
/// shows: the UI draws it, and what the user does there is the View's.
/// The docks, the Bottom View and the Inspector's place stay as they are.
pub fn show_view(w: Ws, id: ViewId) {
    if id.is_user() {
        return;
    }
    crate::spaces::show::note_tab_shown(w);
    let Some(v) = view(w, id) else { return };
    let now = w.shown.get_untracked();
    if now == id {
        w.page.set(None);
        return;
    }
    if now.is_user() {
        let key = crate::spaces::show::view_key(w);
        if let Some((sid, part)) = key {
            let kept = ViewState::capture(w);
            crate::spaces::update_entries(w, |s| {
                if let Some(e) = s.iter_mut().find(|e| e.id == sid) {
                    e.keep_view(part, kept);
                }
            });
        }
        w.user_key.replace(key);
    } else {
        stop_mirror(w);
    }
    // Set first: the window's effects wait from now on (`TabView::mirrored`).
    w.shown.set(id);
    put_on_window(w, v);
    // The Highlights panel lists the Agent Tab's own rules from now on.
    crate::highlight::of_view::sync_window_rules(w);
    start_mirror(w, v);
    w.page.set(None);
    w.marks.clear_selection();
    match v.selected.get_untracked() {
        Some(n) => w.list.scroll_to_index(n as u32, percentage(0.3), px(0.0), false),
        None => w.list.scroll_to_index(0, percentage(0.0), px(0.0), false),
    }
    schedule_save(w);
}

/// The window's signals take what View `v` holds, as `ViewState::apply`
/// puts a kept view back: not the Bottom View, which is the window's.
fn put_on_window(w: Ws, v: TabView) {
    let u = user_view(w);
    let (open, auto_done) = (w.focus_open.get_untracked(), w.bottom.auto_done().get_untracked());
    crate::bottom::restore(w, open, auto_done, || {
        batch(|| {
            let f = v.file.get_untracked();
            crate::spaces::set_stats(w, f.as_ref().map(|s| s.space.stats.clone()));
            crate::spaces::set_shown_name(w, f.as_ref().map(|s| s.space.name.clone()).unwrap_or_default());
            u.file.set(f);
            for (from, to) in [(v.query, u.query), (v.time_from, u.time_from), (v.time_to, u.time_to)] {
                copy(from, to);
            }
            copy(v.regex, u.regex);
            copy(v.filter, u.filter);
            copy(v.filter_columns, u.filter_columns);
            copy(v.cols, u.cols);
            copy(v.det_cols, u.det_cols);
            copy(v.selected, u.selected);
            w.filter.reset_panel();
            crate::focus::tabs::put_tabs(w, v.focus_tabs.get_untracked(), v.focus_active.get_untracked());
            copy(v.found, u.found);
            copy(v.search_error, u.search_error);
            copy(v.pending, u.pending);
            copy(v.search_progress, u.search_progress);
            copy(v.passing, u.passing);
            copy(v.paints, u.paints);
            copy(v.columns, u.columns);
            copy(v.listed, u.listed);
        });
    });
}

/// While View `v` shows: what the user changes goes to it, what it
/// changes and works out shows (the window's own effects wait).
fn start_mirror(w: Ws, v: TabView) {
    let w = w;
    let u = user_view(w);
    let fp = w.fp;
    let (owner, ()) = w.root.run(|| {
        create_root(|| {
            both_ways(v.query, u.query);
            both_ways(v.regex, u.regex);
            both_ways(v.filter, u.filter);
            both_ways(v.time_from, u.time_from);
            both_ways(v.time_to, u.time_to);
            both_ways(v.filter_columns, u.filter_columns);
            both_ways(v.cols, u.cols);
            both_ways(v.det_cols, u.det_cols);
            both_ways(v.selected, u.selected);
            // Its lines as read (a Live batch), and the top bar's counts.
            effect(move || {
                let f = v.file.get();
                untracked(|| {
                    crate::spaces::set_stats(w, f.as_ref().map(|s| s.space.stats.clone()));
                    crate::spaces::set_shown_name(w, f.as_ref().map(|s| s.space.name.clone()).unwrap_or_default());
                    u.file.set(f);
                });
            });
            one_way(v.found, u.found);
            one_way(v.search_error, u.search_error);
            one_way(v.pending, u.pending);
            one_way(v.search_progress, u.search_progress);
            one_way(v.passing, u.passing);
            one_way(v.paints, u.paints);
            one_way(v.columns, u.columns);
            one_way(v.listed, u.listed);
            // The Focus Tabs: the pane's open tab holds its Find in signals of its own.
            effect(move || {
                let at = fp.active().get();
                let mut tabs = fp.tabs().get();
                let (find, find_regex, find_filter) = (fp.find().get(), fp.find_regex().get(), fp.find_filter().get());
                if let Some(t) = tabs.get_mut(at) {
                    *t = FTab { number: t.number, find, find_regex, find_filter };
                }
                untracked(|| {
                    v.focus_tabs.set(tabs);
                    v.focus_active.set(at);
                });
            });
            effect(move || {
                let (tabs, at) = (v.focus_tabs.get(), v.focus_active.get());
                untracked(|| {
                    if crate::focus::tabs::kept_tabs(w) != (tabs.clone(), at) {
                        crate::focus::tabs::put_tabs(w, tabs, at);
                    }
                });
            });
        })
    });
    if let Some(old) = w.mirror.replace(Some(owner)) {
        old.dispose();
    }
}

/// Stops mirroring the Agent Tab shown into the window.
fn stop_mirror(w: Ws) {
    if let Some(o) = w.mirror.replace(None) {
        o.dispose();
    }
}

/// Lets go of the View of an Agent Tab whose tab is gone: its runs stop,
/// its effects go with its owner.
pub(crate) fn drop_view(w: Ws, id: ViewId) {
    let Some(v) = w.views.with_untracked(|v| v.iter().find(|v| v.id == id).copied()) else { return };
    if w.shown.get_untracked() == id {
        stop_mirror(w);
    }
    v.runs.stop();
    w.vw.views.update(|vs| vs.retain(|x| x.id != id));
    v.owner.dispose();
}

pub fn line_count(w: Ws) -> usize {
    w.file.with(|f| f.as_ref().map_or(0, |f| f.space.len()))
}

pub fn merged(w: Ws) -> bool {
    w.file.with(|f| f.as_ref().is_some_and(|f| f.space.is_merged()))
}

/// The fields of the Log Format the shown Log Space reads with, in its
/// order (Auto-detect's when none shows).
pub fn fmt_fields(w: Ws) -> Vec<String> {
    w.file.with(|f| f.as_ref().map(|f| f.space.reading.fields.clone())).unwrap_or_else(|| crate::formats::fields_of(None))
}

/// The columns both views draw, in order (MESSAGE after them).
pub fn view_cols(w: Ws) -> Vec<ViewCol> {
    let fields = fmt_fields(w);
    let merged = merged(w);
    w.vw.det_cols.with(|det| w.vw.cols.with(|c| c.layout(&fields, merged, det)))
}

/// Whether a Filter condition or Highlight Rule on column `key` matches
/// nothing: the Log Format the shown Log Space reads with has no such
/// column, nor do its lines (ADR-0022). It shows dimmed, and is kept.
pub fn column_gone(w: Ws, key: &str) -> bool {
    if w.file.with(|f| f.is_none()) || key == "source" || key == log_core::highlight::MESSAGE_COLUMN {
        return false;
    }
    let field = match key {
        "time" => "timestamp",
        k => k,
    };
    !fmt_fields(w).iter().any(|f| f == field) && !w.hl.columns().with(|c| c.iter().any(|c| c.key == key))
}

/// How many columns of the format (and SOURCE) are switched off.
pub fn cols_hidden(w: Ws) -> usize {
    let fields = fmt_fields(w);
    let merged = merged(w);
    w.vw.cols.with(|c| c.hidden(&fields, merged))
}
