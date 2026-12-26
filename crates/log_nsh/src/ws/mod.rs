//! Ws — the window's state: the `Ws` handle, shared ids, Undo, Toast.
//! Belongs here: the `Ws` handle composing every feature's state; ids and enums shared by several features (`ViewId`, `GroupId`, `TabView`, `Page`, `Panel`, `LeftPanel`, `SettingsJump`); the Undo stack; the Toast; which tab is the Preview Tab; which pages are in a window of their own. This is R13's closed list (ADR 0048).
//! Not here: logic of a feature → its feature folder; drawing → `shell/` or the feature; building blocks → `kit/`.
//!
//! The `Ws` handle is every signal of the window in one `Copy` handle. What
//! acts on them lives with the feature that owns it: opening, showing and
//! closing Log Spaces in `spaces/`, the Main View's columns and Views in
//! `view/`, the Open picker in `files/picker/`. Here: [`ids`] (the pages and
//! panels shown), [`toast`] (the status bar's note) and [`undo`] (⌘Z).

mod ids;
mod preview;
mod toast;
mod undo;
mod windows;

use crate::spaces::{Build, SharedSpace};
pub(crate) use crate::view::TabView;
pub(crate) use ids::{Dock, GroupId, LeftPanel, Page, Panel, SettingsJump, StripTab, ViewId, arrange, close_page, rename_page, set_tab_order, show_page, tab_order_without_file, user_strip};
pub(crate) use preview::{Asked, Preview, PressedOn, hold_preview, keep_tab, open_kept, overtaken, pressed_twice, preview_page, replace_in_order, replace_page, set_preview, take_wish, wish_preview, wished};
pub(crate) use toast::{Toast, ToastAction, ToastButton, ToastHold, acting, agent_acts, by_agent};
pub(crate) use undo::Undo;
pub(crate) use windows::{PageWindows, ask_main, back_to_tab, drawn_strip, moved_to_window, page_in_hand, window_closed};

use crate::files::paths::Recent;
use crate::files::reading::Stats;
use crate::spaces::entry::{SpaceEntry, TabRef};
use nsh_core::element::ElementRef;
use nsh_core::element::{SignalEquals, signal_with};
use nsh_core::prelude::*;

