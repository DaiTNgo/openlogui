//! The log viewer's UI in Rust on Native Shell (task 4.1 of the openspec
//! change `migrate-to-native-shell`): the workspace of the redesign canvas
//! ("01b · Workspace", its Log tab): Static Log Spaces of local files, each
//! one tab, its files merged by timestamp (`log_core`'s space view) into one
//! `virtual_list`, with a SOURCE column when there is more than one file.
//!
//! Layout: the app's own title bar (the system's is hidden) across the top.
//! Under it, on the left, the left dock (Log Spaces / Devices / Commands) and
//! the center (tab bar; view bar with Search and Go to time; the Parsed View
//! with its overview ruler; the Bottom View under it, `bottom`),
//! with the status bar under both. On the right, the right dock runs the full
//! height from the title bar to the bottom, as in Zed: one panel at a time
//! (Filter / Highlights / Columns), each with a head line of its name and
//! summary, and a footer in line with the status bar whose buttons pick the
//! panel or hide the dock; while it is hidden, a button at the end of the
//! status bar shows it again.
//!
//! Open files (⌘O, or the left dock's button) shows the app's own picker:
//! Recent spaces, then folders to browse with ticks, a typed file or glob, a
//! sentence saying what Open will do (a new space, or into an open one), and
//! "Browse this Mac…" for the system's dialog. Servers come with the Devices
//! dock. A file named on the command line opens as the first space.
//!
//! The gutter selects whole lines (click, drag, Shift-click, ⌘-click); B
//! bookmarks them, ⇧B adds them to the last Bookmark, and the Focus Pane's
//! Bookmarks tab shows the cards. Text selected in a cell takes a Marker (M)
//! or is highlighted everywhere (H). ⌘Z takes back any of these and Go to
//! time (`marks`, `bookmarks`).
//!
//! The Terminal (⌃`, `terminal`) runs `/` commands and `!` shell commands
//! on a Device, and says how many lines each caused. The Bottom View
//! (`bottom`, ⌘J) has four groups of tabs: Focus Tabs, Bookmarks, the
//! Terminal (on a Live Log Space) and the Inspector (⌘I); any part can sit
//! on the Left or Right of it or open in a window of its own. It starts
//! hidden on each opening of a Log Space.
//!
//! Go to time (⌃G) jumps to the first line at or after a clock or `-15m`, with
//! Undo in the status bar. Search (`search`) paints its Matches in the view,
//! marks them on the ruler and moves between them with ↑↓ / Enter. Filter
//! conditions, Highlight rules, the Devices list and the Focus Tab's lines are drawn but not wired: no screen
//! behind them is ported yet. Columns, the docks and the Inspector work.
//!
//! Modules: `state` holds every signal of the window in one `Copy` handle
//! (`Ws`) and the actions on it; each part of the layout is a function of a
//! `Ws` in its own module (`title`, `left_dock`, `tab_bar`, `view_bar`,
//! `grid`, `inspector`, `bottom`, `right_dock`, `focus_pane`, `status_bar`,
//! `picker_ui`, `palette_ui`); `kit` has the palette, icons and small builders. `file`,
//! `space` and `picker` are the non-UI parts (reading, merging, listing).

/// The app's name: the window's title (`main.rs`) and the title bar's
/// first crumb when no `.logviewer/` names a Project (`title`). It is the
/// display name only: the crate, the binary and `name` in `nsh.json` stay
/// `log_nsh`.
pub const APP_NAME: &str = "openlogui";

pub use diagnostics::activity;
/// Copy as one file: a Live Log Space's held lines in one file, and its `.sources` companion.
pub use live::copy_one_file;
pub mod compare;
pub use log_core::device;
pub use files::reading as file;
pub mod formats;
/// Highlight Templates now live in `log_core`; this keeps the old path and adds what needs the Theme.
pub mod hl_template {
    pub use log_core::hl_template::*;

    /// [`SpaceHighlights`] for the Theme in use.
    pub trait SpaceHighlightsExt {
        /// [`SpaceHighlights::effective`] for the Theme in use.
        fn effective_now(&self, store: &crate::hl_template_store::HighlightTemplateStore) -> Vec<log_core::hl_rule::Rule>;
    }

