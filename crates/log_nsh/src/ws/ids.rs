//! Ids and enums shared by several features: the Page, Panel and LeftPanel shown, ViewId, GroupId.

use nsh_icon_lucide::Lucide;
use nsh_core::prelude::*;

use super::Ws;

/// One of the two docks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dock {
    Left,
    Right,
}

/// Which panel the left dock shows (the three icons at the left of the status bar).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LeftPanel {
    Spaces,
    Devices,
    Commands,
}

/// What a tab shows when it is not a Log Space: Settings, a Log Format's
/// editor, or a Device (by name). Each has its own tab, after the Log Spaces' until dragged.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Page {
    Settings,
    LogFormat(String),
    Device(String),
    /// A Terminal Command's editor, by its name.
    Command(String),
    /// A Compare tab of two Runs, by its id (`compare`).
    Compare(u64),
}

/// A tab of the user's in the tab bar: a Log Space's or a File View's (its Log Space and
/// file part, as `TabRef` keys), or a page's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StripTab {
    Log(u64, Option<usize>),
    Page(Page),
}

impl StripTab {
    /// This tab once file `gone` was taken out of the Log Space `space`: a File View of a file
    /// after it follows it up, that of the file itself is none.
    pub fn without_file(self, space: u64, gone: usize) -> Option<StripTab> {
        match self {
            StripTab::Log(s, Some(p)) if s == space && p == gone => None,
            StripTab::Log(s, Some(p)) if s == space && p > gone => Some(StripTab::Log(s, Some(p - 1))),
            t => Some(t),
        }
    }
}

impl Page {
    pub fn label(&self) -> String {
        match self {
            Page::Settings => "Settings".to_string(),
            Page::LogFormat(n) => format!("{n} · Log Format"),
            Page::Device(n) => n.clone(),
            Page::Command(n) => format!("/{n} · Command"),
            // The name needs the window's signals: the tab bar asks `compare::label`.
            Page::Compare(_) => "Compare".to_string(),
        }
    }
    /// What an agent knows it by: its kind, and its name when there can be several.
    pub fn kind_and_name(&self) -> (&'static str, Option<String>) {
        match self {
            Page::Settings => ("settings", None),
            Page::LogFormat(n) => ("log_format", Some(n.clone())),
            Page::Device(n) => ("device", Some(n.clone())),
            Page::Command(n) => ("command", Some(n.clone())),
            Page::Compare(id) => ("compare", Some(id.to_string())),
        }
    }
    pub fn test_id(&self) -> String {
        match self {
            Page::Settings => "page-settings".to_string(),
            Page::LogFormat(n) => format!("page-format-{n}"),
            Page::Device(n) => format!("page-device-{n}"),
            Page::Command(n) => format!("page-command-{n}"),
            Page::Compare(id) => format!("page-compare-{id}"),
        }
    }
}

/// Opens `p` in its own tab (or shows its tab, if it is open, or its window, if it is in one). Only the open Pages and the
/// shown Page change; what a Page does when it shows is its feature's Effect on `w.page`.
pub fn show_page(w: Ws, p: Page) {
    if super::windows::show_window_of(w, &p) {
        return;
    }
    let mut v = w.pages.get();
    if !v.contains(&p) {
        // Closed as the Preview Tab, opened again to stay.
        super::keep_tab(w, &StripTab::Page(p.clone()));
        v.push(p.clone());
        w.pages.set(v);
    }
    w.page.set(Some(p));
    super::windows::ask_main(w);
}

/// Closes the tab of `p`; if it showed, the Log Space shows again. What a Page lets go of
/// when it closes is its feature's Effect on `w.pages`. The user's close asks first
/// (`shell::page::close_page`).
pub fn close_page(w: Ws, p: &Page) {
    let mut v = w.pages.get();
    v.retain(|x| x != p);
    w.pages.set(v);
    super::back_to_tab(w, p);
    if w.page.with(|s| s.as_ref() == Some(p)) {
        w.page.set(None);
    }
}

/// What the tab of `old` shows is now called `new`: the tab keeps its place, and shows if it did.
pub fn rename_page(w: Ws, old: &Page, new: Page) {
    // A window left under the new name goes with what it showed.
    super::back_to_tab(w, &new);
    // Together: the order lets go of a tab that is not open (`shell::tab_order::install`).
    batch(|| {
        super::windows::rename_in_window(w, old, &new);
        // Naming it is work: it stays.
        super::keep_tab(w, &StripTab::Page(old.clone()));
        w.tab_order.update(|v| {
            for t in v.iter_mut().filter(|t| matches!(t, StripTab::Page(p) if p == old)) {
                *t = StripTab::Page(new.clone());
            }
        });
        w.pages.update(|v| {
            for p in v.iter_mut().filter(|p| *p == old) {
                *p = new.clone();
            }
        });
        if w.page.with_untracked(|p| p.as_ref() == Some(old)) {
            w.page.set(Some(new));
        }
    });
}