/// Every signal of the workspace window.
#[derive(Clone, Copy)]
pub struct Ws {
    /// Tasks that must outlive the element that starts them (an open started
    /// from the picker, which closes at once) run under the window's owner.
    pub root: Owner,
    /// Every Log Space, read or not, in sidebar order (`saved`); the tabs, in
    /// tab order; and what the log tab shows (a tab's Log Space or File View),
    /// with its counts and name.
    pub sp: crate::spaces::SpacesState,
    pub spaces: ReadSignal<Vec<SpaceEntry>>,
    pub tabs: ReadSignal<Vec<TabRef>>,
    pub file: ReadSignal<Option<SharedSpace>>,
    /// What `file` shows, as rows ([`Build`]). The same while a Live batch
    /// only adds rows at the end, so what reads it (a row on screen) is not
    /// drawn again for one; it reads `file` untracked.
    pub build: Memo<Option<Build>>,
    /// The key of the view `file` shows ([`crate::spaces::show::view_key`]): its Log Space's id and the
    /// file of a File View. The same for every Live batch, so what only needs to know
    /// which view shows reads this, not `file`.
    pub shown_key: Memo<Option<(u64, Option<usize>)>>,
    pub next_id: ReadSignal<u64>,
    pub stats: ReadSignal<Option<Stats>>,
    pub shown_name: ReadSignal<String>,
    pub status: ReadSignal<String>,
    /// Unified determinate loading progress (`Some(0..=100)`) while unpacking / indexing.
    pub load_pct: ReadSignal<Option<u8>>,
    /// The Open picker (⌘O), and its Recent list.
    pub pk: crate::files::picker::Picker,
    pub recent: ReadSignal<Vec<Recent>>,
    pub open_menu: ReadSignal<bool>,
    pub selected: Signal<Option<usize>>,
    /// Docks, panels and bars, toggled from the status bar and the view bar.
    pub left: Signal<Option<LeftPanel>>,
    pub side: Signal<bool>,
    pub panel: Signal<Panel>,
    /// The dock asked for last: the one a window too narrow for both shows.
    pub(crate) dock_front: Signal<Dock>,
    /// Asked for and not on screen for that reason, (left, right); kept by `bottom::install`.
    pub(crate) dock_hidden: Signal<(bool, bool)>,
    pub focus_open: ReadSignal<bool>,
    /// Go to time: the field.
    pub gt_q: ReadSignal<String>,
    pub gt_field: ElementRef,
    /// What ⌘Z takes back, newest last.
    pub undo_stack: Signal<Vec<Undo>>,
    /// The short note in the status bar, if one shows.
    pub toast: Signal<Option<Toast>>,
    /// The current line's row in the Main View and in the Bottom View, while it is drawn there.
    pub(crate) current_row: [ElementRef; 2],
    /// What `view/` keeps: the Agent Tabs' Views, the column widths (written by `view/` only).
    pub vw: crate::view::ViewsState,
    /// How wide each column is, for the Column Headers and the rows of both views.
    pub(crate) widths: ReadSignal<crate::view::grid::ColWidths>,
    /// Detected columns switched on in Columns (off by default), by key.
    /// The Parsed View's list (to scroll it).
    pub list: ElementRef,
    /// The Main View's horizontal scroll view (the header and the rows).
    pub hscroll: ElementRef,
    /// How wide the Main View's sideways scroll view is (its viewport).
    /// Counts each time the user shows a tab (a Log Space or its file, an
    /// Agent Tab): the tab strip brings the shown tab into sight then.
    pub tab_reveal: ReadSignal<u64>,
    /// The open pages (tabs that are not Log Spaces), and the one shown: while
    /// one shows, the center is that page instead of the Log Space in `file`.
    pub pages: Signal<Vec<Page>>,
    /// The user's tabs, of Log Spaces and pages together, as last dragged (empty: never;
    /// `shell::tab_order`). Kept across restarts for the tabs that come back (`SpacesFile::tab_order`). Written in `ws/ids.rs` only.
    pub tab_order: Signal<Vec<StripTab>>,
    pub page: Signal<Option<Page>>,
    /// The Preview Tab, if there is one (`ws/preview.rs`).
    pub preview: Preview,
    /// The pages in a window of their own (`ws/windows.rs`).
    pub windows: PageWindows,
    /// The Compare tabs: their two sides, what they worked out, and the picker.
    pub cmp: crate::compare::Compares,
    /// The Device whose tab shows (None: a Log Space or another page). A memo,
    /// so the status bar and right dock (one per Device) are not made again on
    /// every change of page, only when the Device changes.
    pub shown_dev: Memo<Option<String>>,
    /// The Log Spaces sidebar: hover and drop targets.
    pub sb: crate::shell::left_dock::Sidebar,
    /// Close Other Tabs and Close All Tabs: the pages still to close.
    pub closing: crate::shell::close_many::Closing,
    /// Search: its Matches (for the view, the ruler and the Focus Pane) and its error.
    pub search: crate::search::Search,
    /// The Filter (the right dock's panel) and what it worked out.
    pub filter: crate::filter::Filter,
    /// The Highlight Rules (the right dock's panel).
    pub hl: crate::highlight::Highlights,
    /// Lines selected in the gutter, Bookmarks, Markers (`marks`).
    pub marks: crate::marks::Marks,
    /// The Command Palette (⇧⌘P) and its registry of commands.
    pub palette: crate::palette::Palette,
    /// Settings and the Log Format editors.
    pub set: crate::settings::SettingsState,
    /// The Log Formats page's Highlight Templates sections (written by `highlight/`).
    pub tpl: crate::highlight::format_templates::TemplatesState,
    /// The Plugins page: the plugin waiting to be installed, the Log Formats offered, the last reads (written by `formats/`).
    pub plugins: crate::formats::plugins_page::PluginsState,
    /// The Theme in use and its picker.
    pub theme: crate::settings::appearance::ThemeState,
    pub fmt: crate::formats::editor::FormatState,
    /// The Devices dock and the Device tabs.
    pub dev: crate::devices::Devs,
    /// The Focus Pane's Focus Tabs: their lines, Find, and the pane's gutter.
    pub fp: crate::focus::tabs::Fp,
    /// The Terminal of the log tab (`/` commands, `!` on a Device).
    pub term: crate::live::console::Term,
    /// The Commands dock, the Commands tabs and the Terminal's pins.
    pub cmds: crate::commands::Cmds,
    /// What the Log Spaces menu asks first: Rename….
    pub ask: crate::spaces::ask::SpaceAsk,
    /// Copy / Paste View Settings: the two sheets (`view_share`).
    pub share: crate::view::share::Share,
    /// Live Log Spaces: what they show, Follow, the picker on a Device.
    pub live: crate::live::Live,
    /// The Bottom View: where each part sits, its sizes, the Bookmarks lists.
    pub bottom: crate::bottom::Bottom,
    /// Search History: Search's and Focus Find's, and the list open.
    pub hist: crate::search::history::Hist,
    /// The View the log tab shows: the user's (the window's own signals,
    /// [`crate::view::actions::user_view`]) or an Agent Tab's, mirrored into them while it
    /// shows ([`crate::view::actions::show_view`]).
    pub shown: Signal<ViewId>,
    /// Every Agent Tab's View (the user's is not listed: it is the window's).
    pub views: ReadSignal<Vec<TabView>>,
    /// The Agent Groups (ADR-0025): their codes, names, colours, Follow
    /// agent and busy marks. For the session only (`agent_group`).
    pub groups: crate::spaces::agent_groups::Groups,
    /// While an Agent Tab shows: the owner of what mirrors it into the
    /// window, and the user's tab that showed before it (its Log Space and part).
    pub(crate) mirror: Stored<Option<Owner>>,
    pub(crate) user_key: Stored<Option<(u64, Option<usize>)>>,
}

