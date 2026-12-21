//! Ws — the window's state: the `Ws` handle, shared ids, Undo, Toast.
//! Belongs here: the `Ws` handle composing every feature's state; the preference keys and `Prefs` store (`prefs`: `Ws::set_pref`, `Ws::open_settings`); the permission gate and MCP status (`agent/`); ids and enums shared by several features (`ViewId`, `GroupId`, `TabView`, `Page`, `Panel`, `LeftPanel`, `SettingsJump`, `FpTab`); what a Live Log Space shows (`live`); the Command contract (`cmd.rs`: `Command`, `Here`, `args`, `ctx`); the event sinks and registries features write and read (`breadcrumbs`, `tab_note`, `fresh`, `disk`, `scanner`, `plugin_registry`); the Undo stack; the Toast; the calls features make into the Bottom View (`bottom`, registered by `bottom::install`). This is R13's closed list (ADR 0048).
//! Not here: logic of a feature → its feature folder; drawing → `shell/` or the feature; building blocks → `kit/`.
//!
//! The `Ws` handle is every signal of the window in one `Copy` handle. What
//! acts on them lives with the feature that owns it: opening, showing and
//! closing Log Spaces in `spaces/`, the Main View's columns and Views in
//! `view/`, the Open picker in `files/picker/`. Here: [`cmd`] (what every feature's `cmds.rs` builds), [`live`] (what a Live Log Space shows, read by lower folders), [`ids`] (the pages and
//! panels shown), [`toast`] (the status bar's note) and [`undo`] (⌘Z).

pub mod agent;
pub mod bottom;
pub mod cmd;
mod ids;
pub mod live;
mod toast;
mod undo;

pub use bottom::FpTab;
pub use ids::*;
pub use toast::*;
pub use undo::*;
// What the features own, under the names every file already uses (`use crate::ws::*`).
pub use crate::spaces::{Build, Plan, Removed, SharedSpace, Then, is_quiet, quietly, CONTENTS_LABELS, RULER_BUCKETS};
pub(crate) use crate::spaces::{note_unpacked, take_noted, unpack_note};
pub use crate::view::{Cols, ManualWidth, TabView, ViewCol, ViewRuns};

