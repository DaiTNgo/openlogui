//! Device Files: the sorted header and the listing.

use crate::devices::EditKind;
use crate::devices::Lines;
use crate::devices::files::RowsState;
use crate::devices::files::cols_menu;
use crate::devices::files::edit_row;
use crate::devices::files::file_row;
use crate::devices::files::is_adb;
use crate::devices::files::logcat_row;
use crate::devices::files::progress;
use crate::devices::lines;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device;
use nsh_base::theme;
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use super::META_COL_W;
use super::NAME_INSET;
use super::super::Rt;
use super::super::files_view::FilesView;
use super::super::files_view::SortKey;
use super::super::picked;

/// The name-taken dialog: the width of a line's label (There, New).
pub(super) const PERM_WHO_W: f32 = 52.0;
/// The header's Columns menu.
pub(super) const COLS_MENU_W: f32 = 180.0;
/// The Filter field in the path row.
pub(super) const FILTER_W: f32 = 160.0;
/// How far the link mark sits out of a symlink's icon.
pub(super) const LINK_NUDGE: f32 = 3.0;

/// Width of the Permissions column: `drwxr-x---`.
pub(super) const PERM_COL_W: f32 = 70.0;
/// Width of the Owner column: `deploy:adm`.
pub(super) const OWNER_COL_W: f32 = 76.0;

/// A header that sorts: its name, and an arrow while it is the column used.
pub(super) fn sort_head(w: Ws, label: &'static str, key: SortKey, width: Option<f32>, id: &'static str) -> View {
    let fv = w.dev.fview;
    let v = fv.get();
    let on = v.key == key;
    let arrow = if !on { "" } else if v.desc { " ↓" } else { " ↑" };
    let mut h = pressable()
        .h(px(size::text_h(size::BTN)))
        .flex_row()
        .items_center()
        .rounded_sm()
        .label(format!("Sort by {label}"))
        .says_selected(move || on)
        .test_id(id)
        .on_press(move || {
            let nv = fv.get_untracked().pressed(key);
            fv.set(nv);
            nv.save();
        })
        .child({
            let t = cap(format!("{label}{arrow}")).flex_1().text_color(if on { theme().fg_2() } else { theme().faint() }); // style-ok: the column that sorts is darker
            if width.is_some() { t.text_right() } else { t }
        });
    h = match width {
        Some(wd) => h.w(px(wd)).flex_none(),
        None => h.flex_1(),
    };
    h
}

/// The columns' titles, over the rows: Name, Size and Modified sort.
fn column_head(w: Ws, cols_open: Signal<bool>) -> View {
    let fv = w.dev.fview.get();
    let mut head = view()
        .h(px(size::text_h(size::BTN)))
        .flex_row()
        .items_center()
        .gap_1p5()
        .pl(px(NAME_INSET))
        .pr_1p5()
        .child(sort_head(w, "Name", SortKey::Name, None, "dev-sort-name"));
    if fv.perm {
        head = head.child(view().w(px(PERM_COL_W)).flex_none().child(cap("Permissions")));
    }
    if fv.owner {
        head = head.child(view().w(px(OWNER_COL_W)).flex_none().child(cap("Owner")));
    }
    // The Columns button stands where a row's ⋯ does: the columns line up.
    head.child(sort_head(w, "Size", SortKey::Size, Some(META_COL_W), "dev-sort-size"))
        .child(sort_head(w, "Modified", SortKey::Modified, Some(META_COL_W), "dev-sort-modified"))
        .child(cols_menu(w, cols_open))
}

/// What the list says in place of rows.
#[derive(Clone, PartialEq)]
enum Instead {
    Nothing,
    Listing,
    Failed(String),
    Empty,
    /// Everything here is hidden: said, so the folder does not look empty.
    OnlyHidden,
    /// No name contains the Filter.
    NoMatch(String),
}

fn says(rt: &Rt, no_rows: bool, hidden: bool) -> Instead {
    match &rt.entries {
        None if rt.edit.is_some() => Instead::Nothing,
        None => Instead::Listing,
        Some(Err(e)) => Instead::Failed(format!("Could not list {}: {e}", rt.dir)),
        Some(Ok(entries)) if entries.is_empty() => Instead::Empty,
        Some(Ok(_)) if !no_rows => Instead::Nothing,
        Some(Ok(_)) => match rt.filter.as_deref().unwrap_or_default().trim() {
            "" if !hidden => Instead::OnlyHidden,
            filter => Instead::NoMatch(filter.to_string()),
        },
    }
}

/// How much of a row counts as the whole of it: rounding does not hide the row at the edge.
const ROW_IN_SIGHT: f32 = 0.99;

