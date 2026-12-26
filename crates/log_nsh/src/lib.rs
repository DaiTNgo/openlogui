//! `log_nsh`: the log viewer's UI on Native Shell. One crate, vertical slices in a
//! layered modular monolith (`docs/adr/0048-*.md`); `use` goes down the layers only.
//!
//! - L4 `shell/`: the window frame (title bar, docks, status bar), page routing, the start page.
//! - L3 features, one folder per `CONTEXT.md` area:
//!   `spaces/` Log Spaces and tabs, `view/` the Main View (rows, ruler, view bar), `search/`,
//!   `filter/` (Filter, Scope), `highlight/`, `marks/` (selection, Markers, Bookmarks),
//!   `focus/` (Focus Tabs, Patterns), `inspector/`, `bottom/` (the Bottom View's layout),
//!   `terminal/`, `commands/` (Terminal Commands), `devices/`, `live/` (Live Log Spaces),
//!   `compare/`, `files/` (Open picker, index cache), `formats/` (Log Formats, Reader Plugins),
//!   `otel/`, `settings/`, `palette/` (Command Palette), `diagnostics/`, `mcp/` (MCP Server).
//! - L2 `ws/`: `Ws`, the handle of the window's state, with ids shared by features, Undo, Toast.
//! - L1 `kit/`: builders, icons, Tokens, themes, fonts, popovers, text layers, OS words.
//! - L0 `log_core`: everything that works without a window.
//!
//! Each folder's `mod.rs` says what belongs there. `App` below is the root component.

/// The app's name: the window's title (`main.rs`: the Dock, the window
/// list). It is the display name only: the crate, the binary and `name` in
/// `nsh.json` stay `log_nsh`.
pub const APP_NAME: &str = "openlogui";

// L4
mod shell;
// L3: features
pub mod spaces;
pub mod view;
mod search;
mod filter;
mod highlight;
mod marks;
mod focus;
mod inspector;
mod bottom;
mod terminal;
mod commands;
pub mod devices;
pub mod live;
mod compare;
pub mod files;
pub mod formats;
pub mod otel;
mod settings;
mod palette;
pub mod diagnostics;
pub mod mcp;
// L2
mod ws;
mod command;
// L1
pub mod kit;

use crate::kit::size;
use crate::kit::tokens::AppTheme;
use crate::ws::Ws;

use nsh_base::theme;
use nsh_core::desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes};
use nsh_core::element::desktop::{current_window, window as app_window};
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
    let prefs = log_core::prefs::Prefs::load();
    prefs.is_changed(log_core::prefs::ADB_PORT).then(|| prefs.number(log_core::prefs::ADB_PORT)).and_then(|n| u16::try_from(n).ok()).filter(|p| *p != 0)
}

