//! The macOS menu bar, made from the Command Palette's commands (ADR-0053: the Keymap gives the Shortcuts).
//!
//! [`MENUS`] says only which Command is where. Its name, its Shortcut, whether it can run and whether it is on come
//! from the `Command` in `Palette`: some are added when the window starts, so `registry.rs` does not have them all.
//!
//! One key press runs its Command once: nsh's key monitor asks the app's keys (`palette_keys`) before AppKit asks the
//! menu, and a key they took never reaches it. The menu hears only what they let through, which is why
//! `palette::menu_stroke` leaves out the keys a text field uses.

use super::main_window::MainWindow;
use crate::palette::{here, menu_stroke, run_on_shown};
use crate::ws::*;
use nsh_core::desktop::MenuRole as R;
use nsh_core::element::desktop::{MenuItem, set_application_menu};
use nsh_core::platform::Os;
use nsh_core::prelude::*;

/// A place in a menu.
enum Entry {
    /// A Command by its id, under its own title.
    Cmd(&'static str),
    /// A Command under a name of the menu's own: its title leans on its group, which the menu does not show, or it
    /// switches something on and off and the check says which.
    Named(&'static str, &'static str),
    /// A standard item, which macOS names and carries out.
    Role(R),
    Line,
    Sub(&'static str, &'static [Entry]),
}

use Entry::{Cmd, Line, Named, Role, Sub};

const MENUS: &[(&str, &[Entry])] = &[
    // macOS writes the app's name over this one.
    (crate::APP_NAME, &[
        Role(R::About),
        Line,
        Named("workspace.open_settings", "Settings…"),
        Cmd("workspace.open_keymap"),
        Line,
        Role(R::Hide),
        Role(R::HideOthers),
        Role(R::ShowAll),
        Line,
        Role(R::Quit),
    ]),
    ("File", &[
        Cmd("workspace.open"),
        Cmd("workspace.quick_connect"),
        Cmd("devices.follow_logcat"),
        Cmd("workspace.follow_browser"),
        Line,
        Named("log_space.rename", "Rename Log Space…"),
        Named("log_space.add_files", "Add Files to Log Space…"),
        Cmd("log_space.reload"),
        Line,
        Cmd("workspace.close_tab"),
        Cmd("workspace.close_other_tabs"),
        Cmd("workspace.close_all_tabs"),
    ]),
    // Undo is the role's, not `edit.undo`: ⌘Z in a text field takes back typing.
    ("Edit", &[
        Role(R::Undo),
        Role(R::Redo),
        Line,
        Role(R::Cut),
        Role(R::Copy),
        Role(R::Paste),
        Role(R::SelectAll),
        Line,
        Sub("Find", &[
            Cmd("search.find"),
            Named("focus_pane.find", "Find in Bottom View"),
            Cmd("search.next_match"),
            Cmd("search.prev_match"),
            Named("search.regex", "Use Regex"),
        ]),
    ]),
    ("View", &[
        Named("command_palette.toggle", "Command Palette…"),
        Line,
        Cmd("sidebar.toggle_left"),
        Cmd("sidebar.toggle_right"),
        Named("focus_pane.toggle", "Bottom View"),
        Named("terminal.toggle", "Terminal"),
        Named("inspector.toggle", "Inspector"),
        Line,
        Sub("Appearance", &[
            Cmd("appearance.system"),
            Cmd("appearance.light"),
            Cmd("appearance.dark"),
            Line,
            Named("theme.select", "Select Theme…"),
        ]),
        Line,
        Cmd("view.zoom_in"),
        Cmd("view.zoom_out"),
        Cmd("view.zoom_reset"),
        Line,
        Role(R::ToggleFullScreen),
    ]),
    ("Go", &[
        Cmd("navigate.go_to_time"),
        Line,
        Cmd("navigate.next_error"),
        Cmd("navigate.prev_error"),
        Cmd("navigate.next_warning"),
        Cmd("navigate.prev_warning"),
        Cmd("navigate.next_bookmark"),
        Cmd("navigate.prev_bookmark"),
        Cmd("navigate.next_marker"),
        Cmd("navigate.prev_marker"),
        Cmd("navigate.next_break"),
        Cmd("navigate.prev_break"),
        Line,
        Cmd("workspace.next_tab"),
        Cmd("workspace.prev_tab"),
    ]),
    ("Log", &[
        Cmd("panel.scope"),
        Cmd("panel.filter"),
        Cmd("panel.columns"),
        Cmd("panel.highlights"),
        Line,
        Named("bookmark.add_lines", "Add Bookmark"),
        Named("marker.add", "Add Marker"),
        Named("highlight.color", "Highlight Color…"),
        Line,
        Named("filter.pause", "Pause Filter"),
        Named("filter.clear_all", "Clear Filter"),
        Line,
        Cmd("live.follow"),
        Named("live.pause", "Pause Live Log"),
        Named("live.clear", "Clear Live Log"),
    ]),
    ("Window", &[Role(R::Minimize), Role(R::Zoom), Line, Cmd("workspace.tab_window"), Line, Role(R::Close)]),
    ("Help", &[Cmd("diagnostics.save")]),
];

/// What opens something: works with the window closed or minimized too, and shows it first.
const OPENS: &[&str] = &[
    "workspace.open",
    "workspace.quick_connect",
    "devices.follow_logcat",
    "workspace.follow_browser",
    "workspace.open_settings",
    "workspace.open_keymap",
];

/// Where the window is. The menu stays without it, and hears the keys the window would have taken.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    in_sight: bool,
    has_keys: bool,
}

