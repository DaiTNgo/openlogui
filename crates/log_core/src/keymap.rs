//! Keymap: which Shortcut runs which Command. Every Command has default
//! Shortcuts; the user's changes are kept in `keymap.json` beside the session,
//! as the Shortcuts of each changed Command only, so new defaults still reach
//! the Commands nobody changed.
//!
//! A Shortcut is written `cmd-shift-f`: `cmd` is ⌘ on macOS and Ctrl
//! elsewhere; `ctrl` is ⌃ on macOS, and the same Ctrl elsewhere. The Fixed
//! Keys ([`Shortcut::is_fixed`]) cannot be taken: Escape, the arrow keys, the
//! editing keys (copy, paste, undo…), the tab numbers and what the system keeps.

use crate::files::picker::Platform;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Whether the app runs on macOS: `cmd` is ⌘ there and `ctrl` ⌃; elsewhere both are Ctrl.
const MAC: bool = cfg!(target_os = "macos");

/// Something the user can run from the Command Palette or a Shortcut. Every one
/// has a Command in the palette's registry (a test in log_nsh sees to it), so the
/// Keymap page lists none that does nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    CommandPalette,
    NewLogSpace,
    QuickConnect,
    OpenSettings,
    OpenKeymap,
    CloseTab,
    CloseOtherTabs,
    NextTab,
    PrevTab,
    ToggleSidebar,
    ToggleContextSidebar,
    ShowLogSpaces,
    ShowDevices,
    ShowCommands,
    ShowFilter,
    ShowColumns,
    ShowHighlights,
    ShowScope,
    ToggleFocusPane,
    ToggleTerminal,
    ToggleInspector,
    ToggleInspectorPretty,
    ShowBookmarks,
    NewFocusTab,
    CopyFocusLines,
    SaveFocusLines,
    ToggleSearch,
    NextMatch,
    PrevMatch,
    ToggleRegex,
    ShowSearchHistory,
    FocusFind,
    ShowFindHistory,
    ToggleFindFilter,
    ToggleSearchHighlight,
    GoToTime,
    GoNextError,
    GoPrevError,
    GoNextWarning,
    GoPrevWarning,
    GoNextBookmark,
    GoPrevBookmark,
    GoNextMarker,
    GoPrevMarker,
    GoNextBreak,
    GoPrevBreak,
    PageUp,
    PageDown,
    FirstLine,
    LastLine,
    AddMarker,
    HighlightEverywhere,
    ColorSelection,
    AddBookmark,
    AddToLastBookmark,
    ToggleFollow,
    TogglePause,
    ZoomIn,
    ZoomOut,
    ResetZoom,
}

impl Command {
    /// In the order the Keymap settings list them.
    pub const ALL: [Command; 60] = [
        Command::CommandPalette,
        Command::NewLogSpace,
        Command::QuickConnect,
        Command::OpenSettings,
        Command::OpenKeymap,
        Command::CloseTab,
        Command::CloseOtherTabs,
        Command::NextTab,
        Command::PrevTab,
        Command::ToggleSidebar,
        Command::ToggleContextSidebar,
        Command::ShowLogSpaces,
        Command::ShowDevices,
        Command::ShowCommands,
        Command::ShowFilter,
        Command::ShowColumns,
        Command::ShowHighlights,
        Command::ShowScope,
        Command::ToggleFocusPane,
        Command::ToggleTerminal,
        Command::ToggleInspector,
        Command::ToggleInspectorPretty,
        Command::ShowBookmarks,
        Command::NewFocusTab,
        Command::CopyFocusLines,
        Command::SaveFocusLines,
        Command::ToggleSearch,
        Command::NextMatch,
        Command::PrevMatch,
        Command::ToggleRegex,
        Command::ShowSearchHistory,
        Command::FocusFind,
        Command::ShowFindHistory,
        Command::ToggleFindFilter,
        Command::ToggleSearchHighlight,
        Command::GoToTime,
        Command::GoNextError,
        Command::GoPrevError,
        Command::GoNextWarning,
        Command::GoPrevWarning,
        Command::GoNextBookmark,
        Command::GoPrevBookmark,
        Command::GoNextMarker,
        Command::GoPrevMarker,
        Command::GoNextBreak,
        Command::GoPrevBreak,
        Command::PageUp,
        Command::PageDown,
        Command::FirstLine,
        Command::LastLine,
        Command::AddMarker,
        Command::HighlightEverywhere,
        Command::ColorSelection,
        Command::AddBookmark,
        Command::AddToLastBookmark,
        Command::ToggleFollow,
        Command::TogglePause,
        Command::ZoomIn,
        Command::ZoomOut,
        Command::ResetZoom,
    ];

