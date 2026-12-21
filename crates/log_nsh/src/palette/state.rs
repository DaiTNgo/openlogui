//! The palette's state (one field of `Ws`), the settings it can find by name, Recently used.

use super::Command;
use super::keys::stroke_of;
use crate::files::paths::config_dir;
use log_core::keymap::Keymap;
use nsh_core::prelude::*;

/// The most commands "Recently used" lists.
pub const MAX_RECENT: usize = 5;

/// A setting the palette can find by name: where it lives in Settings.
#[derive(Clone, Copy)]
pub struct Setting {
    /// The key the Settings page knows it by (see [`SettingsJump`]).
    pub key: &'static str,
    pub label: &'static str,
    /// The Settings page it is on.
    pub page: &'static str,
}

/// The settings of the design's Settings tab, by page.
pub const SETTINGS: &[Setting] = &[
    Setting { key: "theme", label: "Theme", page: "Appearance" },
    Setting { key: "appearance", label: "Appearance", page: "Appearance" },
    Setting { key: "perfMonitor", label: "Performance Monitor", page: "Appearance" },
    Setting { key: "searchHighlight", label: "Search Highlight", page: "Log view" },
    Setting { key: "syntaxColor", label: "Syntax Color", page: "Log view" },
    Setting { key: "valueColors", label: "Value Colors", page: "Log view" },
    Setting { key: "sourceCol", label: "Source Column", page: "Log view" },
    Setting { key: "density", label: "Density", page: "Log view" },
    Setting { key: "timeGap", label: "Time Gap", page: "Log view" },
    Setting { key: "liveWindow", label: "Live Window", page: "Live & remote" },
    Setting { key: "loadMore", label: "Load More Step", page: "Live & remote" },
    Setting { key: "fullRead", label: "Full Read Limit", page: "Live & remote" },
    Setting { key: "globFiles", label: "Files per Live Glob", page: "Live & remote" },
    Setting { key: "globScan", label: "Look for new files every", page: "Live & remote" },
    Setting { key: "filesFollow", label: "Follow from Files", page: "Live & remote" },
    Setting { key: "xferAtOnce", label: "Files copied at once", page: "Live & remote" },
    Setting { key: "warmBudget", label: "Warm Tab Budget", page: "Memory" },
    Setting { key: "indexCache", label: "Index Cache", page: "Memory" },
    Setting { key: "indexCacheLimit", label: "Index Cache Limit", page: "Memory" },
    Setting { key: "mcpServer", label: "MCP Server", page: "Agents" },
    Setting { key: "mcpControl", label: "Allow control", page: "Agents" },
    Setting { key: "mcpDevices", label: "Allow devices", page: "Agents" },
    Setting { key: "mcpPort", label: "Port", page: "Agents" },
];

/// Where the Settings tab should go when the palette opens it. The Settings
/// page reads [`Palette::jump`], goes there, and sets it back to `None`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SettingsJump {
    /// Show this setting (a [`Setting::key`]).
    Setting(&'static str),
    /// Fill "Search settings" with this text.
    Search(String),
    /// The Keymap page, with this command's row waiting for a new shortcut.
    Rebind(SharedString),
}

/// The palette's state: one field of [`Ws`].
#[derive(Clone, Copy)]
pub struct Palette {
    pub(in crate::palette) open: Signal<bool>,
    pub(in crate::palette) q: Signal<String>,
    /// The picked row, among the commands and settings listed.
    pub(in crate::palette) sel: Signal<usize>,
    /// Ids of the commands run last, newest first.
    pub(in crate::palette) recent: Signal<Vec<String>>,
    /// Every command, in the order "All commands" lists them.
    pub(in crate::palette) commands: Signal<Vec<Command>>,
    pub(in crate::palette) keymap: Signal<Keymap>,
    /// The hook of the Settings page: where it should go (see [`SettingsJump`]).
    pub(in crate::palette) jump: Signal<Option<SettingsJump>>,
    pub(in crate::palette) field: ElementRef,
}

impl Palette {
    pub fn commands(self) -> ReadSignal<Vec<Command>> {
        self.commands.read_only()
    }

    pub fn keymap(self) -> ReadSignal<Keymap> {
        self.keymap.read_only()
    }

    pub fn open(self) -> ReadSignal<bool> {
        self.open.read_only()
    }
}

impl Palette {
    /// `commands`: the registry's list (`shell::registry::all`), so the palette knows no feature (R1).
    pub fn new(commands: Vec<Command>) -> Self {
        Palette {
            open: signal(false),
            q: signal(String::new()),
            sel: signal(0),
            recent: signal(load_recent()),
            commands: signal(commands),
            keymap: signal(Keymap::load(&config_dir().join("keymap.json")).unwrap_or_default()),
            jump: signal(None),
            field: element_ref(),
        }
    }

    pub fn recent(self) -> ReadSignal<Vec<String>> {
        self.recent.read_only()
    }

    /// The commands run lately, newest first.
    pub fn set_recent(self, v: Vec<String>) {
        self.recent.set(v);
    }

    /// Takes out of the registry the commands `keep` refuses.
    pub fn retain_commands(self, keep: impl Fn(&Command) -> bool) {
        self.commands.update(|v| v.retain(|c| keep(c)));
    }

    /// Where the Settings page opens next ([`SettingsJump`]).
    pub fn jump_to(self, to: SettingsJump) {
        self.jump.set(Some(to));
    }

    /// The Shortcuts the palette shows and binds, as the Settings page saved them.
    pub fn set_keymap(self, km: Keymap) {
        self.keymap.set(km);
    }

    /// Adds `c` to the registry (its shortcut is bound at once); one with the same id is replaced.
    pub fn add(self, c: Command) {
        self.commands.update(|v| match v.iter().position(|x| x.id == c.id) {
            Some(i) => v[i] = c,
            None => v.push(c),
        });
    }

    /// The shortcut of `c` now, as nsh writes keystrokes, and whether the user changed it.
    pub fn key_of(self, c: &Command) -> (String, bool) {
        match c.keymap {
            Some(k) => self.keymap.with(|m| (m.shortcuts(k).first().map(stroke_of).unwrap_or_default(), !m.is_default(k))),
            None => (c.key.to_string(), false),
        }
    }
}

// ----- Recently used, kept across restarts -------------------------------------

fn load_recent() -> Vec<String> {
    log_core::files::config_file::read("palette_recent").map(|t| t.lines().filter(|l| !l.is_empty()).take(MAX_RECENT).map(str::to_string).collect()).unwrap_or_default()
}

pub(super) fn save_recent(r: &[String]) {
    log_core::files::config_file::write("palette_recent", &r.join("\n"));
}
