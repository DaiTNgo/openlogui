//! The changes to the Highlight Rules of the tab shown (New rule, ×, drag, recolor, edit in place), each one Undo step,
//! and the Theme keeping New rule's color among the Theme's swatches. They are [`Highlights`]' fns that need the window.

use crate::highlight::Highlights;
use crate::highlight::paint::{ColInfo, Rule, RuleKind, parse_rule, rule_colors, rule_colors_for, tone};
use crate::ws::Ws;
use log_core::hl_template::SpaceHighlights;
use log_core::hl_template_store::{self as templates, HighlightTemplateStore};
use log_core::palette::{HighlightColor, Tone};
use nsh_core::prelude::*;

impl Highlights {
    /// Keeps New rule's color among the Theme's swatches, and works the
    /// window's View's Filter columns, passing rows and paints out
    /// (`view::filter_run::start_view`, started by the root component). Called once, by the root component.
    pub fn start(self, w: Ws) {
        let fh = self;
        effect(move || {
            // A Theme (`set_tokens`) or a light/dark flip runs it again.
            crate::kit::tokens::track();
            let now = rule_colors();
            let cur = fh.new_color.get_untracked();
            if !now.contains(&cur) {
                let other = rule_colors_for(match tone() {
                    Tone::Light => Tone::Dark,
                    Tone::Dark => Tone::Light,
                });
                let at = other.iter().position(|&c| c == cur).unwrap_or(0);
                fh.new_color.set(now[at]);
            }
        });
        listen_to_templates(w);
    }

    /// Adds the rule typed in New rule; says why when it cannot.
    pub fn add_rule(self, w: Ws, put: crate::highlight::of_view::Put) {
        let cols = self.columns.get_untracked();
        match self.push_rule(w, put, &self.new_text.get_untracked(), None, &cols) {
            Ok(_) => {
                self.new_text.set(String::new());
                self.new_err.set(String::new());
                self.new_open.set(false);
            }
            Err(e) => self.new_err.set(e),
        }
    }

    /// Adds the rule `typed` (as New rule reads it, against the Filter
    /// columns `cols` of the View it is made in) at the end of the list of
    /// the tab shown, in `color` (None: New rule's color, and the next rule
    /// gets the next one), with an Undo. Its id (unique app-wide), or why it
    /// cannot be read.
    pub fn push_rule(self, w: Ws, put: crate::highlight::of_view::Put, typed: &str, color: Option<u32>, cols: &[ColInfo]) -> Result<u64, String> {
        if crate::highlight::of_view::highlights_of(w, w.shown.get_untracked()).is_none() {
            return Err("No Log Space shows, so there is no list to add the rule to".to_string());
        }
        let chosen = color.unwrap_or_else(|| self.new_color.get_untracked());
        // Outside the library's lock (`change_hl` holds it): the counter is the library's.
        // Read first, so a condition that does not read uses up no id.
        parse_rule(1, typed, chosen, cols)?;
        let id = templates::next_rule_id();
        let r = parse_rule(id, typed, chosen, cols)?;
        self.change_rules(w, put, "Added the Highlight Rule", |v| v.push(r));
        if color.is_none() {
            // The next rule gets the next color.
            let colors = rule_colors();
            let at = colors.iter().position(|c| *c == chosen).unwrap_or(0);
            self.new_color.set(colors[(at + 1) % colors.len()]);
        }
        Ok(id)
    }

    /// Pins rule `id` to the overview ruler in the tab shown, or lets it go. The
    /// pin is the Log Space's, like the switch: the list never leaves its Template
    /// for it and it has no Undo. A fourth pin is refused with a note.
    pub fn pin_rule(self, w: Ws, put: crate::highlight::of_view::Put, id: u64) {
        let view = w.shown.get_untracked();
        let Some(mut h) = crate::highlight::of_view::highlights_of(w, view) else { return };
        let pin = !h.is_pinned(id);
        match h.set_pinned(id, pin) {
            Ok(false) => {}
            Ok(true) => {
                let _ = crate::highlight::of_view::set_highlights_of(w, put, view, h);
            }
            Err(full) => w.say(full.message()),
        }
    }

    /// Switches rule `id` on or off in the tab shown. The switch is the Log
    /// Space's: the list never leaves its Template for it, and it has no Undo.
    pub fn flip_rule(self, w: Ws, put: crate::highlight::of_view::Put, id: u64) {
        let view = w.shown.get_untracked();
        let Some(mut h) = crate::highlight::of_view::highlights_of(w, view) else { return };
        h.flip(id);
        let _ = crate::highlight::of_view::set_highlights_of(w, put, view, h);
    }

    /// Changes the rules of the tab shown with `f` (as the panel sees them),
    /// through [`SpaceHighlights::edit`]: a list that follows a Template is
    /// copied first and leaves it (●). One Undo step of that tab.
    pub fn change_rules(self, w: Ws, put: crate::highlight::of_view::Put, toast: &str, f: impl FnOnce(&mut Vec<Rule>)) {
        self.change_hl(w, put, toast, |s, h| h.edit(s, tone(), f));
    }