    /// The name `keymap.json` knows it by; never changes.
    pub fn id(self) -> &'static str {
        self.meta(MAC).0
    }

    /// Moves the current line of the list of lines. log_nsh binds these itself, only while
    /// that list may have the keys, so the palette's registry must not bind them too.
    pub fn moves_line(self) -> bool {
        matches!(self, Command::PageUp | Command::PageDown | Command::FirstLine | Command::LastLine)
    }

    /// The name the Command Palette and the Keymap settings show.
    pub fn name(self) -> &'static str {
        self.meta(MAC).1
    }

    /// The Shortcuts it has on this system until the user changes them.
    pub fn default_shortcuts(self) -> Vec<Shortcut> {
        self.defaults(MAC)
    }

    /// The Shortcuts it has until the user changes them, the one shown in menus and tooltips first.
    fn defaults(self, mac: bool) -> Vec<Shortcut> {
        self.meta(mac).2.iter().filter_map(|s| Shortcut::parse_on(s, mac)).collect()
    }

    /// Its id, name and default Shortcuts. The defaults are VS Code's wherever it has the
    /// same action (docs/adr/0053); the others keep clear of VS Code's.
    fn meta(self, mac: bool) -> (&'static str, &'static str, &'static [&'static str]) {
        match self {
            // ⇧⌘P and F1 as in VS Code; ⌘K stays for those who know it from before.
            Command::CommandPalette => ("app.command_palette", "Workspace: Command Palette", &["cmd-shift-p", "f1", "cmd-k"]),
            Command::NewLogSpace => ("log_space.new", "Workspace: Open Files…", &["cmd-o", "cmd-p"]),
            Command::QuickConnect => ("workspace.quick_connect", "Workspace: Quick Connect…", &["cmd-shift-o"]),
            Command::OpenSettings => ("app.settings", "Workspace: Settings", &["cmd-,"]),
            Command::OpenKeymap => ("app.keymap", "Workspace: Keymap", &[]),
            Command::CloseTab => ("tabs.close", "Workspace: Close Tab", &["cmd-w"]),
            Command::CloseOtherTabs => ("tabs.close_others", "Workspace: Close Other Tabs", &["cmd-alt-t"]),
            Command::NextTab => ("tabs.next", "Workspace: Next Tab", if mac { &["ctrl-tab", "cmd-shift-]", "cmd-alt-right"] } else { &["ctrl-tab", "ctrl-pagedown"] }),
            Command::PrevTab => ("tabs.previous", "Workspace: Previous Tab", if mac { &["ctrl-shift-tab", "cmd-shift-[", "cmd-alt-left"] } else { &["ctrl-shift-tab", "ctrl-pageup"] }),
            Command::ToggleSidebar => ("view.sidebar", "Dock: Left Sidebar", &["cmd-b"]),
            Command::ToggleContextSidebar => ("view.context_sidebar", "Dock: Right Sidebar", &["cmd-alt-b"]),
            Command::ShowLogSpaces => ("dock.log_spaces", "Dock: Log Spaces", &["cmd-shift-e"]),
            Command::ShowDevices => ("dock.devices", "Dock: Devices", &[]),
            Command::ShowCommands => ("dock.commands", "Dock: Commands", &[]),
            Command::ShowFilter => ("panel.filter", "Panel: Filter", &["cmd-alt-1"]),
            Command::ShowColumns => ("panel.columns", "Panel: Columns", &["cmd-alt-2"]),
            Command::ShowHighlights => ("panel.highlights", "Panel: Highlights", &["cmd-alt-3"]),
            Command::ShowScope => ("panel.scope", "Panel: Scope", &["cmd-alt-4"]),
            Command::ToggleFocusPane => ("focus_pane.toggle", "Bottom View: Show / Hide", &["cmd-j"]),
            Command::ToggleTerminal => ("terminal.toggle", "Terminal: Show / Hide", &["ctrl-`"]),
            Command::ToggleInspector => ("inspector.toggle", "Inspector: Show / Hide", &["cmd-i", "q"]),
            Command::ToggleInspectorPretty => ("inspector.toggle_pretty", "Inspector: Toggle Pretty", &[]),
            Command::ShowBookmarks => ("focus_pane.bookmarks", "Bottom View: Bookmarks", &["cmd-shift-b"]),
            Command::NewFocusTab => ("focus_pane.new_tab", "Bottom View: New Focus Tab", &[]),
            Command::CopyFocusLines => ("focus_pane.copy_lines", "Bottom View: Copy All Lines", &["cmd-shift-c"]),
            Command::SaveFocusLines => ("focus_pane.save_lines", "Bottom View: Export Lines…", &[]),
            Command::ToggleSearch => ("search.find", "Search: Find in Log", &["cmd-f"]),
            // On Windows and Linux Ctrl+G is Go to Time, as it is Go to Line in VS Code.
            Command::NextMatch => ("search.next_match", "Search: Next Match", if mac { &["cmd-g", "f3"] } else { &["f3"] }),
            Command::PrevMatch => ("search.prev_match", "Search: Previous Match", if mac { &["cmd-shift-g", "shift-f3"] } else { &["shift-f3"] }),
            Command::ToggleRegex => ("search.regex", "Search: Regex", &["cmd-alt-r"]),
            Command::ShowSearchHistory => ("search.show_history", "Search: Show History", &[]),
            // VS Code's Find in Files, which lists what it finds under the text; ⌘F runs it
            // too while the keyboard is in the Bottom View (log_nsh).
            Command::FocusFind => ("focus_pane.find", "Focus Find: Focus the Find Field", &["cmd-shift-f"]),
            Command::ShowFindHistory => ("focus_find.show_history", "Focus Find: Show History", &[]),
            Command::ToggleFindFilter => ("focus_pane.toggle_find_filter", "Bottom View: Find Filter", &[]),
            Command::ToggleSearchHighlight => ("focus_pane.toggle_search_highlight", "Bottom View: Search Highlight", &[]),
            Command::GoToTime => ("navigate.go_to_time", "Navigate: Go to Time…", &["ctrl-g"]),
            Command::GoNextError => ("navigate.next_error", "Navigate: Next Error", &["f8", "e"]),
            Command::GoPrevError => ("navigate.prev_error", "Navigate: Previous Error", &["shift-f8", "shift-e"]),
            // One letter, Shift for the other way (lnav's `e`, `w` and `u`; `v` is next to `b`,
            // Bookmark), under the left hand while the right one has the mouse. They run only
            // where no text is typed (the Main View and the Bottom View), as M, H and B do.
            Command::GoNextWarning => ("navigate.next_warning", "Navigate: Next Warning", &["w"]),
            Command::GoPrevWarning => ("navigate.prev_warning", "Navigate: Previous Warning", &["shift-w"]),
            Command::GoNextBookmark => ("navigate.next_bookmark", "Navigate: Next Bookmark", &["v", "u"]),
            Command::GoPrevBookmark => ("navigate.prev_bookmark", "Navigate: Previous Bookmark", &["shift-v", "shift-u"]),
            Command::GoNextMarker => ("navigate.next_marker", "Navigate: Next Marker", &["cmd-alt-down"]),
            Command::GoPrevMarker => ("navigate.prev_marker", "Navigate: Previous Marker", &["cmd-alt-up"]),
            // `r` for rotated / reconnected: no precedent in lnav, the user can change it.
            Command::GoNextBreak => ("navigate.next_break", "Navigate: Next Break", &["r"]),
            Command::GoPrevBreak => ("navigate.prev_break", "Navigate: Previous Break", &["shift-r"]),
            // ↑↓ are Fixed Keys; VS Code's ⌘↑ / ⌘↓ are Ctrl+Home / Ctrl+End off macOS.
            Command::PageUp => ("navigate.page_up", "Navigate: Page Up", &["pageup"]),
            Command::PageDown => ("navigate.page_down", "Navigate: Page Down", &["pagedown"]),
            Command::FirstLine => ("navigate.first_line", "Navigate: First Line", if mac { &["home", "cmd-up"] } else { &["home", "cmd-home"] }),
            Command::LastLine => ("navigate.last_line", "Navigate: Last Line", if mac { &["end", "cmd-down"] } else { &["end", "cmd-end"] }),
            Command::AddMarker => ("marker.add", "Marker: Add", &["m"]),
            Command::HighlightEverywhere => ("highlight.add_everywhere", "Highlight: Add Everywhere", &["h"]),
            Command::ColorSelection => ("marker.color_selection", "Highlight: Color…", &["cmd-shift-h"]),
            Command::AddBookmark => ("bookmark.add_lines", "Bookmark: Add Lines", &["b"]),
            Command::AddToLastBookmark => ("bookmark.add_to_last", "Bookmark: Add to Last Used", &["shift-b"]),
            Command::ToggleFollow => ("live.follow", "Live: Follow newest lines", &["cmd-alt-f"]),
            Command::TogglePause => ("live.pause", "Live: Pause / Resume", &["f5", "cmd-alt-p"]),
            Command::ZoomIn => ("view.zoom_in", "View: Larger Text", &["cmd-=", "cmd-shift-="]),
            Command::ZoomOut => ("view.zoom_out", "View: Smaller Text", &["cmd--"]),
            Command::ResetZoom => ("view.zoom_reset", "View: Reset Text Size", &["cmd-0"]),
        }
    }

    fn from_id(id: &str) -> Option<Command> {
        Command::ALL.into_iter().find(|c| c.id() == id)
    }
}