/// The user's tabs, left to right, with the pages in windows of their own, which keep their places. Tracked.
pub fn user_strip(w: Ws) -> Vec<StripTab> {
    let logs: Vec<StripTab> = w.tabs.with(|v| v.iter().filter(|t| t.is_user()).map(|t| StripTab::Log(t.space, t.part)).collect());
    let pages: Vec<StripTab> = w.pages.with(|v| v.iter().cloned().map(StripTab::Page).collect());
    w.tab_order.with(|order| arrange(order, &logs, &pages))
}

/// `logs` and `pages` in the order kept (`order`). One it does not have yet: a Log Space's goes after the one
/// before it in `logs`, a page's to the end.
pub fn arrange(order: &[StripTab], logs: &[StripTab], pages: &[StripTab]) -> Vec<StripTab> {
    let mut out: Vec<StripTab> = order.iter().filter(|t| logs.contains(t) || pages.contains(t)).cloned().collect();
    for (i, t) in logs.iter().enumerate().filter(|(_, t)| !order.contains(t)) {
        let before = i.checked_sub(1).and_then(|p| out.iter().position(|o| *o == logs[p]));
        out.insert(before.map_or(0, |p| p + 1), t.clone());
    }
    out.extend(pages.iter().filter(|t| !order.contains(t)).cloned());
    out
}

/// Keeps `order` as the order of the user's tabs.
pub fn set_tab_order(w: Ws, order: Vec<StripTab>) {
    w.tab_order.set(order);
}

/// File `gone` was taken out of the Log Space `space`: its File Views keep their places in the
/// order. In one `batch` with the change of `Ws::tabs`.
pub fn tab_order_without_file(w: Ws, space: u64, gone: usize) {
    w.tab_order.update(|v| *v = std::mem::take(v).into_iter().filter_map(|t| t.without_file(space, gone)).collect());
    super::set_preview(w, w.preview.tab().get_untracked().and_then(|t| t.without_file(space, gone)));
}

/// A panel of the right dock: one shows at a time, picked by the buttons of the dock's footer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// Which lines are kept (openspec `main-view-scope`); before the Filter.
    Scope,
    Filter,
    Highlights,
    Columns,
}

impl Panel {
    /// The order of the footer's buttons.
    pub const FOOTER: [Panel; 4] = [Panel::Scope, Panel::Filter, Panel::Columns, Panel::Highlights];
    pub fn label(self) -> &'static str {
        match self {
            Panel::Scope => "Scope",
            Panel::Filter => "Filter",
            Panel::Highlights => "Highlights",
            Panel::Columns => "Columns",
        }
    }
    pub fn icon(self) -> nsh_icon::Icon {
        match self {
            Panel::Scope => Lucide::Scan,
            Panel::Filter => Lucide::Funnel,
            Panel::Highlights => Lucide::Highlighter,
            Panel::Columns => Lucide::Columns3,
        }
    }
    /// The footer button's tooltip, without the key.
    pub fn tip(self) -> &'static str {
        match self {
            Panel::Scope => "Scope: lines kept, in every view",
            Panel::Filter => "Filter: Focus below only",
            Panel::Columns => "Columns",
            Panel::Highlights => "Highlights",
        }
    }
    /// The Command that shows the panel.
    pub fn command(self) -> log_core::keymap::Command {
        use log_core::keymap::Command as K;
        match self {
            Panel::Scope => K::ShowScope,
            Panel::Filter => K::ShowFilter,
            Panel::Columns => K::ShowColumns,
            Panel::Highlights => K::ShowHighlights,
        }
    }
    pub fn button_id(self) -> &'static str {
        match self {
            Panel::Scope => "panel-scope",
            Panel::Filter => "panel-filter",
            Panel::Highlights => "panel-highlights",
            Panel::Columns => "panel-columns",
        }
    }
}

/// Which View a tab shows ([`TabView`]). The user's tabs all show the user's
/// View, 0: the window's own signals ([`crate::view::actions::user_view`]), each tab's view
/// kept in its Log Space while another shows (`ViewState`). An Agent Tab
/// has a View of its own, numbered from 1 in the window, for the session.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct ViewId(pub u32);

impl ViewId {
    /// The user's View: the window's own signals.
    pub const USER: ViewId = ViewId(0);

    pub fn is_user(&self) -> bool {
        *self == ViewId::USER
    }
}

/// An Agent Group (ADR-0025), by its number in the window: the key its
/// Agent Tabs carry (`TabRef::group`). What else a group is (its name,
/// color, the code an MCP client sends) is kept in its own table, by this
/// key. Never written to `spaces.json`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct GroupId(pub u32);

/// Where the Settings tab should go when the palette opens it. The Settings
/// page reads `Palette::jump`, goes there, and sets it back to `None`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SettingsJump {
    /// Show this setting (a [`Setting::key`]).
    Setting(&'static str),
    /// Fill "Search settings" with this text.
    Search(String),
    /// The Keymap page, with this command's row waiting for a new shortcut.
    Rebind(SharedString),
}
