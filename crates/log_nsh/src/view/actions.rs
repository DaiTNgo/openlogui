//! What the Main View does with the window: go to a line, columns, the user's View and the Agent Tabs'.

use crate::view::{TabView, ViewRuns};
use log_core::view_cols::{Cols, ViewCol};
use nsh_icon_lucide::Lucide;
use crate::files::reading::{GoTo, Stats, parse_go_to};
use crate::files::paths::{self as picker, Entry, Recent};
use crate::spaces::entry::{CompareSpec, SourceSpec, SpaceEntry, SpaceKind, TabRef, ViewState, schedule_save};
use crate::spaces::timeline::{Space, numbered};
use nsh_core::prelude::*;
use crate::ws::*;
use crate::kit::*;
use super::tab_view::{both_ways, copy, one_way};
use crate::filter::compute::{ColInfo, Latest, Paints, Passing};
use crate::focus::tabs::Listed;
use log_core::focus_tab::FTab;
use log_core::search::{Bad, Matches};
use log_core::filter::FilterState;
use nsh_core::element::reactive::create_root;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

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

pub fn show_line(w: Ws, n: usize) {
    let Ws { selected, list, .. } = w;
    selected.set(Some(n));
    list.scroll_to_index(n as u32, percentage(0.3), px(0.0), false);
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
pub fn show_column_in(w: Ws, v: TabView, key: &str) -> Option<String> {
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
    let detected = log_core::view_cols::is_detected(key) && v.columns.with_untracked(|c| c.iter().any(|c| c.key == key));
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

/// The window's own signals, seen as a View: the user's View (id 0),
/// what the log tab shows. While an Agent Tab shows they mirror its View
/// (see [`TabView`]); the user's view is then kept in its Log Space.
pub fn user_view(w: Ws) -> TabView {
    TabView {
        id: ViewId::USER,
        owner: w.root,
        file: w.file,
        query: w.query,
        regex: w.regex,
        filter: w.fh.filter,
        time_from: w.time_from,
        time_to: w.time_to,
        filter_columns: w.fh.shown,
        cols: w.cols,
        det_cols: w.det_cols,
        selected: w.selected,
        focus_tabs: w.fp.tabs,
        focus_active: w.fp.active,
        found: w.search.found,
        search_error: w.search.error,
        pending: w.search.pending,
        search_progress: w.search.progress,
        passing: w.fh.passing,
        paints: w.fh.paints,
        columns: w.fh.columns,
        listed: w.fp.listed,
        highlights: None,
        runs: ViewRuns { search: w.search.run, pass: w.fh.pass_run, paint: w.fh.paint_run, pass_seq: w.fh.pass_seq, list_seq: w.fp.seq },
    }
}

/// The View `id`: an Agent Tab's (None: no such tab now), or the user's.
pub fn view(w: Ws, id: ViewId) -> Option<TabView> {
    if id.is_user() {
        return Some(user_view(w));
    }
    w.views.with_untracked(|v| v.iter().find(|v| v.id == id).copied())
}

/// The View tab `i` shows now, if it has one: an Agent Tab's own, or the
/// user's View for the user's tab that shows (another tab of the user
/// has only the view its Log Space keeps, `SpaceEntry::view_of`).
// For the MCP tools' `target` (agent-group-mcp tasks 4, 7).
pub fn tab_view(w: Ws, i: usize) -> Option<TabView> {
    let t = w.tabs.with_untracked(|v| v.get(i).copied())?;
    if t.is_user() {
        return (crate::spaces::show::shown_tab(w) == Some(i)).then(|| user_view(w));
    }
    view(w, t.view)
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
    let id = ViewId(w.next_view.get_untracked());
    w.next_view.set(id.0 + 1);
    let tab = TabRef { view: id, group: Some(group), ..TabRef::user(space, part) };
    w.tabs.update(|v| {
        let at = v.iter().rposition(|t| t.group == Some(group)).map_or(v.len(), |i| i + 1);
        v.insert(at, tab);
    });
    let v = TabView::new(w, id, &ViewState::fresh(w));
    // Its Highlight Rules start as the user's Log Space has them.
    crate::view::agent_groups::start_agent_highlights(w, v, space);
    w.views.update(|vs| vs.push(v));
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
            w.spaces.update(|s| {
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
    crate::view::agent_groups::sync_window_rules(w);
    start_mirror(w, v);
    w.page.set(None);
    w.marks.lines.set(Vec::new());
    w.marks.text_sel.set(None);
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
    let (open, auto_done) = (w.focus_open.get_untracked(), w.bottom.auto_done.get_untracked());
    crate::bottom::restore(w, open, auto_done, || {
        batch(|| {
            let f = v.file.get_untracked();
            w.stats.set(f.as_ref().map(|s| s.space.stats.clone()));
            w.shown_name.set(f.as_ref().map(|s| s.space.name.clone()).unwrap_or_default());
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
            w.fh.open.set(Vec::new());
            w.fh.find.set(Vec::new());
            w.fh.adding.set(false);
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
                    w.stats.set(f.as_ref().map(|s| s.space.stats.clone()));
                    w.shown_name.set(f.as_ref().map(|s| s.space.name.clone()).unwrap_or_default());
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
                let at = fp.active.get();
                let mut tabs = fp.tabs.get();
                let (find, find_regex, find_filter) = (fp.find.get(), fp.find_regex.get(), fp.find_filter.get());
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

/// Back from an Agent Tab to the user's view: the mirror stops, and the
/// window's effects work for the user's view again once it is put back
/// (`activate`); what the Agent Tab had found goes meanwhile.
pub(crate) fn leave_view(w: Ws) {
    stop_mirror(w);
    w.shown.set(ViewId::USER);
    w.user_key.replace(None);
    w.search.found.set(Matches::default());
    w.search.error.set(None);
    w.search.pending.set(false);
    w.search.progress.set(None);
    w.fh.passing.set(None);
}

/// Lets go of the View of an Agent Tab whose tab is gone: its runs stop,
/// its effects go with its owner.
pub(crate) fn drop_view(w: Ws, id: ViewId) {
    let Some(v) = w.views.with_untracked(|v| v.iter().find(|v| v.id == id).copied()) else { return };
    if w.shown.get_untracked() == id {
        stop_mirror(w);
    }
    v.runs.stop();
    w.views.update(|vs| vs.retain(|x| x.id != id));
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
    w.det_cols.with(|det| w.cols.with(|c| c.layout(&fields, merged, det)))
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
    !fmt_fields(w).iter().any(|f| f == field) && !w.fh.columns.with(|c| c.iter().any(|c| c.key == key))
}

/// How many columns of the format (and SOURCE) are switched off.
pub fn cols_hidden(w: Ws) -> usize {
    let fields = fmt_fields(w);
    let merged = merged(w);
    w.cols.with(|c| c.hidden(&fields, merged))
}