/// One key with the modifiers held.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Shortcut {
    /// ⌘ on macOS, Ctrl elsewhere.
    pub cmd: bool,
    /// ⌃, on macOS only (elsewhere Ctrl is `cmd`).
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Lowercase, in gpui's names: `f`, `enter`, `up`, `space`, `f5`, `,`.
    pub key: String,
}

impl Shortcut {
    /// Read `cmd-shift-f`; off macOS `ctrl` is `cmd`.
    pub fn parse(text: &str) -> Option<Shortcut> {
        Shortcut::parse_on(text, MAC)
    }

    fn parse_on(text: &str, mac: bool) -> Option<Shortcut> {
        let mut shortcut = Shortcut { cmd: false, ctrl: false, alt: false, shift: false, key: String::new() };
        let text = text.trim().to_lowercase();
        // The last part is the key, so `cmd--` reads as ⌘ and `-`.
        let (mods, key) = match text.rsplit_once('-') {
            Some((mods, "")) if mods.ends_with('-') => (&mods[..mods.len() - 1], "-"),
            Some((mods, key)) => (mods, key),
            None => ("", text.as_str()),
        };
        for part in mods.split('-').filter(|p| !p.is_empty()) {
            match part {
                "ctrl" | "control" if mac => shortcut.ctrl = true,
                "cmd" | "ctrl" | "control" | "super" | "platform" => shortcut.cmd = true,
                "alt" | "option" => shortcut.alt = true,
                "shift" => shortcut.shift = true,
                _ => return None,
            }
        }
        if key.is_empty() {
            return None;
        }
        shortcut.key = normalize_key(key);
        Some(shortcut)
    }