    impl SpaceHighlightsExt for SpaceHighlights {
        fn effective_now(&self, store: &crate::hl_template_store::HighlightTemplateStore) -> Vec<log_core::hl_rule::Rule> {
            self.effective(store, crate::colors::tone())
        }
    }
}
pub use log_core::hl_template_store;
pub use highlight::panel as hl_ui;
/// The rules of a Live Log Space that follows several Devices (names, status text, Clock Offset text, Terminal Device), apart from the window.
pub use log_core::live::sources as live_sources;
pub mod mcp;
pub mod otel;
pub use otel::traces as otel_tab;
pub use focus::patterns as patterns_tab;
pub use files::paths as picker;
pub use formats::plugins;
pub(crate) use formats::plugins_page as plugins_ui;
pub use settings::prefs;
#[doc(hidden)]
pub use diagnostics::probe;
/// The Theme's colors as nsh Tokens (tickets 14, 20 of `.scratch/tailwind-builders`).
pub use kit::themes;
pub use kit::tokens;
pub(crate) use kit::colors;
/// The waiting words of a tab whose file is not there yet.
pub use spaces::waiting as program_log;
/// Changing the Row Order of a Log Space and the direction of a Rotation Chain's numbers (openspec `row-order`).
pub use spaces::row_order;
pub use spaces::timeline as space;
/// Agent Tabs' Views reached from tests (`tests/agent_tab_views.rs`).
#[cfg(feature = "testing")]
#[doc(hidden)]
pub use view::testing as view_testing;

pub(crate) use spaces::actions;
pub(crate) use mcp::agent_groups as agent_group;
pub(crate) use kit::ansi;
use log_core::files::archives;
pub(crate) use filter::compute as filter_hl;
pub(crate) use marks::bookmarks;
pub(crate) use marks::export as bookmarks_image;
mod bottom;
pub(crate) use files::cache_move;
mod commands;
mod diagnostics;
use log_core::files::config_file;
pub(crate) use files::disk_sweep;
use log_core::duration_fmt;
pub(crate) use focus::tabs as focus_pane;
pub(crate) use kit::fonts;
pub(crate) use highlight::format_templates as format_templates_ui;
pub(crate) use view::grid;
pub(crate) use search::history;
pub(crate) use files::index_cache;
mod inspector;
pub(crate) use marks::kept as kept_bookmarks;
mod kit;
pub(crate) use kit::overlay as overlay_kit;
pub(crate) use kit::text_layers as layers;
pub(crate) use view::share as view_share;
pub(crate) use shell::left_dock;
mod live;
mod marks;
pub(crate) use kit::os_words;
pub use live::follow_browser;
pub(crate) use palette::cmds as more_cmds;
pub(crate) use formats::editor as log_format_ui;
pub(crate) use shell::page;
pub(crate) use diagnostics::perf_monitor;
pub(crate) use inspector::pretty;
pub(crate) use palette::args as cmd_args;
pub(crate) use palette::ctx as cmd_ctx;
pub(crate) use view::columns as col_resize;
mod palette;
pub(crate) use palette as palette_ui;
mod devices;
/// Edit… of Device Files, for the tests (`set_opener`, `set_timing`, `edit_path`).
pub use devices::edit as device_edit;
pub(crate) use files::picker as picker_ui;
pub(crate) use shell::right_dock;
pub use log_core::saved_scope_store;
pub use filter::scope as scope_ui;
pub(crate) use view::ruler;
pub(crate) use view::ruler_lens;
pub(crate) use spaces::entry as saved;
pub(crate) use shell::start;
mod search;
pub(crate) use spaces::ask as space_ask;
pub(crate) use spaces::cmds as space_cmds;
pub(crate) use spaces::cleanup as space_cleanup;
mod settings;
pub(crate) use settings::cmds as settings_cmds;
mod ws;
pub(crate) use ws as state;
pub(crate) use shell::status_bar;
pub(crate) use spaces::tab_bar;
pub(crate) use settings::appearance as theme_ui;
pub(crate) use settings::font_picker as font_ui;
pub(crate) use terminal::input as term_input;
pub(crate) use terminal::shell as term_shell;
mod terminal;
pub(crate) use inspector::time_band as time_delta;
pub(crate) use shell::title;
pub(crate) use view::bar as view_bar;
pub(crate) use view::nav as view_nav;
pub(crate) use view::cmds as view_cmds;
pub(crate) use spaces::warm;
mod shell;
mod spaces;
mod view;
mod filter;
mod highlight;
mod focus;
mod files;

pub use crate::grid::ROW_H;
pub use crate::state::{Cols, SharedSpace};