fn settings_adb_program() -> Option<PathBuf> {
    let p = log_core::prefs::Prefs::load().choice(log_core::prefs::ADB_PROGRAM);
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
    kit::register_fonts();
    let w = Ws::new();
    // Unit tests of the MCP tools reach the window through a bridge.
    #[cfg(test)]
    mcp::cmds_testing::hook(w);
    // Every Shell's emulator: alacritty_terminal's engine, in the palette's colors (the page is light in any appearance).
    // The emulators run off the engine thread, so they read the Theme through a handle kept at `Palette::now`.
    let term_palette = kit::ansi::Shared::default();
    {
        let term_palette = term_palette.clone();
        provide_context(nsh_base::TerminalEmulatorFactory::new(move |size, scrollback| Box::new(kit::ansi::Lit::new(size, scrollback, term_palette.clone()))));
    }
    settings::apply_at_start(w);
    settings::appearance::apply_at_start(w);
    // After the first Theme: these read colors, which have no default.
    {
        let term_palette = term_palette.clone();
        effect(move || term_palette.set(kit::tokens::Palette::now()));
    }
    // The scroll bars' thumb color is CSS (a string made from the Palette): made again with each Theme.
    effect(move || {
        let p = kit::tokens::Palette::now();
        if p.has_theme() {
            untracked(|| kit::bars::install(&p));
        }
    });
    kit::install_drags();
    view::columns::install(w);
    let look = view::grid::look_key(w);

    // Search, the Filter and the Highlight Rules of the window's View; an
    // Agent Tab's View starts its own (`ws::View::new`).
    search::install(w, view::actions::user_view(w).into());
    w.hl.start(w);
    highlight::of_view::install_window_rules(w);
    spaces::highlights::save_when_changed(w);
    view::agent_groups::watch_tabs(w);
    view::filter_run::start_view(crate::view::actions::user_view(w), w);
    live::install(w);
    shell::device_asks::install(w);
    // Log Space dock and menu, the user's tab (mcp-parity 05): Commands for agents.
    live::space_group::register(w);
    // Tests of the MCP tools reach the window through a bridge of their own.
    #[cfg(feature = "testing")]
    mcp::rows::testing::install(w);
    #[cfg(feature = "testing")]
    mcp::view_testing::install(w);
    // Each column as wide as the user set it, else as its longest value, in
    // both views. What the lines give is shown once a frame at most.
    effect(move || view::grid::refresh_widths(w));
    // The Log Format of the shown Log Space changed (or another shows): a
    // column it no longer has forgets its switch; a new one shows (ADR-0022).
    effect(move || {
        let Some(fields) = w.file.with(|f| f.as_ref().map(|f| f.space.reading.fields.clone())) else { return };
        if w.vw.cols().with_untracked(|c| c.off.iter().any(|k| !fields.contains(k))) {
            w.vw.keep_cols_only(&fields);
        }
    });
    // The commands' shortcuts (⇧⌘P, ⌘O, ⌃G, ⌘I, ...) are bound by the
    // Command Palette's registry: `palette::palette_keys` below.
    on_key("escape", move |_| {
        if devices::add_dialog::escape_over(w) {
        } else if w.dev.adding().with_untracked(|a| a.is_some()) {
            // With no field focused the dialog's own Esc is not asked: this handler hears it first.
            devices::add_dialog::escape(w);
        } else if w.pk.open().get() {
            crate::files::picker::actions::close_picker(w);
        } else if crate::marks::actions::target(w).is_some() {
            crate::marks::actions::end_target(w);
        } else if !w.palette.open().get() && w.marks.lines().with(|v| !v.is_empty()) {
            // Esc lets go of the Line Selection.
            w.marks.select_lines(Vec::new());
        }
    });
    marks::keys(w);
    shell::keys::install(w);
    shell::tab_order::install(w);
    shell::close_many::install(w);
    shell::keep_worked::install(w);
    spaces::show::watch_left(w);
    focus::tabs::install(w, view::actions::user_view(w).into());
    search::history::install(w);
    // The Terminal Commands are read before the console binds their shortcuts.
    commands::watch(w);
    live::console::install(w);
    commands::install(w);
    marks::bookmarks::keep_lists(w);
    bottom::install(w);
    marks::bookmarks::add_command(w);
    view::share::install(w);
    marks::kept::install(w);
    // The Log Spaces and tabs kept at quit come back; the tab shown then is
    // read, unless a file from the command line is to show.
    // Before the saved Log Spaces are read: their files open through it.
    files::index_cache::install(w);
    compare::install(w);
    shell::start_spaces::install(w, open_path().is_none());
    // Tabs left keep their lines within the Warm Tab Budget (rule 44).
    live::warm::install(w);
    spaces::cleanup::install(w);
    // Files edited and not uploaded last time are kept; the rest of the edit folder goes.
    devices::edit::sweep(w);
    shell::damaged_files::install(w);
    devices::watch_tabs(w);
    // The MCP Server follows its settings (off by default).
    mcp::install(w);

    // The file from the command line opens as a new Log Space, after the kept
    // ones; a Static Log Space of just that file opens instead, if there is one.
    if let Some(path) = open_path() {
        crate::spaces::open::open_new_space(w, vec![path], None, Vec::new());
    }

    // Files the system opens the app with (Finder, Open With, a drop on the
    // icon) and a second launch (Windows/Linux, `singleInstance`) open as new
    // Log Spaces of this window. The file of the command line may come again
    // as the launch file: it opens once.
    install_open_files(w);
    let window = shell::main_window::MainWindow::new();
    window.install();
    shell::page_windows::install(w, window);
    // After every feature added its commands: the menu bar lists them.
    shell::app_menu::install(w, window);

    // Title bar on top; under it the left dock and the center, with the status bar
    // under both, and the right dock beside them all, down to the bottom.
    let main = move || {
        // The Log Space's view, or the page (Settings, a Log Format, a Device) shown over it.
        let log_view = move || {
            view()
                    .flex_1()
                    .min_h(px(0.0))
                    .child(view::bar::view_bar(w))
                    .child(
                        view()
                            .flex_1()
                            .min_h(px(0.0))
                            .flex_row()
                            .relative()
                            // Over the top of the rows (and the ruler's band): out of the flow.
                            .child(marks::bookmarks::target_strip(w, "target-strip"))
                            .child(view::grid::frame(
                                w,
                                view::grid::FrameIds { hscroll: "hscroll", columns: "columns", hbar: "hbar", hbar_label: "Scroll sideways", rows: Some("gridbox"), pane: view::columns::Pane::Main },
                                w.hscroll,
                                w.vw.hscroll_w_binding(),
                                move || crate::view::actions::line_count(w) as f32 * w.set.prefs().with(|p| crate::view::grid::row_h(p)),
                                dynamic(move || {
                                    // Density, Syntax Color and Value Colors draw the rows anew.
                                    look.get();
                                    view::grid::grid(w)
                                }),
                            ))
                            // The overview ruler starts under the Column Header (whose band goes on
                            // above it), beside the rows; the vertical bar lies over it. The pointer
                            // on it shows the Ruler Lens; a press on a Marker's stripe goes to it.
                            .child(
                                view()
                                    .h_full()
                                    .flex_none()
                                    .child(view().h(px(size::text_h(size::COL_HEADER_H))).flex_none().bg(theme().sidebar).border_l(px(1.0)).border_b(px(1.0)).border_color(theme().border).border_l_color(theme().line_soft()))
                                    .child(view::Lens::new().attach(w, view().flex_1().min_h(px(0.0)).relative().child(view::grid::ruler(w)).child(view::grid::bar(w.list, nsh_core::geometry::Axis::Vertical, "vbar", "Scroll lines")).child(view::grid::ruler_marker_hits(w)))),
                            ),
                    )
                    .child(shell::absent_note::absent_note(w))
                    .child(shell::bottom_view::bottom_view(w))
        };
        // What the center shows, as a memo: closing or moving a background tab
        // (it writes `tabs`) does not make the whole log view again, and what
        // each builder reads is not tracked here.
        #[derive(Clone, PartialEq)]
        enum Center {
            Page(ws::Page),
            Start,
            Log,
        }
        let what = computed(move || match w.page.get() {
            Some(p) => Center::Page(p),
            // No tab yet (or none left): the start page.
            None if w.tabs.with(|v| v.is_empty()) => Center::Start,
            None => Center::Log,
        });
        let center = view().flex_1().min_w(px(0.0)).child(shell::tab_bar(w)).child(dynamic(move || match what.get() {
            Center::Page(p) => untracked(|| shell::page_view(w, p)),
            Center::Start => untracked(|| shell::start_page(w)),
            Center::Log => untracked(|| log_view()),
        }));
        // A window too narrow for both docks draws only the one opened last.
        let left_on = computed(move || bottom::docks_shown(w).0);
        let right_hidden = computed(move || bottom::docks_hidden(w).1);
        view()
            .flex_1()
            .relative()
            .bg(theme().background)
            .text_color(theme().foreground)
            .child(shell::title(w))
            .child(
                view()
                    .flex_1()
                    .flex_row()
                    .min_h(px(0.0))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(view().flex_1().min_h(px(0.0)).flex_row().child(when(move || left_on.get(), move || shell::left_dock::left_dock(w))).child(center))
                            // Each tab has its own status bar and right dock: a Device tab's are its own.
                            .child(dynamic(move || match devices::shown(w) {
                                Some(n) => untracked(|| devices::status_bar::status_bar(w, n, None, shell::status_bar::toast_view(w, None).into_element())),
                                None => untracked(|| shell::status_bar(w)),
                            })),
                    )
                    .child(dynamic(move || match devices::shown(w) {
                        // A row, so the dock inside keeps the full height.
                        Some(n) => untracked(|| view().flex_none().flex_row().child(when(move || !right_hidden.get(), move || devices::right_dock(w, n.clone(), move |v| v.w(move || px(bottom::dock_w(w, false))).child(bottom::dock_splitter(w, false)))))),
                        None => untracked(|| view().flex_none().flex_row().child(when(move || !right_hidden.get(), move || shell::right_dock::right_dock(w)))),
                    })),
            )
            // The Bottom View's drop places while a ⋮⋮ is held, and the parts in windows of their own.
            .child(kit::drag_cursor())
            .child(shell::bottom_view::windows(w))
            .child(live::open_picker::picker_overlay(w))
            .child(compare::picker::overlay(w))
            .child(devices::add_dialog::overlay(w))
            .child(devices::name_dialog::overlay(w))
            .child(commands::new_dialog::overlay(w))
            .child(commands::set_dialog::overlay(w, None))
            .child(commands::variables::overlay(w))
            .child(commands::cmd_menu::overlay(w, None))
            .child(devices::test_questions(w, None))
            .child(live::follow_browser::overlay(w))
            .child(spaces::ask::overlay(w, shell::space_menu::ASKS))
            .child(view::share::copy_overlay(w))
            .child(view::share::paste_overlay(w))
            .child(live::edit::overlay(w))
            .child(live::logcat_overlay(w))
            .child(live::ui::sign_in_overlay(w))
            // Files or folders dropped anywhere on the window open as a new Log Space.
            .on_file_drop(move |e: &nsh_core::element::FileDropEvent| crate::spaces::actions::drop_files(w, e))
    };
    // A new Theme builds the window again (nsh reads a color when it builds an
    // element); the Command Palette and the theme list stay, so their field
    // keeps the keys while a theme is previewed.
    // `set_tokens` is an action: it lands after the first build, and until then the Tokens are nsh's default theme,
    // which has none of the app's own tokens. Nothing that reads them is built before; `ready` turns true once.
    let ready = computed(move || kit::tokens::landed());
    let content_ready = move || {
        view()
            .flex_1()
            .relative()
            // The text of the overlays outside `main` (the Command Palette, the theme list).
            .text_color(move || theme().foreground)
            .child(dynamic(move || {
                // `set_tokens` or an appearance flip rebuilds the window; a Data Font change has its own signal,
                // and what is worked out from text follows its size (the system's, or the Interface Text Size).
                w.theme.font_generation().get();
                kit::data_font::scale();
                kit::tokens::track();
                untracked(main)
            }))
            .child(palette::palette_overlay(w))
            .child(settings::appearance::theme_overlay(w))
            .child(settings::font_overlay(w))
            .child(palette::palette_keys(w))
            .child(view::share::keys(w))
            .child(view::line_keys(w))
    };
    let content = move || {
        let this = current_window();
        effect(move || window.opened(this.clone()));
        dynamic(move || if ready.get() { untracked(content_ready) } else { view() })
    };
    // Read again when the text size changes: the system's controls keep the middle of the title bar.
    let attrs = move || {
        let mut bar = TitleBarOptions::default();
        bar.style = TitleBarStyle::Hidden;
        bar.height = Some(px(size::text_h(size::TITLE_BAR_H)));
        let mut attrs = WindowAttributes::default();
        attrs.title_bar = Some(bar);
        attrs.min_size = Some(Some(size(px(size::WINDOW_MIN_W), px(size::WINDOW_MIN_H))));
        attrs
    };
    app_window()
        .id("main")
        .attributes(attrs)
        .open(move || window.is_open())
        .on_open_change(move |_| window.closed())
        .content(content)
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
                crate::spaces::actions::open_paths(w, paths);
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
                crate::spaces::actions::open_paths(w, paths);
            }
        }
    }));
}