use crate::files::paths::{self as picker, Recent};
use crate::files::reading::Stats;
use crate::spaces::entry::{SpaceEntry, TabRef};
use nsh_core::element::ElementRef;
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
    pub spaces: Signal<Vec<SpaceEntry>>,
    pub tabs: Signal<Vec<TabRef>>,
    pub file: Signal<Option<SharedSpace>>,
    /// What `file` shows, as rows ([`Build`]). The same while a Live batch
    /// only adds rows at the end, so what reads it (a row on screen) is not
    /// drawn again for one; it reads `file` untracked.
    pub build: Memo<Option<Build>>,
    /// The key of the view `file` shows ([`Ws::view_key`]): its Log Space's id and the
    /// file of a File View. The same for every Live batch, so what only needs to know
    /// which view shows reads this, not `file`.
    pub shown_key: Memo<Option<(u64, Option<usize>)>>,
    pub next_id: Signal<u64>,
    pub stats: Signal<Option<Stats>>,
    pub shown_name: Signal<String>,
    pub status: Signal<String>,
    /// Unified determinate loading progress (`Some(0..=100)`) while unpacking / indexing.
    pub load_pct: Signal<Option<u8>>,
    /// The Open picker (⌘O), and its Recent list.
    pub pk: crate::files::picker::Picker,
    pub recent: Signal<Vec<Recent>>,
    pub open_menu: Signal<bool>,
    pub selected: Signal<Option<usize>>,
    /// Docks, panels and bars, toggled from the status bar and the view bar.
    pub left: Signal<Option<LeftPanel>>,
    pub side: Signal<bool>,
    pub panel: Signal<Panel>,
    pub focus_open: Signal<bool>,
    /// Go to time: the field.
    pub gt_q: Signal<String>,
    pub gt_field: ElementRef,
    /// What ⌘Z takes back, newest last.
    pub undo_stack: Signal<Vec<Undo>>,
    /// The short note in the status bar, if one shows.
    pub toast: Signal<Option<Toast>>,
    pub regex: Signal<bool>,
    pub cols: Signal<Cols>,
    /// How wide each column is, for the Column Headers and the rows of both
    /// views: the longest value it holds (`grid::col_widths`).
    pub(crate) widths: Signal<crate::view::grid::ColWidths>,
    /// What the width of the columns remembers while the window is open (not
    /// kept): the widest each Auto column has been, per Log Space.
    pub(crate) width_memo: Stored<crate::view::grid::WidthMemo>,
    /// Detected columns switched on in Columns (off by default), by key.
    pub det_cols: Signal<Vec<String>>,
    pub query: Signal<String>,
    pub time_from: Signal<String>,
    pub time_to: Signal<String>,
    /// The Parsed View's list (to scroll it).
    pub list: ElementRef,
    /// The Main View's horizontal scroll view (the header and the rows).
    pub hscroll: ElementRef,
    /// How wide the Main View's sideways scroll view is (its viewport).
    pub hscroll_w: Signal<f32>,
    /// Counts each Scope change and "Drop them now": the Main View's rows are
    /// drawn again, a line held outside the Scope now muted (or not) at once.
    pub scope_epoch: Signal<u64>,
    /// Counts each time the user shows a tab (a Log Space or its file, an
    /// Agent Tab): the tab strip brings the shown tab into sight then.
    pub tab_reveal: Signal<u64>,
    /// The open pages (tabs that are not Log Spaces), and the one shown: while
    /// one shows, the center is that page instead of the Log Space in `file`.
    pub pages: Signal<Vec<Page>>,
    pub page: Signal<Option<Page>>,
    /// The Compare tabs: their two sides, what they worked out, and the picker.
    pub cmp: crate::compare::Compares,
    /// The Device whose tab shows (None: a Log Space or another page). A memo,
    /// so the status bar and right dock (one per Device) are not made again on
    /// every change of page, only when the Device changes.
    pub shown_dev: Memo<Option<String>>,
    /// The Log Spaces sidebar: which spaces are collapsed.
    pub sb: crate::shell::left_dock::Sidebar,
    /// Search: its Matches (for the view, the ruler and the Focus Pane) and its error.
    pub search: crate::search::Search,
    /// Filter and Highlight Rules (the right dock's panels).
    pub fh: crate::filter::compute::FilterHl,
    /// Lines selected in the gutter, Bookmarks, Markers (`marks`).
    pub marks: crate::marks::Marks,
    /// The Command Palette (⌘K) and its registry of commands.
    pub palette: crate::palette::Palette,
    /// Settings and the Log Format editors.
    pub set: crate::settings::SettingsState,
    /// The Theme in use and its picker.
    pub theme: crate::settings::appearance::ThemeState,
    pub fmt: crate::formats::editor::FormatState,
    /// The Devices dock and the Device tabs.
    pub dev: crate::devices::Devs,
    /// The Focus Pane's Focus Tabs: their lines, Find, and the pane's gutter.
    pub fp: crate::focus::tabs::Fp,
    /// The Terminal of the log tab (`/` commands, `!` on a Device).
    pub term: crate::terminal::Term,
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
    /// [`Ws::user_view`]) or an Agent Tab's, mirrored into them while it
    /// shows ([`Ws::show_view`]).
    pub shown: Signal<ViewId>,
    /// Every Agent Tab's View (the user's is not listed: it is the window's).
    pub views: Signal<Vec<TabView>>,
    pub(crate) next_view: Signal<u32>,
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
        let file: Signal<Option<SharedSpace>> = signal(None);
        let live = crate::live::Live::new();
        let page: Signal<Option<Page>> = signal(None);
        let dev = crate::devices::Devs::new();
        Ws {
            root: Owner::current(),
            spaces: signal(Vec::new()),
            tabs: signal(Vec::new()),
            file,
            build: computed(move || file.with(|f| f.as_ref().map(SharedSpace::build))),
            shown_key: computed(move || file.with(|f| f.as_ref().map(|f| (f.id, f.part)))),
            next_id: signal(1),
            stats: signal(None),
            shown_name: signal(String::new()),
            status: signal(String::from("No Log Space")),
            load_pct: signal(None),
            pk: crate::files::picker::Picker::new(),
            recent: signal(picker::load_recent()),
            open_menu: signal(false),
            selected: signal(None),
            left: signal(Some(LeftPanel::Spaces)),
            side: signal(true),
            panel: signal(Panel::Filter),
            focus_open: signal(false),
            gt_q: signal(String::new()),
            gt_field: element_ref(),
            undo_stack: signal(Vec::new()),
            toast: signal(None),
            regex: signal(false),
            cols: signal(Cols::starting(true)),
            det_cols: signal(Vec::new()),
            widths: signal(crate::view::grid::ColWidths::default()),
            width_memo: stored(crate::view::grid::WidthMemo::default()),
            query: signal(String::new()),
            time_from: signal(String::new()),
            time_to: signal(String::new()),
            list: element_ref(),
            hscroll: element_ref(),
            hscroll_w: signal(0.0),
            scope_epoch: signal(0),
            tab_reveal: signal(0),
            pages: signal(Vec::new()),
            cmp: crate::compare::Compares::new(),
            page,
            shown_dev: computed(move || match page.get() {
                Some(Page::Device(n)) => Some(n),
                _ => None,
            }),
            sb: crate::shell::left_dock::Sidebar::new(),
            search: crate::search::Search::new(),
            fh: crate::filter::compute::FilterHl::new(),
            marks: crate::marks::Marks::new(),
            palette: crate::palette::Palette::new(crate::shell::registry::all()),
            set: crate::settings::SettingsState::new(),
            theme: crate::settings::appearance::ThemeState::new(),
            fmt: crate::formats::editor::FormatState::new(),
            dev,
            fp: crate::focus::tabs::Fp::new(),
            term: crate::terminal::Term::new(computed(move || crate::terminal::shell_devices(file, live.info(), dev.list))),
            cmds: crate::commands::Cmds::new(),
            ask: crate::spaces::ask::SpaceAsk::new(),
            share: crate::view::share::Share::new(),
            live,
            bottom: crate::bottom::Bottom::new(),
            hist: crate::search::history::Hist::new(),
            shown: signal(ViewId::USER),
            views: signal(Vec::new()),
            next_view: signal(1),
            groups: crate::spaces::agent_groups::Groups::new(),
            mirror: stored(None),
            user_key: stored(None),
        }
    }
}

impl Ws {
    /// Shows Settings on `page` (its tab opens if it is not open).
    pub fn open_settings(self, page: log_core::prefs::SetPage) {
        self.set.page.set(page);
        self.set.q.set(String::new());
        self.show_page(Page::Settings);
    }
}