    /// As `keymap.json` writes it: `cmd-shift-f`.
    pub fn text(&self) -> String {
        let mut out = String::new();
        if self.cmd {
            out.push_str("cmd-");
        }
        if self.ctrl {
            out.push_str("ctrl-");
        }
        if self.alt {
            out.push_str("alt-");
        }
        if self.shift {
            out.push_str("shift-");
        }
        out.push_str(&self.key);
        out
    }

    /// Keys that keep their meaning: Escape, the arrows, the editing keys, the
    /// tab numbers (⌘1–⌘9, Alt+1–Alt+9 off macOS) and what the system keeps for
    /// itself (quit, hide, minimize, full screen, ⌘Tab).
    fn is_fixed(&self) -> bool {
        self.is_fixed_on(MAC)
    }

    fn is_fixed_on(&self, mac: bool) -> bool {
        let key = self.key.as_str();
        let digit = matches!(key.parse::<u8>(), Ok(1..=9));
        match (self.cmd, self.ctrl, self.alt) {
            (false, false, false) => {
                matches!(key, "escape" | "up" | "down" | "left" | "right" | "tab" | "backspace") || (!mac && !self.shift && key == "f11")
            }
            (true, false, false) if mac && key == "tab" => true,
            (true, false, false) if !self.shift => {
                matches!(key, "a" | "c" | "v" | "x" | "z" | "q") || (mac && (digit || matches!(key, "h" | "m")))
            }
            (true, false, true) => mac && !self.shift && key == "h",
            (true, true, false) => mac && !self.shift && key == "f",
            (false, false, true) => !mac && !self.shift && (digit || key == "f4"),
            _ => false,
        }
    }

    /// F1, F2, …: a key that types nothing.
    fn is_function_key(&self) -> bool {
        self.key.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok())
    }

    /// A key on its own that only says which modifiers are held.
    pub fn is_modifier_only(&self) -> bool {
        matches!(
            self.key.as_str(),
            "" | "shift" | "control" | "ctrl" | "alt" | "option" | "cmd" | "platform" | "function" | "fn" | "capslock"
        )
    }
}

/// A key's name as `Shortcut` keeps it (`ArrowUp` is `up`).
pub fn normalize_key(key: &str) -> String {
    match key {
        " " => "space".into(),
        "ArrowUp" => "up".into(),
        "ArrowDown" => "down".into(),
        "ArrowLeft" => "left".into(),
        "ArrowRight" => "right".into(),
        "Enter" | "return" => "enter".into(),
        "Escape" | "esc" => "escape".into(),
        other => other.to_lowercase(),
    }
}