/// Scrolls `list` no further than row `at` needs to show. `sight`: the first and last row wholly in sight.
/// False while the list is not there yet.
fn reveal(list: &ElementRef, sight: &Cell<Option<(usize, usize)>>, at: usize) -> bool {
    if list.node().is_none() {
        return false;
    }
    let now = sight.get();
    let rows = now.map_or(0, |(first, last)| last - first);
    // `sight` takes where it will be: a key held down asks again before the list says so.
    match now {
        Some((first, last)) if (first..=last).contains(&at) => {}
        Some((first, _)) if at < first => {
            // The first row comes with what stands over it.
            if at == 0 {
                list.scroll_to_offset(px(0.0), false);
            } else {
                list.scroll_to_index(at as u32, percentage(0.0), px(0.0), false);
            }
            sight.set(Some((at, at + rows)));
        }
        _ => {
            list.scroll_to_index(at as u32, percentage(1.0), px(0.0), false);
            sight.set(Some((at.saturating_sub(rows), at)));
        }
    }
    true
}

/// The list: a header that sorts, then a row per file the Filter keeps (or why there is none).
/// Only the rows near those in sight are made, and a row reads its own state: what moves the cursor,
/// ticks a row or opens a menu draws the rows it touches, no other.
pub(super) fn listing(w: Ws, name: &str, files: Memo<Rt>) -> List {
    let devs = w.dev;
    let cols_open = signal(false);
    let nm = name.to_string();
    let rows: Memo<Lines> = computed(move || {
        let fv = devs.fview.get();
        files.with(|rt| lines(&nm, rt, fv))
    });
    // The columns turned on, without the sort: a sort moves the rows, it makes none again.
    let cols = computed(move || {
        let v = devs.fview.get();
        FilesView { perm: v.perm, owner: v.owner, ..FilesView::default() }
    });
    // What is being copied into or out of the folder shown. Apart from `files`, so a transfer's
    // progress changes the text and the bar of its rows only, and the list is not made again.
    let nm = name.to_string();
    let marks = computed(move || devs.rt_with(&nm, progress::marks_of));
    let temps = computed(move || marks.with(|m| m.temps.iter().map(|t| t.head.clone()).collect::<Vec<_>>()));
    let state = RowsState {
        files,
        picks: computed(move || files.with(|rt| picked(rt).into_iter().collect::<HashSet<String>>())),
        glob: computed(move || files.with(|rt| device::is_glob(&rt.path))),
        marks,
    };

    // ---- Over the rows, scrolling with them: never recycled, so a new name being typed keeps its field.
    let mut top = view().flex_none().child(dynamic(move || column_head(w, cols_open)));
    // The Logcat: the first row of every folder of an ADB Device, before what the folder holds.
    if is_adb(devs, name) {
        let na = name.to_string();
        let listed = computed(move || devs.rt_with(&na, |rt| match &rt.adb.apps {
            Some(Ok(v)) => v.clone(),
            _ => Vec::new(),
        }));
        // Its App field's text is made here, not in the row: the row is made again when the Device changes, the
        // typing stays. The Device's default app lands in the field when connecting has set it.
        let logcat_app = signal(devs.rt_with(name, |rt| rt.adb.app.clone()));
        let nd = name.to_string();
        effect(move || {
            let v = devs.rt_with(&nd, |rt| rt.adb.app.clone());
            if logcat_app.get_untracked() != v {
                logcat_app.set(v);
            }
        });
        // The apps are offered once something is typed: not under the row of every folder.
        let logcat_apps = computed(move || if logcat_app.with(|t| t.trim().is_empty()) { Vec::new() } else { listed.get() });
        let nl = name.to_string();
        top = top.child(dynamic(move || logcat_row(w, &nl, files, logcat_app, logcat_apps)));
    }
    let said = computed(move || {
        let (none, hidden) = (rows.with(|l| l.is_empty()), devs.fview.get().hidden);
        files.with(|rt| says(rt, none, hidden))
    });
    let quiet = |t: String, id: &'static str| view().child(empty_state(t, NoteTone::Hint, id, Vec::new()));
    top = top.child(dynamic(move || match said.get() {
        Instead::Nothing => view(),
        Instead::Listing => view().child(note("Listing…", NoteTone::Hint).mx_3().my_1p5()),
        Instead::Failed(why) => view().child(note(why, NoteTone::Error).mx_3().my_1p5().test_id("dev-list-error")),
        Instead::Empty => view().child(when(move || temps.with(|t| t.is_empty()), || empty_state("This folder is empty.", NoteTone::Hint, "dev-files-empty", Vec::new()))),
        Instead::OnlyHidden => quiet("Only hidden files here. Press the eye in the toolbar to show them.".to_string(), "dev-files-only-hidden"),
        Instead::NoMatch(filter) => quiet(format!("No names contain “{filter}”"), "dev-files-filter-none"),
    }));
    let is_listed = |rt: &Rt| matches!(rt.entries, Some(Ok(_)));
    let new_name = computed(move || files.with(|rt| rt.edit.clone().filter(|e| is_listed(rt) && !matches!(e.kind, EditKind::Rename(_)))));
    let nn = name.to_string();
    top = top.child(dynamic(move || match new_name.get() {
        Some(ed) => untracked(|| edit_row(w, &nn, &ed, matches!(ed.kind, EditKind::NewFolder))),
        None => view(),
    }));
    // Uploads not listed yet: a row each at once, above what the folder holds.
    let has_list = computed(move || files.with(is_listed));
    let nt = name.to_string();
    top = top.child(dynamic(move || {
        let fv = cols.get();
        if has_list.get() { untracked(|| progress::temp_rows(w, &nt, marks, temps, fv)) } else { view() }
    }));

    // ---- The rows.
    let renaming = computed(move || files.with(|rt| rt.edit.clone().filter(|e| matches!(e.kind, EditKind::Rename(_)))));
    let nr = name.to_string();
    let list_ref = element_ref();
    let sight: Rc<Cell<Option<(usize, usize)>>> = Rc::default();
    let seen = sight.clone();
    let list = nsh_core::element::list(move || rows.with(|l| l.len()), move |at| {
        let line = computed(move || {
            let i = at.index();
            rows.with(|l| l.get(i).cloned())
        });
        // The name typed on this row. Not the row's size or time: a new listing or a transfer's progress
        // leaves the field as it is.
        let naming = computed(move || {
            let ed = renaming.get()?;
            line.with(|l| {
                let l = l.as_ref()?;
                matches!(&ed.kind, EditKind::Rename(p) if *p == l.full).then(|| (ed.clone(), l.entry.is_dir))
            })
        });
        let n = nr.clone();
        view().child(dynamic(move || {
            if let Some((ed, folder)) = naming.get() {
                return untracked(|| edit_row(w, &n, &ed, folder));
            }
            let n = n.clone();
            view().child(dynamic(move || {
                let fv = cols.get();
                match line.get() {
                    Some(l) => untracked(|| file_row(w, &n, &l, fv, state)),
                    None => view(),
                }
            }))
        }))
    })
    .key_at(move |i| rows.with(|l| l.get(i).map(|l| l.key.clone())))
    .estimated_item_size(px(size::text_h(size::ROW_H)))
    .header(top)
    .content_padding_bottom(px(sp::SM))
    .viewability(Viewability { item_visible_threshold: Some(percentage(ROW_IN_SIGHT)), ..Viewability::default() })
    .on_viewable_items_change(move |e: &nsh_core::element::ViewableItems| seen.set(e.viewable));

    // ---- The row the keys move: the list scrolls to it when it changes, or once it is listed (the folder left,
    // a file just renamed).
    let cursor = computed(move || files.with(|rt| rt.cursor.clone()));
    let last: RefCell<Option<String>> = RefCell::default();
    let follow = {
        let (list_ref, sight) = (list_ref.clone(), sight.clone());
        Rc::new(move || {
            let now = cursor.get();
            if *last.borrow() == now {
                return;
            }
            let shows = match &now {
                None => true,
                Some(c) => rows.with(|l| l.iter().position(|l| l.key == *c)).is_some_and(|at| reveal(&list_ref, &sight, at)),
            };
            if shows {
                *last.borrow_mut() = now;
            }
        })
    };
    let again = follow.clone();
    effect(move || follow());
    // A name starts to be typed: on its row, or over the rows for a new one.
    let field = computed(move || files.with(|rt| rt.edit.as_ref().map(|e| e.kind.clone())));
    let (at_ref, at_sight) = (list_ref.clone(), sight);
    effect(move || match field.get() {
        Some(EditKind::Rename(p)) => untracked(|| {
            if let Some(at) = rows.with(|l| l.iter().position(|l| l.full == p)) {
                reveal(&at_ref, &at_sight, at);
            }
        }),
        Some(_) => at_ref.scroll_to_offset(px(0.0), false),
        None => {}
    });

    let nh = name.to_string();
    // Only a page's worth of rows is read from the height (`page_rows`): a window drag's frames
    // that keep it write nothing.
    let page = Cell::new(-1.0_f32);
    list.flex_1()
        .min_h(px(0.0))
        .element_ref(&list_ref)
        .on_layout(move |b: &Bounds<Points>| {
            let rows = (b.size.height.0 / size::text_h(size::ROW_H)).floor();
            if page.replace(rows) != rows {
                crate::devices::set_list_height(&nh, b.size.height.0);
            }
            // Laid out for the first time: the cursor may be waiting for it.
            again();
        })
        .test_id("dev-files")
}