impl Place {
    /// Out of sight only what brings the window back can run: ⌘W must not close a tab nobody sees.
    fn runs(self, id: &str) -> bool {
        self.in_sight || OPENS.contains(&id)
    }

    /// A Bottom View window of its own leaves the app's keys alone, as before the menu bar.
    fn has_strokes(self, id: &str) -> bool {
        self.has_keys || (!self.in_sight && OPENS.contains(&id))
    }
}

/// What the menu bar shows of an [`Entry`] now. The bar is made again only when this changes, not at each new line.
#[derive(Clone, PartialEq)]
enum Shown {
    Item { id: &'static str, label: String, stroke: Option<String>, enabled: bool, checked: Option<bool> },
    Role(R),
    /// The window's Close, and its key: ⌘W is Close Tab (ADR-0053), so None, macOS's own ⌘W, only while the menu
    /// has no Close Tab key.
    Close(Option<&'static str>),
    Line,
    Sub(&'static str, Vec<Shown>),
}

/// Whether the Command `id` is on (tracked); None: it is not an on/off one.
fn checked(w: Ws, c: &crate::palette::Command) -> Option<bool> {
    match c.id.strip_prefix("appearance.") {
        // Three commands of one choice: the one in use.
        Some(choice) => Some(w.set.prefs().with(|p| p.choice(log_core::prefs::APPEARANCE) == choice)),
        None => c.on.map(|on| on(w)),
    }
}

/// `entries` as they are now (tracked). A Command the palette does not have is left out.
fn shown(w: Ws, place: Place, entries: &[Entry]) -> Vec<Shown> {
    let at = here(w, w.shown.get());
    let item = |id: &'static str, name: Option<&'static str>| {
        let c = w.palette.commands().with(|v| v.iter().find(|c| c.id == *id).cloned())?;
        Some(Shown::Item {
            id,
            label: name.map_or_else(|| c.title.to_string(), str::to_string),
            stroke: menu_stroke(w.palette, &c).filter(|_| place.has_strokes(id)),
            // The palette does not list the Command that opens it, so `allows` refuses that one.
            enabled: place.runs(id) && (id == "command_palette.toggle" || at.allows(&c).is_ok()),
            checked: checked(w, &c),
        })
    };
    entries
        .iter()
        .filter_map(|e| match e {
            Cmd(id) => item(*id, None),
            Named(id, name) => item(*id, Some(*name)),
            Role(R::Close) => Some(Shown::Close(place.has_keys.then_some("mod+shift+w"))),
            Role(r) => Some(Shown::Role(*r)),
            Line => Some(Shown::Line),
            Sub(name, inside) => Some(Shown::Sub(*name, shown(w, place, inside))),
        })
        .collect()
}

/// Runs the Command `id` as its Shortcut does. Under the window's owner: what it starts outlives this menu bar, which
/// is made again as soon as the Command changes what it shows.
fn choose(w: Ws, window: MainWindow, id: &'static str) {
    let c = w.palette.commands().with_untracked(|v| v.iter().find(|c| c.id == *id).cloned());
    if let Some(c) = c {
        w.root.run(|| {
            if OPENS.contains(&id) {
                window.show();
            }
            run_on_shown(w, &c);
        });
    }
}

fn items(w: Ws, window: MainWindow, entries: Vec<Shown>) -> Vec<MenuItem> {
    entries
        .into_iter()
        .map(|e| match e {
            Shown::Item { id, label, stroke, enabled, checked } => {
                let mut item = MenuItem::new(label).disabled(!enabled).on_select(move || choose(w, window, id));
                if let Some(s) = stroke {
                    item = item.shortcut(&s);
                }
                match checked {
                    Some(on) => item.checked(on),
                    None => item,
                }
            }
            Shown::Close(key) => {
                let close = MenuItem::role(R::Close).label("Close Window");
                match key {
                    Some(key) => close.shortcut(key),
                    None => close,
                }
            }
            Shown::Role(r) => MenuItem::role(r),
            Shown::Line => MenuItem::separator(),
            Shown::Sub(name, inside) => MenuItem::submenu(name, items(w, window, inside)),
        })
        .collect()
}

/// Sets the menu bar and keeps it as the window is. macOS only: the title bar is hidden, so nsh shows no menu bar on
/// Windows, and it has none on Linux.
pub(crate) fn install(w: Ws, window: MainWindow) {
    if os() != Os::MacOs {
        return;
    }
    // On its own: the window reports each step of a move too.
    let place = computed(move || Place { in_sight: window.in_sight(), has_keys: window.has_keys() });
    let bar = computed(move || {
        let place = place.get();
        MENUS.iter().map(|(name, entries)| Shown::Sub(*name, shown(w, place, entries))).collect::<Vec<_>>()
    });
    effect(move || set_application_menu(items(w, window, bar.get())));
}