use crate::kit::size;
use nsh_base::theme;
use crate::state::Ws;
use nsh_core::desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes};
use nsh_core::element::desktop::window as app_window;
use nsh_core::prelude::*;
use std::path::PathBuf;
use std::sync::Mutex;

static OPEN_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The file the root component opens (the first command line argument).
pub fn set_open_path(path: Option<PathBuf>) {
    *OPEN_PATH.lock().unwrap() = path;
}

fn open_path() -> Option<PathBuf> {
    OPEN_PATH.lock().unwrap().clone()
}

fn settings_adb_port() -> Option<u16> {
    let prefs = prefs::Prefs::load();
    prefs.is_changed(prefs::ADB_PORT).then(|| prefs.number(prefs::ADB_PORT)).and_then(|n| u16::try_from(n).ok()).filter(|p| *p != 0)
}

fn settings_adb_program() -> Option<PathBuf> {
    let p = prefs::Prefs::load().choice(prefs::ADB_PROGRAM);
    (!p.trim().is_empty()).then(|| PathBuf::from(p.trim()))
}

/// The app's UI set (`nsh.json` `"rust"`): what a TSX entry may import.
#[native_module("log-nsh/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// The app's root component: the state of the window, its keys, and its layout.
/// Each part of the layout is a module, a function of the state ([`Ws`]).
#[component]
pub fn App() -> impl IntoElement {
    log_core::par::init_pool();
    // The core reads the ADB settings through these (it has no Settings of its own).
    log_core::device::adb::set_settings(settings_adb_port, settings_adb_program);
    // IBM Plex, built in: before any text is measured.
    fonts::register();
    let w = Ws::new();
    // Unit tests of the MCP tools reach the window through a bridge.
    #[cfg(test)]
    mcp::cmds::testing::hook(w);
    // Every Shell's emulator: nsh's own, in the palette's colors (the page is light in any appearance).
    // The emulators run off the engine thread, so they read the Theme through a handle kept at `Palette::now`.
    let term_palette = ansi::Shared::default();
    {
        let term_palette = term_palette.clone();
        provide_context(nsh_base::TerminalEmulatorFactory::new(move |size, scrollback| Box::new(ansi::Lit::new(size, scrollback, term_palette.clone()))));
    }
    settings::apply_at_start(w);
    perf_monitor::apply_at_start(&w.set.prefs.get_untracked());
    theme_ui::apply_at_start(w);
    // After the first Theme: these read colors, which have no default.
    {
        let term_palette = term_palette.clone();
        effect(move || term_palette.set(tokens::Palette::now()));
    }
    // The scroll bars' thumb color is CSS (a string made from the Palette): made again with each Theme.
    effect(move || {
        let p = tokens::Palette::now();
        if p.has_theme() {
            untracked(|| kit::bars::install(&p));
        }
    });
    col_resize::install(w);
    let look = grid::look_key(w);

    // Search, the Filter and the Highlight Rules of the window's View; an
    // Agent Tab's View starts its own (`state::View::new`).
    search::install(w);
    w.fh.start(w);
    live::install(w);
    // Tests of the MCP tools reach the window through a bridge of their own.
    #[cfg(feature = "testing")]
    mcp::rows::testing::install(w);
    #[cfg(feature = "testing")]
    view_testing::install(w);
    // Each column as wide as the user set it, else as its longest value, in
    // both views. What the lines give is shown once a frame at most.
    effect(move || grid::refresh_widths(w));
    // The Log Format of the shown Log Space changed (or another shows): a
    // column it no longer has forgets its switch; a new one shows (ADR-0022).
    effect(move || {
        let Some(fields) = w.file.with(|f| f.as_ref().map(|f| f.space.reading.fields.clone())) else { return };
        if w.cols.with_untracked(|c| c.off.iter().any(|k| !fields.contains(k))) {
            w.cols.update(|c| c.keep_only(&fields));
        }
    });
    // The commands' shortcuts (⌘K, ⌘O, ⌃G, ⌘I, ...) are bound by the
    // Command Palette's registry: `palette_ui::palette_keys` below.
    on_key("escape", move |_| {
        // A Column Resize Handle held: Esc only lets go of it, nothing is set.
        if col_resize::cancel() {
            return;
        }
        if w.pk.open.get() {
            w.close_picker();
        } else if w.target().is_some() {
            w.end_target();
        } else if !w.palette.open.get() && w.marks.lines.with(|v| !v.is_empty()) {
            // Esc lets go of the Line Selection.
            w.marks.lines.set(Vec::new());
        }
    });
    marks::keys(w);
    more_cmds::install(w);
    focus_pane::install(w);
    history::install(w);
    terminal::install(w);
    commands::install(w);
    bottom::install(w);
    view_share::install(w);
    kept_bookmarks::install(w);
    // The Log Spaces and tabs kept at quit come back; the tab shown then is
    // read, unless a file from the command line is to show.
    // Before the saved Log Spaces are read: their files open through it.
    index_cache::install(w);
    compare::install(w);
    saved::install(w, open_path().is_none());
    // Tabs left keep their lines within the Warm Tab Budget (rule 44).
    warm::install(w);
    space_cleanup::install(w);
    // Files edited and not uploaded last time are kept; the rest of the edit folder goes.
    devices::edit::sweep(w);
    // The MCP Server follows its settings (off by default).
    mcp::install(w);

    // The file from the command line opens as a new Log Space, after the kept
    // ones; a Static Log Space of just that file opens instead, if there is one.
    if let Some(path) = open_path() {
        w.open_new_space(vec![path], None, Vec::new());
    }

    // Files the system opens the app with (Finder, Open With, a drop on the
    // icon) and a second launch (Windows/Linux, `singleInstance`) open as new
    // Log Spaces of this window. The file of the command line may come again
    // as the launch file: it opens once.
    install_open_files(w);

    // Title bar on top; under it the left dock and the center, with the status bar
    // under both, and the right dock beside them all, down to the bottom.
    let main = move || {
        // The Log Space's view, or the page (Settings, a Log Format, a Device) shown over it.
        let log_view = move || {
            view()
                    .flex_1()
                    .min_h(px(0.0))
                    .child(view_bar::view_bar(w))
                    .child(
                        view()
                            .flex_1()
                            .min_h(px(0.0))
                            .flex_row()
                            .relative()
                            // Over the top of the rows (and the ruler's band): out of the flow.
                            .child(bookmarks::target_strip(w, "target-strip"))
                            .child(grid::frame(
                                w,
                                grid::FrameIds { hscroll: "hscroll", columns: "columns", hbar: "hbar", hbar_label: "Scroll sideways", rows: Some("gridbox"), pane: col_resize::Pane::Main },
                                w.hscroll,
                                w.hscroll_w,
                                move || w.line_count() as f32 * w.set.prefs.with(|p| p.row_h()),
                                dynamic(move || {
                                    // Density, Syntax Color and Value Colors draw the rows anew.
                                    look.get();
                                    grid::grid(w)
                                }),
                            ))
                            // The overview ruler starts under the Column Header (whose band goes on
                            // above it), beside the rows; the vertical bar lies over it. The pointer
                            // on it shows the Ruler Lens; a press on a Marker's stripe goes to it.
                            .child(
                                view()
                                    .h_full()
                                    .flex_none()
                                    .child(view().h(px(size::COL_HEADER_H)).flex_none().bg(theme().sidebar).border_b(px(1.0)).border_color(theme().border))
                                    .child(ruler_lens::Lens::new().attach(w, view().flex_1().min_h(px(0.0)).relative().child(grid::ruler(w)).child(grid::bar(w.list, nsh_core::geometry::Axis::Vertical, "vbar", "Scroll lines")).child(grid::ruler_marker_hits(w)))),
                            ),
                    )
                    .child(bottom::bottom_view(w))
        };
        // What the center shows, as a memo: closing or moving a background tab
        // (it writes `tabs`) does not make the whole log view again, and what
        // each builder reads is not tracked here.
        #[derive(Clone, PartialEq)]
        enum Center {
            Page(state::Page),
            Start,
            Log,
        }
        let what = computed(move || match w.page.get() {
            Some(p) => Center::Page(p),
            // No tab yet (or none left): the start page.
            None if w.tabs.with(|v| v.is_empty()) => Center::Start,
            None => Center::Log,
        });
        let center = view().flex_1().min_w(px(0.0)).child(tab_bar::tab_bar(w)).child(dynamic(move || match what.get() {
            Center::Page(p) => untracked(|| page::page_view(w, p)),
            Center::Start => untracked(|| start::start_page(w)),
            Center::Log => untracked(|| log_view()),
        }));
        view()
            .flex_1()
            .relative()
            .bg(theme().background)
            .text_color(theme().foreground)
            .child(title::title(w))
            .child(
                view()
                    .flex_1()
                    .flex_row()
                    .min_h(px(0.0))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(view().flex_1().min_h(px(0.0)).flex_row().child(when(move || w.left.get().is_some(), move || left_dock::left_dock(w))).child(center))
                            // Each tab has its own status bar and right dock: a Device tab's are its own.
                            .child(dynamic(move || match devices::shown(w) {
                                Some(n) => untracked(|| devices::tab::status_bar(w, n)),
                                None => untracked(|| status_bar::status_bar(w)),
                            })),
                    )
                    .child(dynamic(move || match devices::shown(w) {
                        // A row, so the dock inside keeps the full height.
                        Some(n) => untracked(|| view().flex_none().flex_row().child(devices::files::right_dock(w, n))),
                        None => untracked(|| view().flex_none().flex_row().child(right_dock::right_dock(w))),
                    })),
            )
            // The Bottom View's drop places while a ⋮⋮ is held, and the parts in windows of their own.
            .child(bottom::grab_cursor(w))
            .child(col_resize::cursor_overlay())
            .child(bottom::windows(w))
            .child(picker_ui::picker_overlay(w))
            .child(compare::picker::overlay(w))
            .child(devices::add_dialog::overlay(w))
            .child(follow_browser::overlay(w))
            .child(space_ask::overlay(w))
            .child(view_share::copy_overlay(w))
            .child(view_share::paste_overlay(w))
            .child(live::edit::overlay(w))
            .child(live::logcat_edit::overlay(w))
            .child(live::ui::sign_in_overlay(w))
            // Files or folders dropped anywhere on the window open as a new Log Space.
            .on_file_drop(move |e: &nsh_core::element::FileDropEvent| w.drop_files(e))
    };
    // A new Theme builds the window again (nsh reads a color when it builds an
    // element); the Command Palette and the theme list stay, so their field
    // keeps the keys while a theme is previewed.
    // `set_tokens` is an action: it lands after the first build, and until then the Tokens are nsh's default theme,
    // which has none of the app's own tokens. Nothing that reads them is built before; `ready` turns true once.
    let ready = computed(move || tokens::landed());
    let content_ready = move || {
        view()
            .flex_1()
            .relative()
            // The text of the overlays outside `main` (the Command Palette, the theme list).
            .text_color(move || theme().foreground)
            .child(dynamic(move || {
                // `set_tokens` or an appearance flip rebuilds the window; a Data Font change has its own signal.
                w.theme.font_generation.get();
                tokens::track();
                untracked(main)
            }))
            .child(palette_ui::palette_overlay(w))
            .child(theme_ui::theme_overlay(w))
            .child(font_ui::font_overlay(w))
            .child(palette_ui::palette_keys(w))
            .child(view_share::keys(w))
    };
    let content = move || dynamic(move || if ready.get() { untracked(content_ready) } else { view() });
    let mut bar = TitleBarOptions::default();
    bar.style = TitleBarStyle::Hidden;
    bar.height = Some(px(size::TITLE_BAR_H));
    let mut attrs = WindowAttributes::default();
    attrs.title_bar = Some(bar);
    app_window().id("main").attributes(attrs).content(content)
}

/// Opens the files the system hands the running app: `next_open_files` and
/// the arguments of a second launch (`next_second_instance`).
fn install_open_files(w: Ws) {
    w.root.run(|| spawn(async move {
        // The command line's file is open already: its echo from the system is skipped once.
        let mut skip = open_path();
        loop {
            let mut paths = nsh_core::element::next_open_files().await;
            if let Some(first) = skip.take() {
                paths.retain(|p| *p != first);
            }
            if !paths.is_empty() {
                w.open_paths(paths);
            }
        }
    }));
    w.root.run(|| spawn(async move {
        loop {
            let second = nsh_core::element::next_second_instance().await;
            let cwd = PathBuf::from(&second.cwd);
            let paths = second
                .args
                .iter()
                .filter(|a| !a.starts_with('-'))
                .map(|a| {
                    let p = PathBuf::from(a);
                    if p.is_absolute() || second.cwd.is_empty() { p } else { cwd.join(p) }
                })
                .collect::<Vec<_>>();
            if !paths.is_empty() {
                w.open_paths(paths);
            }
        }
    }));
}
