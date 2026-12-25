//! The palette's state (one field of `Ws`), the settings it can find by name, Recently used.

use super::{Command, SettingsJump};
use super::stroke_of;
use crate::files::paths::config_dir;
use log_core::files::archives::UnpackedFrom;
use log_core::files::config_file::ConfigFile;
use log_core::keymap::{self, Keymap, TerminalPlace};
use nsh_core::prelude::*;

/// The most commands "Recently used" lists.
pub const MAX_RECENT: usize = 5;
/// The most Log Spaces, and Recent Opens, a search lists, so the commands stay in sight.
pub const MAX_PLACES: usize = 5;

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
    Setting { key: "appearance", label: "Light or dark", page: "Appearance" },
    Setting { key: "searchHighlight", label: "Search Highlight", page: "Log view" },
    Setting { key: "syntaxColor", label: "Syntax Color", page: "Log view" },
    Setting { key: "valueColors", label: "Value Colors", page: "Log view" },
    Setting { key: "density", label: "Density", page: "Log view" },
    Setting { key: "timeGap", label: "Time Gap", page: "Log view" },
    Setting { key: "liveWindow", label: "Live Window", page: "Files and memory" },
    Setting { key: "fullRead", label: "Full Read Limit", page: "Files and memory" },
    Setting { key: "globFiles", label: "Files per Live Glob", page: "Files and memory" },
    Setting { key: "warmBudget", label: "Warm Tab Budget", page: "Files and memory" },
    Setting { key: "indexCacheLimit", label: "Index Cache Limit", page: "Files and memory" },
    Setting { key: "mcpServer", label: "MCP Server", page: "Agents" },
    Setting { key: "mcpControl", label: "Allow control", page: "Agents" },
    Setting { key: "mcpDevices", label: "Allow devices", page: "Agents" },
    Setting { key: "mcpPort", label: "Port", page: "Agents" },
];

/// The palette's state: one field of [`Ws`].
#[derive(Clone, Copy)]
pub struct Palette {
    pub(in crate::palette) open: Signal<bool>,
    pub(in crate::palette) q: Signal<String>,
    /// The picked row, among the commands and settings listed.
    pub(in crate::palette) sel: Signal<usize>,
    /// The command chosen that has nothing to do now: its row says why.
    pub(in crate::palette) refused: Signal<Option<Command>>,
    /// Ids of the commands run last, newest first.
    pub(in crate::palette) recent: Signal<Vec<String>>,
    /// Every command, in the order "All commands" lists them.
    pub(in crate::palette) commands: Signal<Vec<Command>>,
    pub(in crate::palette) keymap: Signal<Keymap>,
    /// The hook of the Settings page: where it should go (see [`SettingsJump`]).
    pub(in crate::palette) jump: Signal<Option<SettingsJump>>,
    pub(in crate::palette) field: ElementRef,
    /// The Keymap page is hearing the next key: no Shortcut runs (see `palette_keys`).
    pub(in crate::palette) held: Signal<bool>,
    /// The terminal with the keyboard, and where it is (see `keys::over_terminal_keys`).
    pub(in crate::palette) terminal: Signal<Option<(ElementRef, TerminalPlace)>>,
    /// The Unpacked Files of the Archives in Recent, asked of the register each time the palette opens.
    pub(in crate::palette) unpacked: Signal<UnpackedFrom>,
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
            refused: signal(None),
            recent: signal(load_recent()),
            commands: signal(commands),
            keymap: signal(Keymap::load(&config_dir().join("keymap.json")).unwrap_or_default()),
            jump: signal(None),
            field: element_ref(),
            held: signal(false),
            terminal: signal(None),
            unpacked: signal(UnpackedFrom::new()),
        }
    }

    /// Whether the keys are held ([`Palette::hold_keys`]).
    pub fn held(self) -> ReadSignal<bool> {
        self.held.read_only()
    }

    /// While `on`, no Command's Shortcut is bound: a key pressed is only heard by who asked for it.
    pub fn hold_keys(self, on: bool) {
        if self.held.get_untracked() != on {
            self.held.set(on);
        }
    }

    /// `screen` holds only an nsh `Terminal`, at `place`: while it has the keyboard, the Shortcuts that
    /// skip the shell off macOS (ADR-0053) run their Commands. Called where the screen is made.
    pub fn watch_terminal(self, screen: ElementRef, place: TerminalPlace) {
        let left = move || {
            // The keyboard may be in another terminal by now.
            if self.terminal.with_untracked(|t| t.is_some_and(|(s, _)| s == screen)) {
                self.terminal.set(None);
            }
        };
        screen.on_focus_in(move || self.terminal.set(Some((screen, place))));
        screen.on_focus_out(left);
        // Taken off the window with the keyboard in it, nobody is left to hear it leave.
        cleanup(left);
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

    /// Asks the Settings page to go to `to` ([`Palette::take_jump`]).
    pub fn jump_to(self, to: SettingsJump) {
        self.jump.set(Some(to));
    }

    /// Where the Settings page was asked to go, once: the page calls it in an effect, so a jump asked for
    /// while it shows is followed too.
    pub fn take_jump(self) -> Option<SettingsJump> {
        let to = self.jump.get();
        if to.is_some() {
            self.jump.set(None);
        }
        to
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

    /// Every shortcut of `c` now, as nsh writes keystrokes, the one shown first.
    pub(super) fn strokes(self, c: &Command) -> Vec<String> {
        match c.keymap {
            Some(k) => self.keymap.with(|m| m.shortcuts(k).iter().map(stroke_of).collect()),
            None if c.key.is_empty() => Vec::new(),
            None => vec![c.key.to_string()],
        }
    }

    /// The shortcut of `k` as this platform writes it (`⌘J`), as the user has it now; "" when it has none.
    pub fn shortcut(self, k: keymap::Command) -> String {
        self.keymap.with(|m| crate::kit::shortcut_in(m, k, log_core::files::picker::Platform::current()))
    }

    /// [`Self::shortcut`] as nsh writes keystrokes, for [`crate::kit::key_caps`].
    pub fn stroke(self, k: keymap::Command) -> String {
        self.keymap.with(|m| m.shortcuts(k).first().map(stroke_of).unwrap_or_default())
    }

    /// `name` and the shortcut of `k` after it, for a tooltip: `Bottom View  ⌘J`.
    pub fn named(self, name: &str, k: keymap::Command) -> String {
        crate::kit::with_key(name, &self.shortcut(k))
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

fn recent_file() -> ConfigFile {
    ConfigFile::named("palette_recent", "recent commands")
}

fn load_recent() -> Vec<String> {
    recent_file().text().lines().filter(|l| !l.is_empty()).take(MAX_RECENT).map(str::to_string).collect()
}

pub(super) fn save_recent(r: &[String]) {
    recent_file().save(&r.join("\n"));
}
