//! Work done in the Preview Tab keeps the tab (ADR-0056). A Device's: a field changed, or a connection; a
//! Command's: anything typed, chosen or run. A log's: one Effect looks at what the user can
//! change in it (Filter, Search, Focus Tabs, columns, Bookmarks, the Log Space itself), so a new feature
//! need not say so. Scrolling, selecting, copying and opening a dock change none of it.

use crate::commands::TabWork;
use crate::spaces::entry::SpaceEntry;
use crate::ws::*;
use log_core::filter::FilterState;
use log_core::view_cols::Cols;
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::time::Duration;

/// What the user can change in the view shown.
#[derive(Clone, PartialEq)]
struct ViewWork {
    filter: FilterState,
    time: (String, String),
    search: (String, bool),
    /// Each Focus Tab's Find.
    finds: Vec<String>,
    cols: Cols,
    det_cols: Vec<String>,
}

/// The Preview Tab as it is now.
struct Work {
    tab: (u64, Option<usize>),
    entry: SpaceEntry,
    /// None: another tab shows.
    view: Option<ViewWork>,
    /// Its Bookmarks: the note, the list and how many lines; and how many Markers.
    bookmarks: Vec<(String, u32, usize)>,
    markers: usize,
}

impl Work {
    /// Tracked.
    fn now(w: Ws, id: u64, part: Option<usize>) -> Option<Self> {
        let entry = w.spaces.with(|v| v.iter().find(|e| e.id == id).map(SpaceEntry::for_work))?;
        let shown = w.shown.get().is_user() && w.shown_key.get() == Some((id, part));
        let (bookmarks, markers) = w.marks.kept().with(|k| {
            let of_it = |key: u64| key >> 16 == id;
            (
                k.bookmarks.iter().filter(|b| of_it(b.space)).map(|b| (b.note.clone(), b.list, b.rows.len() + b.gone.len())).collect(),
                k.markers.iter().filter(|m| of_it(m.space)).map(|m| m.marks.len()).sum(),
            )
        });
        let view = shown.then(|| ViewWork {
            filter: w.filter.filter().get(),
            time: (w.filter.time_from().get(), w.filter.time_to().get()),
            search: (w.search.query().get(), w.search.regex().get()),
            finds: crate::focus::tabs::finds(w),
            cols: w.vw.cols().get(),
            det_cols: w.vw.det_cols().get(),
        });
        Some(Work { tab: (id, part), entry, view, bookmarks, markers })
    }

    /// Whether the two are of the same tab in the same state (shown or not, read or not): only then a difference is work.
    fn comparable(&self, o: &Self) -> bool {
        self.tab == o.tab && self.view.is_some() == o.view.is_some() && self.entry.loaded.is_some() == o.entry.loaded.is_some()
    }

    fn same(&self, o: &Self) -> bool {
        self.view == o.view && self.bookmarks == o.bookmarks && self.markers == o.markers && self.entry.same_saved(&o.entry)
    }
}

/// The Preview Tab as last looked at.
struct Seen {
    work: Work,
    /// Just shown, read or left, in this round: its kept view, columns and Bookmarks are being put back,
    /// which is not work. The next round takes it as it is then.
    settling: Option<u64>,
}

/// Called once, at the window's start.
pub fn install(w: Ws) {
    logs(w);
    pages(w);
}

/// The Preview Tab of a Device or a Command.
fn pages(w: Ws) {
    let was: RefCell<Option<(Page, TabWork)>> = RefCell::new(None);
    effect(move || {
        let page = match w.preview.tab().get() {
            Some(StripTab::Page(p)) => p,
            _ => {
                was.replace(None);
                return untracked(|| hold_preview(w, false));
            }
        };
        let (worked, held) = match &page {
            Page::Device(n) => crate::devices::tab_work(w, n),
            Page::Command(n) => {
                let now = TabWork::now(w, n);
                let before = was.replace(now.clone().map(|x| (page.clone(), x))).filter(|(p, _)| *p == page).map(|(_, x)| x);
                (now.is_some_and(|x| x.worked(before.as_ref())), false)
            }
            _ => (false, false),
        };
        untracked(|| {
            hold_preview(w, held);
            if worked {
                keep_tab(w, &StripTab::Page(page));
            }
        });
    });
}

fn logs(w: Ws) {
    let seen: RefCell<Option<Seen>> = RefCell::new(None);
    let round = signal(0u64);
    effect(move || {
        let n = round.get();
        let now = match w.preview.tab().get() {
            Some(StripTab::Log(id, part)) => Work::now(w, id, part),
            _ => None,
        };
        let before = seen.replace(None);
        let Some(work) = now else { return };
        let settling = match before {
            Some(b) if b.work.comparable(&work) => match b.settling {
                Some(from) => (from == n).then_some(n),
                None if b.work.same(&work) => None,
                None => {
                    let (id, part) = work.tab;
                    untracked(|| keep_tab(w, &StripTab::Log(id, part)));
                    return;
                }
            },
            _ => {
                w.root.run(|| set_timeout(Duration::ZERO, move || round.update(|r| *r += 1)));
                Some(n)
            }
        };
        seen.replace(Some(Seen { work, settling }));
    });
}
