//! The section index of the Device form: a column at the left of the Add Device card and of a
//! Device's Settings, listing the sections its kind shows under the group each is in (Connection,
//! Network, Device). A click scrolls the form to one; the one in view is marked. Nothing is hidden or collapsed: the index only points.
//!
//! `settings::section` registers each section it builds (by title, while `Nav::collect` runs the
//! body), so the index follows what the body really made; [`entries`] says which of them the index
//! lists for a kind, and the sections between two entries belong to the first.

use log_core::device::Kind;
use crate::kit::*;
use nsh_base::theme;
use crate::kit::tokens::AppTheme;
use crate::ws::*;
use nsh_core::element::ElementRef;
use nsh_core::prelude::*;
use nsh_core::AccessibilityRole;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// The index column's width.
pub const INDEX_W: f32 = 140.0; // token-ok: the index column's own width
/// A section whose top lies no more than this below the top of the view is the one in view.
const SLACK: f32 = 24.0; // token-ok: a section's top margin, with room over
/// How long a click's choice holds against the scroll events its own scrolling raises.
const PIN_MS: u64 = 600; // token-ok: longer than the scroll a click makes
/// The red mark of an entry with a wrong field.
const DOT: f32 = size::DOT_SM;
/// A section starting this close to the bottom of the view has its fields below the fold.
const FIELD_ROOM: f32 = size::ROW_H + size::FIELD_H + sp::XXL + sp::MD;

/// What the index lists: its label, the title of the section it scrolls to, where that one is among
/// the sections the body made, and the group's heading when this entry starts a group that shows one.
type Entry = (&'static str, &'static str, usize, Option<&'static str>);

/// A heading of the index and its entries (label, section title).
type Group = (&'static str, &'static [(&'static str, &'static str)]);

/// What the ADB device section is registered as: its title names the adb server, so it changes.
pub const ADB_DEVICE: &str = "adb device";

const DEVICE_GROUP: Group = ("Device", &[("Tags", "Tags"), ("Agents", "Agents")]);

/// The index's groups for a Device of `kind`. The one place that says which sections the index lists
/// per kind; an entry whose section the body did not make is left out.
pub fn entries(kind: Kind) -> &'static [Group] {
    match kind {
        Kind::Ssh => &[("Connection", &[("Address", "Address"), ("Sign in", "Sign in")]), ("Network", &[("Route", "Route"), ("Keepalive", "Keepalive"), ("Port forwards", "Port forwards")]), DEVICE_GROUP],
        Kind::Telnet => &[("Connection", &[("Address", "Address"), ("Log command", "Log command")]), DEVICE_GROUP],
        Kind::Serial => &[("Connection", &[("Port", "Port")]), DEVICE_GROUP],
        Kind::Browser => &[("Connection", &[("Address", "Address"), ("Browser", "Browser program")]), DEVICE_GROUP],
        Kind::Adb => &[("Connection", &[("adb device", ADB_DEVICE), ("adb server", "adb server"), ("Logcat", "Logcat")]), DEVICE_GROUP],
    }
}

struct Anchor {
    title: String,
    /// Its frame's top in the body, `f32::MAX` until laid out.
    top: f32,
}

struct Inner {
    scroller: ElementRef,
    /// How far the body starts below the top of the scroll's content (the host's padding).
    inset: f32,
    anchors: RefCell<Vec<Anchor>>,
    at: Cell<f32>,
    /// The scroll view's height and its content's, from their layout: the end of the body is where
    /// its last sections cannot reach the top.
    view_h: Cell<f32>,
    content_h: Cell<f32>,
    /// Until when a click's choice holds (on the engine's clock, which a test moves by hand).
    pinned_until: Cell<Option<nsh_core::time::Instant>>,
    /// The section in view: its place among `anchors`.
    current: Signal<usize>,
    /// How many sections (from the first) start above the fold.
    above: Signal<usize>,
    /// Counts the bodies made: the index is made again after each.
    built: Signal<u32>,
}

/// One form's index state: its scroll, its sections and the one in view. Made by the host (the
/// dialog's card, a Device's Settings), given to `settings::sections` and to [`Nav::index`].
#[derive(Clone)]
pub struct Nav(Rc<Inner>);

thread_local! {
    static COLLECTING: RefCell<Option<Nav>> = RefCell::new(None);
}