/// Where a terminal that takes every key is, as VS Code tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalPlace {
    /// It is what a tab shows, as a terminal in VS Code's editor area: the Device Shell.
    Tab,
    /// It lies beside or over what the tab shows, as VS Code's terminal panel: the Log Terminal.
    Panel,
}

/// The default Shortcut `command` keeps from a terminal off macOS, if it keeps one: those whose
/// action VS Code has in its default `terminal.integrated.commandsToSkipShell` with Ctrl and one
/// letter as its key on Windows and Linux (the list and its source: docs/adr/0053, amendment
/// 2026-12-25). Ctrl+O, B, G, I and K are not among them.
fn skips_shell(command: Command, place: TerminalPlace) -> Option<&'static str> {
    match (command, place) {
        // workbench.action.quickOpen
        (Command::NewLogSpace, _) => Some("cmd-p"),
        // workbench.action.togglePanel
        (Command::ToggleFocusPane, _) => Some("cmd-j"),
        // workbench.action.terminal.focusFind
        (Command::ToggleSearch, _) => Some("cmd-f"),
        // workbench.action.terminal.killEditor: in the editor area only; in the panel Ctrl+W
        // deletes a word.
        (Command::CloseTab, TerminalPlace::Tab) => Some("cmd-w"),
        _ => None,
    }
}

/// The Shortcuts that run their Command while a terminal at `place` has the keyboard, instead of
/// going to its shell. A Shortcut the user gave to one of these Commands is among them, and a
/// default the user took away is not. None on macOS, where the app's keys are ⌘ and a terminal
/// leaves those alone.
pub fn over_terminal(keymap: &Keymap, place: TerminalPlace, platform: Platform) -> Vec<(Command, Shortcut)> {
    if platform == Platform::MacOs {
        return Vec::new();
    }
    let mut out = Vec::new();
    for command in Command::ALL {
        let Some(skips) = skips_shell(command, place).and_then(Shortcut::parse) else { continue };
        let defaults = command.default_shortcuts();
        out.extend(
            keymap
                .shortcuts(command)
                .into_iter()
                // Its other defaults (Ctrl+O) are the shell's, as in VS Code.
                .filter(|s| *s == skips || !defaults.contains(s))
                // A key that types a character stays what it types.
                .filter(|s| s.cmd || s.ctrl || s.alt || s.is_function_key())
                .map(|s| (command, s)),
        );
    }
    out
}

/// Why a Shortcut was not given to a Command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssignError {
    /// One of the Fixed Keys.
    Fixed,
    /// A modifier key pressed on its own.
    ModifierOnly,
}

/// The Shortcuts of every Command.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keymap {
    /// The Commands the user changed, by id, with all their Shortcuts.
    changed: BTreeMap<&'static str, Vec<Shortcut>>,
}

#[derive(Serialize, Deserialize, Default)]
struct KeymapFile {
    #[serde(default)]
    shortcuts: BTreeMap<String, Vec<String>>,
}

impl Keymap {
    /// The Keymap at `path`: the defaults when there is no file yet. Unknown
    /// Commands and unreadable Shortcuts in it are skipped; a file that is not
    /// a keymap at all is an error, and the defaults are used; the next save
    /// keeps it ([`crate::damaged`]).
    pub fn load(path: &Path) -> Result<Keymap, String> {
        let read = Self::read(path);
        match &read {
            Ok(_) => crate::damaged::reads(path),
            Err(e) => crate::damaged::found(path, e.clone()),
        }
        read
    }

