//! Which Log Space shows: activate, tabs, the loaded Log Spaces, pages.

use crate::spaces::{SharedSpace};
use nsh_icon_lucide::Lucide;
use crate::files::reading::{GoTo, Stats, parse_go_to};
use crate::files::paths::{self as picker, Entry, Recent};
use crate::spaces::entry::{CompareSpec, SourceSpec, SpaceEntry, SpaceKind, TabRef, ViewState, schedule_save};
use crate::spaces::timeline::{Space, numbered};
use nsh_core::prelude::*;
use crate::ws::*;
use crate::kit::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

impl Ws {
    /// Shows `sp` (None: nothing) in the log tab, in the user's tab of it.
    /// The view of what showed is kept in its Log Space (or File View), and
    /// the view `sp` kept is put back. `sp` gets a tab of the user's if its
    /// Log Space has none (an Agent Tab on it does not count): the user's tab
    /// of its Log Space now shows it. From an Agent Tab, the user's view was
    /// kept when that tab showed (`show_view`): it is only put back.
    pub fn activate(self, sp: Option<SharedSpace>) {
        self.note_tab_shown();
        let Ws { file, stats, shown_name, selected, list, .. } = self;
        let scroll_to_top = batch(|| {
            let from_agent = !self.shown.get_untracked().is_user();
            if from_agent {
                self.leave_view();
            }
            let leaving = if from_agent { None } else { self.view_key() };
            let arriving = sp.as_ref().map(|s| (s.id, s.part));
            if from_agent || leaving != arriving {
                if let Some((id, part)) = leaving {
                    let kept = ViewState::capture(self);
                    self.spaces.update(|v| {
                        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
                            e.keep_view(part, kept);
                        }
                    });
                }
                let next = match arriving {
                    Some((id, part)) => self.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.view_of(part))),
                    None => None,
                };
                next.unwrap_or_else(|| ViewState::fresh(self)).apply(self);
            }
            // A Log Space and each of its File Views have tabs of their own; a
            // new File View's tab goes after the tabs of its Log Space, a new
            // Log Space's after the user's tabs (the Agent Groups' come last).
            if let Some((id, part)) = arriving {
                let mut tabs = self.tabs.get_untracked();
                if !tabs.iter().any(|t| t.is_user() && t.space == id && t.part == part) {
                    let at = match tabs.iter().rposition(|t| t.is_user() && t.space == id) {
                        Some(i) => i + 1,
                        None => tabs.iter().position(|t| !t.is_user()).unwrap_or(tabs.len()),
                    };
                    tabs.insert(at, TabRef::user(id, part));
                    self.tabs.set(tabs);
                }
            }
            stats.set(sp.as_ref().map(|s| s.space.stats.clone()));
            shown_name.set(sp.as_ref().map(|s| s.space.name.clone()).unwrap_or_default());
            file.set(sp);
            self.page.set(None);
            selected.set(None);
            self.marks.lines.set(Vec::new());
            self.marks.text_sel.set(None);
            true
        });
        if scroll_to_top {
            list.scroll_to_index(0, percentage(0.0), px(0.0), false);
            schedule_save(self);
        }
    }

    /// The Log Spaces read now, merged, in sidebar order.
    pub fn loaded(self) -> Vec<SharedSpace> {
        self.spaces.with(|v| v.iter().filter_map(|e| Some(SharedSpace { id: e.id, space: e.loaded.clone()?, part: None })).collect())
    }

    /// The Log Space `id`, merged, if it is read now.
    pub fn loaded_space(self, id: u64) -> Option<SharedSpace> {
        self.spaces.with(|v| v.iter().find(|e| e.id == id).and_then(|e| Some(SharedSpace { id, space: e.loaded.clone()?, part: None })))
    }

    pub fn loaded_space_untracked(self, id: u64) -> Option<SharedSpace> {
        untracked(|| self.loaded_space(id))
    }

    /// The name of the Log Space `id`.
    pub fn name_of(self, id: u64) -> Option<String> {
        self.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| e.name.clone()))
    }

    /// The names of every Log Space (a new one is numbered past them).
    pub fn names_taken(self) -> Vec<String> {
        self.spaces.with_untracked(|v| v.iter().map(|e| e.name.clone()).collect())
    }

    /// Puts `space` as the lines of the Log Space `id` (made, of `kind`, if
    /// there is none): it was read, read again, or a Live one grew.
    pub fn put_loaded(self, id: u64, kind: SpaceKind, space: Arc<Space>) {
        let mut v = self.spaces.get_untracked();
        // The Scope a Log Space starts on, when this reading gives it one (the ★ Saved Scope of its format).
        let mut started: Option<crate::filter::scope::Started> = None;
        match v.iter_mut().find(|e| e.id == id) {
            Some(e) => {
                let before = e.scope.clone();
                e.read_from(&space);
                // Highlights: a Log Space read for the first time starts on the ★ of its format; one read again whose format changed follows the ★ of the new one.
                crate::highlight::panel::reading_changed(e, &space);
                if e.scope != before {
                    started = Some(crate::filter::scope::Started { live: e.kind == SpaceKind::Live, scope: e.scope.clone() });
                }
            }
            None => {
                let mut e = SpaceEntry::new(id, space.name.clone(), kind, ViewState::for_new(self));
                e.read_from(&space);
                // A copy made by Copy as one file keeps the order it was copied in (row-order).
                if kind == SpaceKind::Static && space.files.iter().any(|f| f.has_row_sources()) {
                    e.row_order = Some(log_core::row_order::RowOrder::File);
                }
                crate::highlight::panel::start_highlights(&mut e, &space);
                e.scope = log_core::scope::starting(&crate::highlight::panel::key_of_space(&space));
                if e.scope.is_applied() {
                    started = Some(crate::filter::scope::Started { live: kind == SpaceKind::Live, scope: e.scope.clone() });
                }
                v.push(e);
            }
        }
        self.spaces.set(v);
        if let Some(s) = started {
            crate::filter::scope::started(self, id, s);
        }
    }

    /// The key of the view the log tab shows: its Log Space's id and the
    /// file of a File View (None: nothing shows). Not tracked.
    pub fn view_key(self) -> Option<(u64, Option<usize>)> {
        self.file.with_untracked(|f| f.as_ref().map(|f| (f.id, f.part)))
    }

    /// `view_key`, tracked: an effect or a view using it runs again when it changes
    /// (not for a Live batch: the memo `Ws::shown_key` stays equal).
    pub fn view_key_tracked(self) -> Option<(u64, Option<usize>)> {
        self.shown_key.get()
    }

    /// The tab the log tab shows (whether or not a page covers it): the
    /// user's tab of the view shown, or the Agent Tab whose View shows.
    pub fn shown_tab(self) -> Option<usize> {
        untracked(|| self.shown_tab_tracked())
    }

    /// [`Ws::shown_tab`], tracked: a view using it is drawn again when it
    /// changes. An Agent Tab shows by its View (its Log Space read or not yet).
    pub fn shown_tab_tracked(self) -> Option<usize> {
        let view = self.shown.get();
        if !view.is_user() {
            return self.tabs.with(|v| v.iter().position(|t| !t.is_user() && t.view == view));
        }
        let (id, part) = self.view_key_tracked()?;
        self.tabs.with(|v| v.iter().position(|t| t.is_user() && t.space == id && t.part == part))
    }

    /// Shows tab `i`: its Log Space or File View, read first if it is not;
    /// an Agent Tab, its View.
    /// The user showed a tab: the tab strip brings the shown tab into sight.
    pub fn note_tab_shown(self) {
        self.tab_reveal.update(|n| *n += 1);
    }

    pub fn activate_tab(self, i: usize) {
        let Some(t) = self.tabs.with_untracked(|v| v.get(i).copied()) else { return };
        crate::diagnostics::activity::record("switch-tab", format!("tab {} of {}", i + 1, self.tabs.with_untracked(|v| v.len())));
        if !t.is_user() {
            self.show_view(t.view);
            return;
        }
        self.open_entry(t.space, t.part);
    }

    /// Shows the right dock at panel `p` (a Log Space's tab, where the panels are).
    pub fn show_panel(self, p: Panel) {
        self.page.set(None);
        self.panel.set(p);
        self.side.set(true);
    }

    /// Opens `p` in its own tab (or shows its tab, if it is open).
    pub fn show_page(self, p: Page) {
        let mut v = self.pages.get();
        if !v.contains(&p) {
            v.push(p.clone());
            self.pages.set(v);
        }
        self.page.set(Some(p.clone()));
        // A Compare tab put back from the last run reads its Log Spaces now.
        if let Page::Compare(id) = p {
            crate::compare::shown(self, id);
        }
    }

    /// Closes the tab of `p`; if it showed, the Log Space shows again. A
    /// Device's tab disconnects it.
    pub fn close_page(self, p: &Page) {
        // A Log Format with changes not saved asks first.
        if crate::formats::editor::ask_before_close(self, p) {
            return;
        }
        // A Device with files edited whose changes are not uploaded asks first.
        if let Page::Device(n) = p {
            if crate::devices::edit::ask_before_close(self, n) {
                return;
            }
        }
        let mut v = self.pages.get();
        v.retain(|x| x != p);
        self.pages.set(v);
        if self.page.with(|s| s.as_ref() == Some(p)) {
            self.page.set(None);
        }
        // Closing a Device's tab is how it disconnects.
        if let Page::Device(n) = p {
            crate::devices::tab_closed(self, n);
        }
        // A Commands tab lets go of the Devices it connected to run its command.
        if let Page::Command(n) = p {
            crate::commands::run::closed(self, n);
        }
        if let Page::Compare(id) = p {
            crate::compare::closed(self, *id);
        }
    }

    pub fn space_name(self) -> String {
        let Ws { shown_name, .. } = self;
        let n = shown_name.get();
        if n.is_empty() { "No Log Space".to_string() } else { n }
    }
}