/// Registers the section `title` built as `v` with the body being made, if one is.
pub fn anchor(title: &str, v: View) -> View {
    let Some(nav) = COLLECTING.with(|c| c.borrow().clone()) else { return v };
    let i = nav.0.anchors.borrow().len();
    nav.0.anchors.borrow_mut().push(Anchor { title: title.to_string(), top: f32::MAX });
    v.on_layout(move |b: &Bounds<Points>| nav.laid(i, b.origin.y.0))
}

impl Nav {
    /// A form whose body starts `inset` below the top of its scroll's content.
    pub fn new(inset: f32) -> Nav {
        Nav(Rc::new(Inner { scroller: element_ref(), inset, anchors: RefCell::new(Vec::new()), at: Cell::new(0.0), view_h: Cell::new(0.0), content_h: Cell::new(0.0), pinned_until: Cell::new(None), current: signal(0), above: signal(usize::MAX), built: signal(0) }))
    }

    /// The scroll view the host puts the body in.
    pub fn scroller(&self) -> ElementRef {
        self.0.scroller
    }

    /// The host's scroll view moved.
    pub fn scrolled(&self, e: &ScrollEvent) {
        self.0.at.set(e.offset.y.0);
        self.refresh();
    }

    /// The scroll view's height changed.
    pub fn viewport(&self, height: f32) {
        if (self.0.view_h.get() - height).abs() > 0.5 {
            self.0.view_h.set(height);
            self.refresh();
        }
    }

    /// The scroll view's content's height changed.
    pub fn content(&self, height: f32) {
        if (self.0.content_h.get() - height).abs() > 0.5 {
            self.0.content_h.set(height);
            self.refresh();
        }
    }

    /// Runs `build` (a body) with its sections registered here.
    pub fn collect<R>(&self, build: impl FnOnce() -> R) -> R {
        self.0.anchors.borrow_mut().clear();
        let before = COLLECTING.with(|c| c.replace(Some(self.clone())));
        let made = build();
        COLLECTING.with(|c| *c.borrow_mut() = before);
        self.0.built.update(|n| *n += 1);
        made
    }

    fn laid(&self, i: usize, top: f32) {
        let moved = match self.0.anchors.borrow_mut().get_mut(i) {
            Some(a) if (a.top - top).abs() > 0.5 => {
                a.top = top;
                true
            }
            _ => false,
        };
        if moved {
            self.refresh();
        }
    }

    /// The section in view: the last whose top is at or above the top of the view; at the end of the
    /// body, the last section.
    fn refresh(&self) {
        self.fold();
        if self.0.pinned_until.get().is_some_and(|until| nsh_core::time::now() < until) {
            return;
        }
        let edge = self.0.at.get() + SLACK;
        let anchors = self.0.anchors.borrow();
        let (at, room) = (self.0.at.get(), self.0.content_h.get() - self.0.view_h.get());
        let at_end = at > 1.0 && room > 0.0 && room - at <= 1.0;
        let seen = if at_end { anchors.len().saturating_sub(1) } else { anchors.iter().rposition(|a| self.0.inset + a.top <= edge).unwrap_or(0) };
        drop(anchors);
        if self.0.current.get_untracked() != seen {
            self.0.current.set(seen);
        }
    }

    fn fold(&self) {
        let view_h = self.0.view_h.get();
        let fold = self.0.at.get() + view_h - size::text_h(FIELD_ROOM);
        let above = if view_h > 0.0 { self.0.anchors.borrow().iter().take_while(|a| self.0.inset + a.top < fold).count() } else { usize::MAX };
        if self.0.above.get_untracked() != above {
            self.0.above.set(above);
        }
    }

    /// Scrolls the body to the section `title` and marks it. The scroll the click raises does not
    /// move the mark off it (a section at the end cannot reach the top).
    pub fn go(&self, title: &str) {
        let found = self.0.anchors.borrow().iter().enumerate().find(|(_, a)| a.title == title).map(|(i, a)| (i, a.top));
        let Some((i, top)) = found else { return };
        if top == f32::MAX {
            return;
        }
        self.0.pinned_until.set(nsh_core::time::now().checked_add(Duration::from_millis(PIN_MS)));
        self.0.current.set(i);
        // The first section goes to the very top: what is above it (Settings' Save and Revert) shows.
        let y = if i == 0 { 0.0 } else { (self.0.inset + top).max(0.0) };
        self.0.scroller.scroll_to(nsh_core::geometry::point(Points(0.0), Points(y)), false);
    }