    fn read(path: &Path) -> Result<Keymap, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Keymap::default()),
            Err(e) => return Err(e.to_string()),
        };
        let file: KeymapFile = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let mut keymap = Keymap::default();
        for (id, shortcuts) in file.shortcuts {
            let Some(command) = Command::from_id(&id) else { continue };
            let shortcuts = shortcuts
                .iter()
                .filter_map(|s| Shortcut::parse(s))
                .filter(|s| !s.is_fixed() && !s.is_modifier_only())
                .collect();
            keymap.set(command, shortcuts);
        }
        Ok(keymap)
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        let file = KeymapFile {
            shortcuts: self
                .changed
                .iter()
                .map(|(id, list)| (id.to_string(), list.iter().map(Shortcut::text).collect()))
                .collect(),
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::fs_util::write_atomic(path, serde_json::to_string_pretty(&file).map_err(std::io::Error::other)?.as_bytes())
    }

    pub fn shortcuts(&self, command: Command) -> Vec<Shortcut> {
        match self.changed.get(command.id()) {
            Some(list) => list.clone(),
            // A default the user gave to another Command is theirs: it stays with that one.
            None => command
                .defaults(MAC)
                .into_iter()
                .filter(|s| !self.changed.values().any(|list| list.contains(s)))
                .collect(),
        }
    }

    /// The Command a key press runs, if any.
    fn command_for(&self, shortcut: &Shortcut) -> Option<Command> {
        Command::ALL.into_iter().find(|&c| self.shortcuts(c).contains(shortcut))
    }

    pub fn is_default(&self, command: Command) -> bool {
        !self.changed.contains_key(command.id())
    }

    /// Give `command` exactly `shortcuts`.
    fn set(&mut self, command: Command, shortcuts: Vec<Shortcut>) {
        if shortcuts == command.defaults(MAC) {
            self.changed.remove(command.id());
        } else {
            self.changed.insert(command.id(), shortcuts);
        }
    }

    /// Add `shortcut` to `command`. A Command that had it loses it, and is
    /// returned so the user can be told.
    pub fn add(&mut self, command: Command, shortcut: Shortcut) -> Result<Option<Command>, AssignError> {
        if shortcut.is_modifier_only() {
            return Err(AssignError::ModifierOnly);
        }
        if shortcut.is_fixed() {
            return Err(AssignError::Fixed);
        }
        let previous = self.command_for(&shortcut);
        if previous == Some(command) {
            return Ok(None);
        }
        if let Some(other) = previous {
            let rest = self.shortcuts(other).into_iter().filter(|s| *s != shortcut).collect();
            self.set(other, rest);
        }
        let mut list = self.shortcuts(command);
        list.push(shortcut);
        self.set(command, list);
        Ok(previous)
    }

    /// Give `command` `shortcut` in place of all it had; else as [`Keymap::add`].
    pub fn replace(&mut self, command: Command, shortcut: Shortcut) -> Result<Option<Command>, AssignError> {
        let previous = self.add(command, shortcut.clone())?;
        self.set(command, vec![shortcut]);
        Ok(previous)
    }

    /// Take `shortcut` from `command`.
    pub fn remove(&mut self, command: Command, shortcut: &Shortcut) {
        let rest = self.shortcuts(command).into_iter().filter(|s| s != shortcut).collect();
        self.set(command, rest);
    }

    /// Put `command` back to its defaults. One the user gave to another Command stays there.
    pub fn reset(&mut self, command: Command) {
        self.changed.remove(command.id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(text: &str) -> Shortcut {
        Shortcut::parse(text).unwrap()
    }

    #[test]
    fn no_two_commands_have_the_same_default_shortcut() {
        // Off macOS ⌃ and ⌘ are one Ctrl: ⌃G and ⌘G would be the same key there.
        for mac in [true, false] {
            let mut seen: BTreeMap<String, &str> = BTreeMap::new();
            for c in Command::ALL {
                assert_eq!(c.defaults(mac).len(), c.meta(mac).2.len(), "a default of {} cannot be read", c.id());
                for s in c.defaults(mac) {
                    let key = s.text();
                    assert!(!s.is_fixed_on(mac), "{key} of {} is a Fixed Key (mac: {mac})", c.id());
                    if let Some(other) = seen.insert(key.clone(), c.id()) {
                        panic!("{key} is the default of {other} and of {} (mac: {mac})", c.id());
                    }
                }
            }
        }
    }

    /// What [`over_terminal`] gives, as `keymap.json` writes it.
    fn over(keymap: &Keymap, place: TerminalPlace, platform: Platform) -> Vec<(Command, String)> {
        over_terminal(keymap, place, platform).into_iter().map(|(c, s)| (c, s.text())).collect()
    }

    #[test]
    fn off_macos_the_keys_vs_code_keeps_from_the_shell_stay_the_apps() {
        let keymap = Keymap::default();
        for platform in [Platform::Windows, Platform::Linux] {
            let panel = [(Command::NewLogSpace, "cmd-p"), (Command::ToggleFocusPane, "cmd-j"), (Command::ToggleSearch, "cmd-f")];
            let tab = [panel[0], (Command::CloseTab, "cmd-w"), panel[1], panel[2]];
            let texts = |v: &[(Command, &str)]| v.iter().map(|(c, s)| (*c, s.to_string())).collect::<Vec<_>>();
            assert_eq!(over(&keymap, TerminalPlace::Panel, platform), texts(&panel), "{platform:?}");
            assert_eq!(over(&keymap, TerminalPlace::Tab, platform), texts(&tab), "{platform:?}");
        }
    }

    #[test]
    fn on_macos_a_terminal_keeps_every_key_it_had() {
        for place in [TerminalPlace::Tab, TerminalPlace::Panel] {
            assert!(over_terminal(&Keymap::default(), place, Platform::MacOs).is_empty(), "{place:?}");
        }
    }

    #[test]
    fn the_key_kept_from_the_shell_is_the_one_the_user_gave_the_command() {
        let mut keymap = Keymap::default();
        let of = |keymap: &Keymap, c: Command| {
            let all = over(keymap, TerminalPlace::Tab, Platform::Windows);
            all.into_iter().filter(|(x, _)| *x == c).map(|(_, s)| s).collect::<Vec<_>>()
        };
        // One more key: both are the app's; Ctrl+O still goes to the shell.
        keymap.add(Command::NewLogSpace, sc("cmd-y")).unwrap();
        assert_eq!(of(&keymap, Command::NewLogSpace), ["cmd-p", "cmd-y"]);
        // Another in place of all: the default goes to the shell again.
        keymap.replace(Command::ToggleFocusPane, sc("cmd-alt-j")).unwrap();
        assert_eq!(of(&keymap, Command::ToggleFocusPane), ["cmd-alt-j"]);
        // The letter given to a Command that is not on the list goes to the shell.
        keymap.replace(Command::GoToTime, sc("cmd-f")).unwrap();
        assert!(of(&keymap, Command::ToggleSearch).is_empty() && of(&keymap, Command::GoToTime).is_empty());
        // A key that types is typed; an F-key types nothing.
        keymap.replace(Command::CloseTab, sc("shift-x")).unwrap();
        assert!(of(&keymap, Command::CloseTab).is_empty());
        keymap.replace(Command::CloseTab, sc("f4")).unwrap();
        assert_eq!(of(&keymap, Command::CloseTab), ["f4"]);
    }

    #[test]
    fn no_two_commands_have_the_same_id() {
        let mut ids: Vec<&str> = Command::ALL.iter().map(|c| c.id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), Command::ALL.len());
    }

    #[test]
    fn the_defaults_are_those_of_vs_code() {
        let first = |c: Command, mac: bool| c.defaults(mac)[0].text();
        for (c, mac, other) in [
            (Command::CommandPalette, "cmd-shift-p", "cmd-shift-p"),
            (Command::ToggleSidebar, "cmd-b", "cmd-b"),
            (Command::ToggleContextSidebar, "cmd-alt-b", "cmd-alt-b"),
            (Command::ToggleFocusPane, "cmd-j", "cmd-j"),
            (Command::ToggleTerminal, "ctrl-`", "cmd-`"),
            (Command::ShowLogSpaces, "cmd-shift-e", "cmd-shift-e"),
            (Command::NextMatch, "cmd-g", "f3"),
            (Command::GoToTime, "ctrl-g", "cmd-g"),
            (Command::GoNextError, "f8", "f8"),
            (Command::GoPrevError, "shift-f8", "shift-f8"),
            (Command::NextTab, "ctrl-tab", "cmd-tab"),
            (Command::FocusFind, "cmd-shift-f", "cmd-shift-f"),
            (Command::TogglePause, "f5", "f5"),
            (Command::PageUp, "pageup", "pageup"),
            (Command::PageDown, "pagedown", "pagedown"),
            (Command::FirstLine, "home", "home"),
            (Command::LastLine, "end", "end"),
        ] {
            assert_eq!((first(c, true).as_str(), first(c, false).as_str()), (mac, other), "{}", c.id());
        }
    }

    #[test]
    fn control_is_a_key_of_its_own_on_macos_only() {
        let (mac, other) = (Shortcut::parse_on("ctrl-g", true).unwrap(), Shortcut::parse_on("ctrl-g", false).unwrap());
        assert!(mac.ctrl && !mac.cmd);
        assert_eq!(Shortcut::parse_on(&mac.text(), true), Some(mac), "written and read back");
        assert_eq!(Some(other), Shortcut::parse_on("cmd-g", false));
    }

    #[test]
    fn the_editing_keys_and_the_tab_numbers_cannot_be_taken() {
        let fixed = |t: &str, mac: bool| Shortcut::parse_on(t, mac).unwrap().is_fixed_on(mac);
        for mac in [true, false] {
            assert!(["escape", "up", "cmd-c", "cmd-v", "cmd-z", "cmd-q"].iter().all(|t| fixed(t, mac)), "mac: {mac}");
            assert!(!fixed("cmd-shift-z", mac) && !fixed("f8", mac));
        }
        assert!(fixed("cmd-1", true) && fixed("cmd-tab", true) && !fixed("ctrl-tab", true) && !fixed("ctrl-1", true));
        assert!(fixed("alt-1", false) && !fixed("ctrl-tab", false) && !fixed("ctrl-1", false));
    }

    #[test]
    fn the_jumps_have_a_letter_and_shift_for_the_other_way() {
        let keymap = Keymap::default();
        for (next, prev, keys) in [
            (Command::GoNextError, Command::GoPrevError, &["f8", "e"][..]),
            (Command::GoNextBookmark, Command::GoPrevBookmark, &["v", "u"]),
            (Command::GoNextBreak, Command::GoPrevBreak, &["r"]),
            (Command::GoNextWarning, Command::GoPrevWarning, &["w"]),
        ] {
            assert_eq!(keymap.shortcuts(next), keys.iter().map(|k| sc(k)).collect::<Vec<_>>(), "{}", next.id());
            assert_eq!(keymap.shortcuts(prev), keys.iter().map(|k| sc(&format!("shift-{k}"))).collect::<Vec<_>>(), "{}", prev.id());
        }
        assert_eq!(Command::GoNextWarning.id(), "navigate.next_warning");
        assert_eq!(Command::GoPrevWarning.id(), "navigate.prev_warning");
        assert!(Command::ALL.contains(&Command::GoNextWarning) && Command::ALL.contains(&Command::GoPrevWarning));
    }

    #[test]
    fn a_key_the_user_gave_to_another_command_is_not_taken_back_by_a_new_default() {
        // A keymap.json from before the defaults: `u` and `shift-w` belong to the user's choices.
        let dir = std::env::temp_dir().join(format!("log_core_keymap_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("keymap.json");
        std::fs::write(
            &path,
            r#"{"shortcuts":{"view.zoom_in":["u","cmd-="],"view.zoom_out":["shift-w"]}}"#,
        )
        .unwrap();
        let keymap = Keymap::load(&path).unwrap();
        assert_eq!(keymap.shortcuts(Command::ZoomIn), vec![sc("u"), sc("cmd-=")]);
        assert_eq!(keymap.shortcuts(Command::GoNextBookmark), vec![sc("v")], "`u` stays with the user's Command");
        assert!(keymap.shortcuts(Command::GoPrevWarning).is_empty(), "so does ⇧W");
        // The others keep theirs, and `u` runs the user's Command, once.
        assert_eq!(keymap.shortcuts(Command::GoPrevBookmark), vec![sc("shift-v"), sc("shift-u")]);
        assert_eq!(keymap.shortcuts(Command::GoNextWarning), vec![sc("w")]);
        assert_eq!(keymap.command_for(&sc("u")), Some(Command::ZoomIn));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_command_loses_one_shortcut_or_gets_one_in_place_of_all_and_goes_back() {
        let mut keymap = Keymap::default();
        keymap.remove(Command::GoNextError, &sc("e"));
        assert_eq!(keymap.shortcuts(Command::GoNextError), vec![sc("f8")]);
        assert!(!keymap.is_default(Command::GoNextError));

        assert_eq!(keymap.replace(Command::GoNextError, sc("r")), Ok(Some(Command::GoNextBreak)));
        assert_eq!(keymap.shortcuts(Command::GoNextError), vec![sc("r")]);
        assert_eq!(keymap.replace(Command::GoNextError, sc("escape")), Err(AssignError::Fixed));
        assert_eq!(keymap.shortcuts(Command::GoNextError), vec![sc("r")], "a refused key changes nothing");

        // `r` stays with the Command the user gave it to until that one goes back too.
        keymap.reset(Command::GoNextBreak);
        assert!(keymap.shortcuts(Command::GoNextBreak).is_empty());
        keymap.reset(Command::GoNextError);
        assert_eq!(keymap, Keymap::default());
        assert_eq!(keymap.shortcuts(Command::GoNextBreak), vec![sc("r")]);
    }

    #[test]
    fn giving_a_default_letter_to_another_command_takes_it_from_the_jump() {
        let mut keymap = Keymap::default();
        let lost = keymap.add(Command::ZoomIn, sc("r")).unwrap();
        assert_eq!(lost, Some(Command::GoNextBreak));
        assert!(keymap.shortcuts(Command::GoNextBreak).is_empty());
        assert_eq!(keymap.command_for(&sc("r")), Some(Command::ZoomIn));
    }
}
