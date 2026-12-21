//! The Open picker's actions on the window (⌘O).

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
    pub fn open_picker(self) {
        let pk = self.pk;
        pk.q.set(String::new());
        pk.ticked.set(Vec::new());
        pk.into.set(None);
        self.open_menu.set(false);
        pk.names.reset();
        pk.opt.reset();
        self.live.pk.reset();
        pk.open.set(true);
    }

    /// Add files… (the menu of a Static Log Space's row): Open Files with the
    /// Log Space `id` already picked as where the files go (it can still be changed).
    pub fn open_picker_into(self, id: u64) {
        self.open_picker();
        self.pk.into.set(Some(id));
    }

    pub fn close_picker(self) {
        self.pk.open.set(false);
        self.pk.opt.pop.set(None);
    }

    /// A path on this Mac lists its folder; anything else (a server) waits for the Devices dock.
    pub fn pk_local(self) -> bool {
        picker::is_local(self.pk.q.get().trim())
    }

    pub fn pk_listing(self) -> Result<(PathBuf, String, Vec<Entry>), String> {
        let (dir, pat) = picker::split_query(self.pk.q.get().trim());
        picker::list(&dir, &pat).map(|v| (dir, pat, v)).map_err(|e| e.to_string())
    }

    pub fn pk_targets(self) -> Vec<PathBuf> {
        let ticked = self.pk.ticked.get();
        if !ticked.is_empty() {
            return ticked;
        }
        let q = self.pk.q.get();
        let q = q.trim();
        if !picker::is_local(q) {
            return Vec::new();
        }
        let p = picker::expand(q);
        if p.is_file() {
            return vec![p];
        }
        // Following, a file that is not there yet is taken when the folder is: the
        // source waits for it ("Waiting for <path>"), as for a log that is deleted
        // and made again.
        if self.pk.opt.follow_local.get() && p.is_absolute() && !q.ends_with('/') && !picker::is_glob(&p.to_string_lossy()) && !p.exists() && p.parent().is_some_and(|d| d.is_dir()) {
            return vec![p];
        }
        let (dir, pat) = picker::split_query(q);
        if !picker::is_glob(&pat) {
            return Vec::new();
        }
        picker::list(&dir, &pat).map(|v| v.into_iter().filter(|e| !e.is_dir).map(|e| e.path).collect()).unwrap_or_default()
    }

    pub fn pk_go(self) {
        // A Device typed: Follow (or Copy whole).
        if !self.pk.q.get().trim().is_empty() && !self.pk_local() {
            crate::live::picker::go(self);
            return;
        }
        crate::files::picker::go_local(self);
    }

    /// "Browse this Mac…": the system's open dialog. The files picked follow the
    /// picker's Open / Follow switch as it was when pressed: Follow follows them
    /// (into the Live Log Space picked, or a new one), Open opens them as they are.
    pub fn browse_mac(self) {
        let Ws { root, .. } = self;
        let follow = self.pk.opt.follow_local.get_untracked();
        let into = crate::files::picker::follow_dest(self).filter(|_| follow);
        let close_picker = move || self.close_picker();
        close_picker();
        root.run(|| spawn(async move {
            let dialog = nsh_core::file_dialog::OpenDialog::files().multiple(true).title(if follow { "Follow log files" } else { "Open log files" }).button_label(if follow { "Follow" } else { "Open" });
            if let Ok(Some(paths)) = nsh_core::element::pick_paths(dialog).await {
                crate::files::picker::browsed(self, paths, follow, into);
            }
        }));
    }
}