    fn listed(&self, kind: Kind) -> Vec<Entry> {
        let anchors = self.0.anchors.borrow();
        let mut listed = Vec::new();
        for &(heading, group) in entries(kind) {
            let found: Vec<Entry> = group.iter().filter_map(|&(label, title)| anchors.iter().position(|a| a.title == title).map(|i| (label, title, i, None))).collect();
            let start = listed.len();
            let headed = found.len() > 1;
            listed.extend(found);
            if headed {
                listed[start].3 = Some(heading);
            }
        }
        listed
    }

    /// The entry of `listed` that holds the section in view: the last one at or before it.
    fn marked(&self, listed: &[Entry]) -> Option<usize> {
        let at = self.0.current.get();
        listed.iter().rposition(|e| e.2 <= at).or((!listed.is_empty()).then_some(0))
    }

    /// The column: a heading per group of more than one entry (not a target), an entry per section the kind of `name`'s draft shows, made again with the body.
    /// Its entries' test ids are `add-dialog-index-<label>` in the dialog and `set-index-<label>` on a
    /// Device's Settings (lower case, dashes for spaces); the marked one says `selected`.
    pub fn index(&self, w: Ws, name: &str) -> View {
        let prefix = if name == super::settings::ADDING { "add-dialog-index" } else { "set-index" };
        let (nav, n) = (self.clone(), name.to_string());
        let form = name.to_string();
        let kind = computed(move || super::settings::draft(w, &n).map(|d| d.kind));
        view()
            .flex_none()
            .w(px(INDEX_W))
            .px_2()
            .py_2p5()
            .border_r(px(1.0))
            .border_color(theme().border)
            .test_id(prefix)
            .child(dynamic(move || {
                let _ = nav.0.built.get();
                let Some(kind) = kind.get() else { return view() };
                let listed = Rc::new(nav.listed(kind));
                let mut col = view().gap_0p5().role(AccessibilityRole::Tablist).label("Sections");
                for pos in 0..listed.len() {
                    if let Some(heading) = listed[pos].3 {
                        col = col.child(view().px_2().pt_2().test_id(&format!("{prefix}-group-{}", heading.to_lowercase())).child(ui(heading).text_xs().text_color(theme().faint())));
                    }
                    col = col.child(item(w, &form, &nav, &listed, pos, prefix));
                }
                col
            }))
    }
}

/// The entry `pos` of `listed`: its label, marked while it holds the section in view.
fn item(w: Ws, form: &str, nav: &Nav, listed: &Rc<Vec<Entry>>, pos: usize, prefix: &str) -> View {
    let (label, title, section, _) = listed[pos];
    let on: Rc<dyn Fn() -> bool> = {
        let (nav, listed) = (nav.clone(), listed.clone());
        Rc::new(move || nav.marked(&listed) == Some(pos))
    };
    let (on_row, on_text) = (on.clone(), on);
    let go = nav.clone();
    list_row(format!("{prefix}-{}", label.to_lowercase().replace(' ', "-")))
        .selected(move || on_row())
        .rounded()
        .face()
        .role(AccessibilityRole::Tab)
        .label(label)
        .on_press(move || go.go(title))
        .child(ui(label).text_xs().text_color(move || if on_text() { theme().primary } else { theme().muted_foreground }))
        .child(view().flex_1())
        .child(red_mark(w, form, title, nav.0.above, section, format!("{prefix}-{}-error", label.to_lowercase().replace(' ', "-"))))
}

/// The fields of the section `title` that a refusal can name.
fn section_fields(title: &str) -> &'static [&'static str] {
    match title {
        "Address" => &["set-host", "set-user", "set-port"],
        "Sign in" => &["set-agent-socket", "set-key"],
        "Route" => &["set-route-menu", "set-proxy-host", "set-proxy-port", "set-proxy-command"],
        "Keepalive" => &["set-keepalive", "set-keepalive-missed"],
        "Port forwards" => &["set-forwards"],
        _ => &[],
    }
}

/// The red dot at an entry's end while a field of its section is wrong and below the fold.
fn red_mark(w: Ws, form: &str, title: &'static str, above: Signal<usize>, section: usize, id: String) -> impl IntoElement {
    let form = form.to_string();
    dynamic(move || {
        let below = section >= above.get();
        let wrong = below && w.dev.form_error.with(|e| e.as_ref().is_some_and(|e| e.key == form && section_fields(title).iter().any(|f| e.of(f).is_some())));
        if wrong { view().size(px(DOT)).rounded_full().bg(theme().destructive).test_id(&id) } else { view() }
    })
}