impl Ws {
    /// Made once, in the root component (its signals live as long as the window).
    pub fn new() -> Self {
        let live = crate::live::Live::new();
        let page: Signal<Option<Page>> = signal(None);
        let dev = crate::devices::Devs::new();
        let sp = crate::spaces::SpacesState::new();
        let vw = crate::view::ViewsState::new();
        let pk = crate::files::picker::Picker::new();
        let bottom = crate::bottom::Bottom::new();
        Ws {
            root: Owner::current(),
            sp,
            spaces: sp.entries(),
            tabs: sp.tabs(),
            file: sp.file(),
            build: computed(move || sp.file().with(|f| f.as_ref().map(SharedSpace::build))),
            shown_key: computed(move || sp.file().with(|f| f.as_ref().map(|f| (f.id, f.part)))),
            next_id: sp.next_id(),
            stats: sp.stats(),
            shown_name: sp.shown_name(),
            status: sp.status(),
            load_pct: sp.load_pct(),
            pk,
            recent: pk.recent(),
            open_menu: pk.open_menu(),
            selected: signal(None),
            // Every write notifies: asking again for a dock a narrow window hides shows it.
            left: signal_with(Some(LeftPanel::Spaces), SignalEquals::Never),
            side: signal_with(true, SignalEquals::Never),
            panel: signal(Panel::Filter),
            dock_front: signal(Dock::Left),
            dock_hidden: signal((false, false)),
            focus_open: bottom.open(),
            gt_q: vw.gt_q(),
            gt_field: element_ref(),
            undo_stack: signal(Vec::new()),
            toast: signal(None),
            current_row: [element_ref(), element_ref()],
            vw,
            widths: vw.widths(),
            list: element_ref(),
            hscroll: element_ref(),
            tab_reveal: sp.tab_reveal(),
            pages: signal(Vec::new()),
            tab_order: signal(Vec::new()),
            preview: Preview::new(),
            windows: PageWindows::new(),
            cmp: crate::compare::Compares::new(),
            page,
            shown_dev: computed(move || match page.get() {
                Some(Page::Device(n)) => Some(n),
                _ => None,
            }),
            sb: crate::shell::left_dock::Sidebar::new(),
            closing: crate::shell::close_many::Closing::new(),
            search: crate::search::Search::new(),
            filter: crate::filter::Filter::new(),
            hl: crate::highlight::Highlights::new(),
            marks: crate::marks::Marks::new(),
            palette: crate::palette::Palette::new(crate::shell::registry::all()),
            set: crate::settings::SettingsState::new(),
            tpl: crate::highlight::format_templates::TemplatesState::new(),
            plugins: crate::formats::plugins_page::PluginsState::new(),
            theme: crate::settings::appearance::ThemeState::new(),
            fmt: crate::formats::editor::FormatState::new(),
            dev,
            fp: crate::focus::tabs::Fp::new(),
            term: crate::live::console::Term::new(computed(move || crate::live::console::shell_devices(sp.file(), live.info(), dev.list()))),
            cmds: crate::commands::Cmds::new(computed(move || crate::live::console::logcat_apps(live.info()))),
            ask: crate::spaces::ask::SpaceAsk::new(),
            share: crate::view::share::Share::new(),
            live,
            bottom,
            hist: crate::search::history::Hist::new(),
            shown: signal(ViewId::USER),
            views: vw.views(),
            groups: crate::spaces::agent_groups::Groups::new(),
            mirror: stored(None),
            user_key: stored(None),
        }
    }
}

impl Ws {
    /// Shows Settings on `page` (its tab opens if it is not open).
    pub fn open_settings(self, page: log_core::prefs::SetPage) {
        crate::settings::show_page_on(self, page);
        crate::ws::show_page(self, Page::Settings);
    }
}