    /// Changes the Highlight state of the tab shown with `f` (which says
    /// whether it changed anything), with an Undo step that puts it back as
    /// it was. Whether it changed.
    pub fn change_hl(self, w: Ws, put: crate::highlight::of_view::Put, toast: &str, f: impl FnOnce(&HighlightTemplateStore, &mut SpaceHighlights) -> bool) -> bool {
        let view = w.shown.get_untracked();
        let Some(before) = crate::highlight::of_view::highlights_of(w, view) else { return false };
        let mut h = before.clone();
        if !templates::with(|s| f(s, &mut h)) || h == before {
            return false;
        }
        let space = crate::highlight::of_view::user_space(w).unwrap_or(0);
        if crate::highlight::of_view::set_highlights_of(w, put, view, h).is_err() {
            return false;
        }
        self.paste_note.set(String::new());
        w.did(toast.to_string(), crate::highlight::Undo::ViewHighlights { view, space, before: Box::new(before) });
        true
    }

    /// Removes a rule (the ×), with an Undo.
    pub fn remove_rule(self, w: Ws, put: crate::highlight::of_view::Put, id: u64) {
        if self.editing.get_untracked() == Some(id) {
            self.editing.set(None);
        }
        if self.recolor.get_untracked() == Some(id) {
            self.recolor.set(None);
        }
        self.change_rules(w, put, "Removed the Highlight Rule", |v| v.retain(|r| r.id != id));
    }

    /// Puts rule `id` at place `to` of the list (the rule on top wins), with an Undo.
    pub fn move_rule(self, w: Ws, put: crate::highlight::of_view::Put, id: u64, to: usize) {
        self.change_rules(w, put, "Moved the Highlight Rule", |v| {
            if let Some(from) = v.iter().position(|r| r.id == id) {
                let r = v.remove(from);
                v.insert(to.min(v.len()), r);
            }
        });
    }

    /// Paints rule `id` with `color` from now on, with an Undo.
    pub fn set_rule_color(self, w: Ws, put: crate::highlight::of_view::Put, id: u64, color: u32) {
        self.recolor.set(None);
        self.change_rules(w, put, "Changed the Highlight Rule's color", |v| {
            if let Some(r) = v.iter_mut().find(|r| r.id == id) {
                r.color = color;
                if let RuleKind::Column(h) = &mut r.kind {
                    h.color = HighlightColor::Custom(log_core::palette::format_hex(color));
                }
            }
        });
    }

    /// Enter in the field: the condition typed replaces the rule's, which
    /// keeps its place, color and switch (with an Undo). One that cannot be
    /// read leaves the field open and says why; an empty one removes nothing.
    pub fn commit_edit(self, w: Ws, put: crate::highlight::of_view::Put) {
        let Some(id) = self.editing.get_untracked() else { return };
        if !self.rules.with_untracked(|v| v.iter().any(|r| r.id == id)) {
            return self.cancel_edit();
        }
        let cols = self.columns.get_untracked();
        match self.edit_rule(w, put, id, &self.edit_text.get_untracked(), &cols) {
            Ok(()) => self.cancel_edit(),
            Err(e) => self.edit_err.set(e),
        }
    }

    /// Rule `id` takes the condition `typed` (read against the Filter
    /// columns `cols`), keeping its place, color and switch, with an Undo.
    /// Why not, when it cannot be read or there is no such rule.
    pub fn edit_rule(self, w: Ws, put: crate::highlight::of_view::Put, id: u64, typed: &str, cols: &[ColInfo]) -> Result<(), String> {
        let old = self.rules.with_untracked(|v| v.iter().find(|r| r.id == id).cloned()).ok_or_else(|| format!("there is no Highlight Rule {id}"))?;
        let mut r = parse_rule(id, typed, old.color, cols)?;
        r.on = old.on;
        self.change_rules(w, put, "Edited the Highlight Rule", |v| {
            if let Some(x) = v.iter_mut().find(|x| x.id == id) {
                *x = r;
            }
        });
        Ok(())
    }
}

thread_local! {
    /// The window the Highlight Template library tells about its changes (the UI thread's).
    static TEMPLATE_WINDOW: std::cell::Cell<Option<Ws>> = const { std::cell::Cell::new(None) };
}

/// Every change to the Highlight Template library (`hl_template_store`) makes
/// the window work the list of rules of the tab shown out again, and the Agent
/// Tabs that follow a Template theirs ([`crate::highlight::of_view::agent_templates_changed`]); the
/// Log Spaces not shown do it when they are shown (their list is worked out
/// from the library then). A Template just deleted is passed by whoever
/// deleted it ([`crate::highlight::panel::delete_template`]), which also turns the Log
/// Spaces that followed it into own lists.
fn listen_to_templates(w: Ws) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    TEMPLATE_WINDOW.with(|c| c.set(Some(w)));
    ONCE.call_once(|| {
        templates::subscribe(|_change| {
            if let Some(w) = TEMPLATE_WINDOW.with(|c| c.get()) {
                crate::highlight::of_view::agent_templates_changed(w, None);
            }
        });
    });
}
