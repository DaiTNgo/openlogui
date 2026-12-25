//! The app's settings: what each one is (its page, label, help and control)
//! and the values the user changed, kept in `settings.tsv` under the config
//! folder (one `key<TAB>value` line per changed setting, so new defaults
//! still reach the settings nobody changed). No window in here: `log_nsh`'s `settings/` draws
//! the page and applies a change (`settings::set_pref`).

use std::collections::BTreeMap;
use crate::files::config_file::ConfigFile;
use serde_json::{Value, json};

/// A page of Settings, in the order of the left list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SetPage {
    Appearance,
    LogView,
    Files,
    Devices,
    Agents,
    Keymap,
    Formats,
    Plugins,
}

/// The two sections of the left list: pages of preferences (rows with a
/// default) and pages of things the user keeps (tables with their own controls).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Preferences,
    Libraries,
}

impl SetPage {
    pub const ALL: [SetPage; 8] = [SetPage::Appearance, SetPage::LogView, SetPage::Files, SetPage::Devices, SetPage::Agents, SetPage::Keymap, SetPage::Formats, SetPage::Plugins];

    pub fn label(self) -> &'static str {
        match self {
            SetPage::Appearance => "Appearance",
            SetPage::LogView => "Log view",
            SetPage::Files => "Files and memory",
            SetPage::Devices => "Devices",
            SetPage::Agents => "Agents",
            SetPage::Keymap => "Keymap",
            SetPage::Formats => "Log Formats",
            SetPage::Plugins => "Plugins",
        }
    }

    pub fn section(self) -> Section {
        match self {
            SetPage::Appearance | SetPage::LogView | SetPage::Files | SetPage::Devices | SetPage::Agents => Section::Preferences,
            SetPage::Keymap | SetPage::Formats | SetPage::Plugins => Section::Libraries,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            SetPage::Appearance => "look",
            SetPage::LogView => "log",
            SetPage::Files => "files",
            SetPage::Devices => "devices",
            SetPage::Agents => "agents",
            SetPage::Keymap => "keys",
            SetPage::Formats => "formats",
            SetPage::Plugins => "plugins",
        }
    }

    /// The page of an id; the ids of Live & remote and Memory open Files and memory.
    pub fn from_id(id: &str) -> Option<SetPage> {
        let id = if id == "live" || id == "mem" { "files" } else { id };
        SetPage::ALL.into_iter().find(|p| p.id() == id)
    }
}

/// The control of a setting and its default.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Switch(bool),
    Number { def: u64, unit: &'static str },
    /// One of a few choices: (id, label); the default is the id.
    Choice { def: &'static str, opts: &'static [(&'static str, &'static str)] },
    /// A Theme by name (the list is read at run time: `theme_ui`); the default is "log_nsh Light".
    Theme,
    /// Text typed and kept as it is (a font family); empty: `default` as said.
    Text { default: &'static str },
    /// A folder of this computer, picked with the system's dialog; empty: `default` as said.
    Folder { default: &'static str },
    /// A program of this computer, picked with the system's dialog; empty:
    /// `default` as said. Only the user sets it: the app runs it.
    Path { default: &'static str },
    /// A command typed (`code`, `open -a TextEdit`): the app runs it with a file's path after it,
    /// not through a shell; empty: `default` as said. Only the user sets it: the app runs it.
    Command { default: &'static str },
}

/// A place outside the Settings page that edits a setting. It reads and writes
/// the same [`Prefs`] value: a setting is one value for the whole app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    /// A control in the Focus Find bar, built by `settings::setting_control`.
    FocusFindBar,
    /// A command of the Command Palette and the Keymap.
    Command,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Def {
    pub page: SetPage,
    pub key: &'static str,
    pub label: &'static str,
    /// Where it applies, when that needs saying.
    pub place: &'static str,
    /// The whole explanation: the tooltip of the row's name (and of its control outside Settings).
    pub help: &'static str,
    /// The one sentence under the name in Settings; empty where the name and the control say it.
    pub short: &'static str,
    pub kind: Kind,
    /// A heading over this row (the first of a group).
    pub group: &'static str,
    /// Where else it is edited.
    pub also_at: &'static [Surface],
}

const fn def(page: SetPage, key: &'static str, label: &'static str, place: &'static str, help: &'static str, short: &'static str, kind: Kind) -> Def {
    Def { page, key, label, place, help, short, kind, group: "", also_at: &[] }
}

pub const APPEARANCE_OPTS: &[(&str, &str)] = &[("system", "System"), ("light", "Light"), ("dark", "Dark")];

pub const DENSITY_OPTS: &[(&str, &str)] = &[("compact", "Compact"), ("comfortable", "Comfortable")];

/// The Interface Text Size, in percent: small steps, so text stays within
/// the boxes, whose heights do not grow with it.
pub const TEXT_SIZE_OPTS: &[(&str, &str)] = &[("90", "90%"), ("100", "100%"), ("110", "110%")];

/// Every setting, page by page.
pub const DEFS: [Def; 23] = [
    Def { also_at: &[Surface::Command], ..def(SetPage::Appearance, "theme", "Theme", "all windows", "The colors of every window, light or dark. Moving through the list shows each one; Esc goes back.", "", Kind::Theme) },
    Def { also_at: &[Surface::Command], ..def(SetPage::Appearance, APPEARANCE, "Light or dark", "all windows", "System follows the computer; Light and Dark stay as picked, whatever the computer does.", "", Kind::Choice { def: "system", opts: APPEARANCE_OPTS }) },
    def(SetPage::Appearance, TEXT_SIZE, "Interface Text Size", "all windows", "The size of the text of every window. The Data Font Size still sets the log rows, which grow with this too.", "", Kind::Choice { def: "100", opts: TEXT_SIZE_OPTS }),
    def(SetPage::Appearance, DATA_FONT, "Data Font", "log rows and code", "The font of the log lines and of all monospace text, by its family name as installed on this computer.", "", Kind::Text { default: "IBM Plex Mono" }),
    def(SetPage::Appearance, DATA_FONT_SIZE, "Data Font Size", "log rows", "The size of the text of the log lines, from 8 to 32 pt. Rows and columns grow with it.", "", Kind::Number { def: 12, unit: "pt" }),
    Def { group: "Colors", ..def(SetPage::LogView, "syntaxColor", "Syntax Color", "", "Color timestamps, levels, numbers, strings, IDs and stack traces by kind. Text color only, never a background.", "", Kind::Switch(true)) },
    def(SetPage::LogView, "valueColors", "Value Colors", "", "Give each value of a column its own steady color, such as each module.", "", Kind::Switch(true)),
    Def { also_at: &[Surface::FocusFindBar, Surface::Command], ..def(SetPage::LogView, SEARCH_HIGHLIGHT, "Search Highlight", "Bottom View", "Paint what the Search above finds in the Bottom View. Off, it only lists the lines.", "Paints Search's matches in the Bottom View.", Kind::Switch(true)) },
    Def { group: "Rows", ..def(SetPage::LogView, "density", "Density", "view and Bottom View", "Row height of the view and the Bottom View.", "", Kind::Choice { def: "comfortable", opts: DENSITY_OPTS }) },
    def(SetPage::LogView, "timeGap", "Time Gap", "", "Mark a line that comes this long after the line before it. 0 turns it off.", "Marks a line this long after the one before. 0 is off.", Kind::Number { def: 5, unit: "s" }),
    Def { group: "Remote files", ..def(SetPage::Files, "liveWindow", "Live Window", "each file", "The newest lines each Remote File keeps. Older lines leave the view; Open in full still reads them.", "Older lines leave the view; Open in full still reads them.", Kind::Number { def: 100_000, unit: "lines" }) },
    def(SetPage::Files, "fullRead", "Full Read Limit", "", "The most lines one Open in full reads, every file and generation together. Above it, the app asks first.", "Above it, the app asks first.", Kind::Number { def: 2_000_000, unit: "lines" }),
    Def { group: "Live Globs", ..def(SetPage::Files, "globFiles", "Files per Live Glob", "", "The most files one Live Glob reads at once. Past it, the newest-changed files win and the status bar says how many wait.", "Past it, the newest-changed files win.", Kind::Number { def: 50, unit: "files" }) },
    Def { group: "Memory and disk", ..def(SetPage::Files, "warmBudget", "Warm Tab Budget", "all tabs", "Memory tabs you left may keep so they come back at once. 0 turns it off: a tab stops holding lines as soon as you leave it.", "Memory for tabs you left. 0 is off.", Kind::Number { def: 512, unit: "MB" }) },
    def(SetPage::Files, "indexCacheLimit", "Index Cache Limit", "", "The most disk space for what reading a large file built, kept so it opens again at once. Past it, the indexes opened longest ago go, never those of the open tabs. 0 turns the cache off and deletes every kept index.", "0 turns the cache off and deletes every kept index.", Kind::Number { def: 1024, unit: "MB" }),
    Def { group: "Device Files", ..def(SetPage::Devices, DOWNLOAD_DIR, "Download folder", "Device Files", "Where Download saves the files and folders of a Device. Download to… still asks each time.", "", Kind::Folder { default: "~/Downloads" }) },
    def(SetPage::Devices, EDITOR, "Editor", "Device Files", "What Edit… opens a file of a Device with: a command such as code, subl or notepad++, given the file's path as its last argument. Empty: the default app of this computer for that kind of file. Each save is uploaded to the Device as you save.", "Empty: the default app. Each save is uploaded to the Device.", Kind::Command { default: "the default app of this computer" }),
    Def { group: "ADB", ..def(SetPage::Devices, ADB_PROGRAM, "ADB program", "ADB Devices", "The adb program that starts the adb server when none runs. Empty: the one of the Android SDK (ANDROID_HOME, the usual SDK folder) or on the PATH. A server already running is used as it is.", "Empty: found in the Android SDK or on the PATH.", Kind::Path { default: "found on its own" }) },
    def(SetPage::Devices, ADB_PORT, "adb server port", "ADB Devices on This Computer", "The port of the adb server of this computer, when it is not adb's own 5037. ADB_SERVER_SOCKET decides first, then this setting, then ANDROID_ADB_SERVER_PORT. A server the app starts is started on it.", "ADB_SERVER_SOCKET wins over this.", Kind::Number { def: 5037, unit: "" }),
    def(SetPage::Agents, MCP_SERVER, "MCP Server", "this computer only", "Let an agent on this computer connect over MCP and read what is open, with this app's token. Off, the permissions below go off too.", "Agents on this computer can read what is open.", Kind::Switch(false)),
    def(SetPage::Agents, MCP_PORT, "Port", "", "The port on 127.0.0.1 the MCP Server listens on, from 1024 to 65535. Change it when another program uses it; the agent's config must use the same one.", "The agent's config must use the same one.", Kind::Number { def: 47821, unit: "" }),
    def(SetPage::Agents, MCP_CONTROL, "Allow control", "", "Also let the agent run commands of the Command Palette, as if you picked them. What reaches a Device also needs Allow devices.", "Agents can run commands as if you picked them.", Kind::Switch(false)),
    def(SetPage::Agents, MCP_DEVICES, "Allow devices", "", "Also let the agent connect Devices, run Transfer and Terminal Commands on them: only on the Devices whose \"Agents may use this Device\" box is ticked. Needs Allow control. These switches and boxes hold for the Standalone MCP Server (log_mcp --devices) too.", "Only Devices marked \"Agents may use this Device\".", Kind::Switch(false)),
];

/// The Bottom View paints what Search finds (Settings › Log view).
pub const SEARCH_HIGHLIGHT: &str = "searchHighlight";

/// Pretty of the Inspector (its header's switch), kept like a setting but
/// with no row in Settings.
pub const INSPECTOR_PRETTY: &str = "inspectorPretty";
/// The Gutter shows no line numbers (the "Line numbers" switch of the Columns
/// panel is off), in every Log Space; no row in Settings.
pub const LINE_NUMBERS_HIDDEN: &str = "lineNumbersHidden";
/// The on/off values kept that are no settings (off unless kept).
const REMEMBERED: &[&str] = &[INSPECTOR_PRETTY, LINE_NUMBERS_HIDDEN];

/// Where Device Files downloads to (Settings › Devices); empty: `~/Downloads`.
pub const DOWNLOAD_DIR: &str = "downloadDir";

/// The command Edit… opens a Device's file with (Settings ›
/// Devices); empty: the default app of this computer.
pub const EDITOR: &str = "editor";

/// The adb program that starts an adb server (Settings › Devices ›
/// ADB); empty: found on its own (`crate::adb::program`).
pub const ADB_PROGRAM: &str = "adbProgram";

/// The port of This Computer's adb server (Settings › Devices › ADB); 5037 when not set.
pub const ADB_PORT: &str = "adbPort";

/// The MCP Server is on (Settings › Agents).
pub const MCP_SERVER: &str = "mcpServer";
/// The agent may run commands, not only read (Settings › Agents).
pub const MCP_CONTROL: &str = "mcpControl";
/// The agent may also use the Devices marked for agents: connect, Transfer,
/// Terminal Commands (Settings › Agents). Only on while `MCP_CONTROL` is.
pub const MCP_DEVICES: &str = "mcpDevices";
/// The port the MCP Server listens on (Settings › Agents).
pub const MCP_PORT: &str = "mcpPort";
/// The family of monospace text and the size of the log rows (Appearance).
/// Settings › Appearance › Light or dark: `system`, `light` or `dark`.
pub const APPEARANCE: &str = "appearance";
pub const DATA_FONT: &str = "dataFont";
/// Settings › Appearance › Interface Text Size.
pub const TEXT_SIZE: &str = "textSize";
pub const DATA_FONT_SIZE: &str = "dataFontSize";
/// The size of the log rows' text by default, in pt (`kit::data_font::DEFAULT_SIZE` is the same).
pub const DATA_FONT_SIZE_DEFAULT: f32 = 12.0;
/// The sizes the Data Font Size takes, in pt.
pub const DATA_FONT_SIZE_MIN: u64 = 8;
pub const DATA_FONT_SIZE_MAX: u64 = 32;

/// The switch that has to be on for the switch `key` to be on: the agent's
/// permissions are a chain under the MCP Server.
pub fn switch_parent(key: &str) -> Option<&'static str> {
    match key {
        MCP_CONTROL => Some(MCP_SERVER),
        MCP_DEVICES => Some(MCP_CONTROL),
        _ => None,
    }
}

/// The values a number setting takes, when not every whole number fits.
pub fn range(key: &str) -> Option<std::ops::RangeInclusive<u64>> {
    match key {
        MCP_PORT => Some(1024..=65535),
        ADB_PORT => Some(1..=65535),
        DATA_FONT_SIZE => Some(DATA_FONT_SIZE_MIN..=DATA_FONT_SIZE_MAX),
        _ => None,
    }
}

/// How far one press of a number's − / + button, or one notch of the wheel over it, moves it; none: no such controls.
pub fn step(key: &str) -> Option<u64> {
    (key == DATA_FONT_SIZE).then_some(1)
}

pub fn def_of(key: &str) -> Option<&'static Def> {
    DEFS.iter().find(|d| d.key == key)
}

/// The settings whose label, help (both texts) or place has `q` (any case), or that are under
/// a switch whose label has it (`switch_parent`); empty `q`: none.
pub fn search(q: &str) -> Vec<&'static Def> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let under = |d: &Def| {
        std::iter::successors(switch_parent(d.key), |k| switch_parent(k))
            .filter_map(def_of)
            .any(|p| p.label.to_lowercase().contains(&q))
    };
    DEFS.iter().filter(|d| format!("{} {} {} {}", d.label, d.help, d.short, d.place).to_lowercase().contains(&q) || under(d)).collect()
}

/// A typed number: digits, maybe with `,`, `.`, `_` or spaces between groups.
pub fn parse_number(text: &str) -> Option<u64> {
    let digits: String = text.trim().chars().filter(|c| !matches!(c, ',' | '.' | '_' | ' ')).collect();
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The values the user changed; every other setting has its default.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Prefs {
    changed: BTreeMap<String, String>,
}

fn file() -> ConfigFile {
    ConfigFile::named("settings.tsv", "settings").lines(|line| line.split_once('\t').is_some_and(|(k, _)| is_kept(k)))
}

/// Whether `settings.tsv` keeps a value for `key` in this version.
fn is_kept(key: &str) -> bool {
    def_of(key).is_some() || REMEMBERED.contains(&key)
}

impl Prefs {
    pub fn load() -> Self {
        Self::from_text(&file().text())
    }

    /// The settings file's text: a key that is no setting (one a past version
    /// wrote, such as `archiveCache`, or a newer one) is ignored; its line stays in the file.
    pub fn from_text(text: &str) -> Self {
        let mut changed = BTreeMap::new();
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('\t') {
                if is_kept(k) {
                    changed.insert(k.to_string(), v.to_string());
                }
            }
        }
        let mut p = Prefs { changed };
        p.children_off();
        p
    }

    /// Turns off every switch whose parent is off (parents before children).
    fn children_off(&mut self) {
        for key in [MCP_CONTROL, MCP_DEVICES] {
            if switch_parent(key).is_some_and(|parent| !self.switch(parent)) {
                self.changed.remove(key);
            }
        }
    }

    pub fn save(&self) {
        let text: String = self.changed.iter().map(|(k, v)| format!("{k}\t{v}\n")).collect();
        file().save(&text);
    }

    /// Every changed setting as `(key, value)`, by key.
    pub fn changed(&self) -> Vec<(String, String)> {
        self.changed.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    pub fn is_changed(&self, key: &str) -> bool {
        self.changed.contains_key(key)
    }

    /// Sets `key` to `value`; back at the default, it is no longer kept.
    /// A switch with a parent ([`switch_parent`]) only turns on while the
    /// parent is on, and turns off with it.
    pub fn set(&mut self, key: &str, value: String) {
        if REMEMBERED.contains(&key) {
            if value == "true" {
                self.changed.insert(key.to_string(), value);
            } else {
                self.changed.remove(key);
            }
            return;
        }
        let Some(d) = def_of(key) else { return };
        if value == "true" && switch_parent(key).is_some_and(|parent| !self.switch(parent)) {
            return;
        }
        let default = match d.kind {
            Kind::Switch(b) => b.to_string(),
            Kind::Number { def, .. } => def.to_string(),
            Kind::Choice { def, .. } => def.to_string(),
            Kind::Theme => crate::zed_theme::DEFAULT_THEME.to_string(),
            Kind::Text { default } => default.to_string(),
            Kind::Folder { .. } | Kind::Path { .. } | Kind::Command { .. } => String::new(),
        };
        if value == default {
            self.changed.remove(key);
        } else {
            self.changed.insert(key.to_string(), value);
        }
        self.children_off();
    }

    pub fn reset(&mut self, key: &str) {
        self.changed.remove(key);
        // The defaults are off: the switches under this one go with it.
        self.children_off();
    }

    pub fn switch(&self, key: &str) -> bool {
        let d = def_of(key).map(|d| d.kind);
        match (self.changed.get(key), d) {
            (Some(v), _) => v == "true",
            (None, Some(Kind::Switch(b))) => b,
            _ => false,
        }
    }

    /// The Live Window: how many lines of a followed file stay (Settings "liveWindow", at least 1).
    pub fn live_window(&self) -> usize {
        self.number("liveWindow").max(1) as usize
    }

    pub fn number(&self, key: &str) -> u64 {
        match (self.changed.get(key).and_then(|v| v.parse().ok()), def_of(key).map(|d| d.kind)) {
            (Some(n), _) => n,
            (None, Some(Kind::Number { def, .. })) => def,
            _ => 0,
        }
    }

    pub fn choice(&self, key: &str) -> String {
        match (self.changed.get(key), def_of(key).map(|d| d.kind)) {
            (Some(v), _) => v.clone(),
            (None, Some(Kind::Choice { def, .. })) => def.to_string(),
            (None, Some(Kind::Theme)) => crate::zed_theme::DEFAULT_THEME.to_string(),
            (None, Some(Kind::Text { default })) => default.to_string(),
            (None, Some(Kind::Folder { .. } | Kind::Path { .. } | Kind::Command { .. })) => String::new(),
            _ => String::new(),
        }
    }

    /// The port of the MCP Server: the setting, or its default when the
    /// kept value is not a port (a hand-edited `settings.tsv`).
    pub fn mcp_port(&self) -> u16 {
        let n = self.number(MCP_PORT);
        if range(MCP_PORT).is_some_and(|r| r.contains(&n)) { n as u16 } else { 47821 }
    }

    /// Setting `key` now, as JSON (a switch: true/false, a number, a choice's
    /// id or a theme's name); `Null` for no such setting.
    pub fn value_json(&self, key: &str) -> Value {
        let Some(d) = def_of(key) else { return Value::Null };
        match d.kind {
            Kind::Switch(_) => json!(self.switch(key)),
            Kind::Number { .. } => json!(self.number(key)),
            Kind::Choice { .. } | Kind::Theme | Kind::Text { .. } | Kind::Folder { .. } | Kind::Path { .. } | Kind::Command { .. } => json!(self.choice(key)),
        }
    }

    /// The family of the Data Font: the name typed, trimmed (the built-in one when none).
    pub fn data_font(&self) -> String {
        self.choice(DATA_FONT).trim().to_string()
    }

    /// The Interface Text Size as a factor (1.0: the default, and for a value
    /// a hand-edited `settings.tsv` made up).
    pub fn interface_scale(&self) -> f32 {
        match self.choice(TEXT_SIZE).as_str() {
            "90" => 0.9,
            "110" => 1.1,
            _ => 1.0,
        }
    }

    /// The size of the Data Font in pt: the setting, or its default when the
    /// kept value is out of range (a hand-edited `settings.tsv`).
    pub fn data_font_size(&self) -> f32 {
        let n = self.number(DATA_FONT_SIZE);
        if (DATA_FONT_SIZE_MIN..=DATA_FONT_SIZE_MAX).contains(&n) { n as f32 } else { DATA_FONT_SIZE_DEFAULT }
    }

}

/// Why an agent cannot change a switch of the Agents page or a Device's box.
pub const USER_ONLY: &str = "only the user can change this, in the app";

/// The settings agents never change: every key of Settings › Agents (MCP
/// Server, Allow control, Allow devices, Port).
pub fn agent_blocked_pref(key: &str) -> bool {
    def_of(key).is_some_and(agent_blocked)
}

/// The Agents page, and a program the app runs (the ADB program, the Editor).
fn agent_blocked(d: &Def) -> bool {
    d.page == SetPage::Agents || matches!(d.kind, Kind::Path { .. } | Kind::Command { .. })
}

/// The keys [`agent_blocked_pref`] refuses, in the page's order.
pub fn agent_blocked_prefs() -> Vec<&'static str> {
    DEFS.iter().filter(|d| agent_blocked(d)).map(|d| d.key).collect()
}

/// A setting change asked over MCP: refused for the Agents page's keys.
pub fn agent_pref_change_allowed(key: &str) -> Result<(), String> {
    if agent_blocked_pref(key) { Err(format!("\"{key}\": {USER_ONLY}")) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_page_ids_open_files_and_memory() {
        for id in ["files", "live", "mem"] {
            assert_eq!(SetPage::from_id(id), Some(SetPage::Files), "{id}");
        }
        assert_eq!(SetPage::from_id("devices"), Some(SetPage::Devices));
        assert_eq!(SetPage::from_id("nope"), None);
    }

    #[test]
    fn appearance_holds_looks_only() {
        let keys: Vec<&str> = DEFS.iter().filter(|d| d.page == SetPage::Appearance).map(|d| d.key).collect();
        assert_eq!(keys, ["theme", APPEARANCE, TEXT_SIZE, DATA_FONT, DATA_FONT_SIZE]);
    }

    #[test]
    fn log_view_reads_as_colors_and_rows() {
        let rows: Vec<(&str, &str)> = DEFS.iter().filter(|d| d.page == SetPage::LogView).map(|d| (d.group, d.key)).collect();
        assert_eq!(rows, [("Colors", "syntaxColor"), ("", "valueColors"), ("", "searchHighlight"), ("Rows", "density"), ("", "timeGap")]);
    }

    #[test]
    fn every_setting_and_where_else_it_is_edited() {
        use Surface::{Command, FocusFindBar};
        let all: Vec<(&str, &[Surface])> = DEFS.iter().map(|d| (d.key, d.also_at)).collect();
        let want: [(&str, &[Surface]); 23] = [
            ("theme", &[Command]),
            (APPEARANCE, &[Command]),
            (TEXT_SIZE, &[]),
            (DATA_FONT, &[]),
            (DATA_FONT_SIZE, &[]),
            ("syntaxColor", &[]),
            ("valueColors", &[]),
            (SEARCH_HIGHLIGHT, &[FocusFindBar, Command]),
            ("density", &[]),
            ("timeGap", &[]),
            ("liveWindow", &[]),
            ("fullRead", &[]),
            ("globFiles", &[]),
            ("warmBudget", &[]),
            ("indexCacheLimit", &[]),
            (DOWNLOAD_DIR, &[]),
            (EDITOR, &[]),
            (ADB_PROGRAM, &[]),
            (ADB_PORT, &[]),
            (MCP_SERVER, &[]),
            (MCP_PORT, &[]),
            (MCP_CONTROL, &[]),
            (MCP_DEVICES, &[]),
        ];
        assert_eq!(all, want);
    }

    #[test]
    fn help_shows_only_where_the_name_does_not_say_it() {
        let bare: Vec<&str> = DEFS.iter().filter(|d| d.short.is_empty()).map(|d| d.key).collect();
        assert_eq!(bare, ["theme", APPEARANCE, TEXT_SIZE, DATA_FONT, DATA_FONT_SIZE, "syntaxColor", "valueColors", "density", DOWNLOAD_DIR]);
        assert!(DEFS.iter().all(|d| !d.help.is_empty()), "the long text stays, for the tooltip");
    }

    #[test]
    fn search_reads_the_long_text_and_the_one_shown() {
        // Only in the long text of a row that shows none.
        assert_eq!(search("never a background").iter().map(|d| d.key).collect::<Vec<_>>(), ["syntaxColor"]);
        // Only in the one sentence shown.
        assert_eq!(search("wins over this").iter().map(|d| d.key).collect::<Vec<_>>(), [ADB_PORT]);
    }

    #[test]
    fn a_value_back_at_its_default_is_not_kept() {
        let mut p = Prefs::default();
        p.set("syntaxColor", "false".into());
        assert!(p.is_changed("syntaxColor") && !p.switch("syntaxColor"));
        p.set("syntaxColor", "true".into());
        assert!(!p.is_changed("syntaxColor"));
    }

    #[test]
    fn search_finds_window_on_its_page() {
        let hits: Vec<&str> = search("WINDOW").iter().map(|d| d.key).collect();
        assert!(hits.contains(&"liveWindow"), "{hits:?}");
        assert!(search("nothing like this").is_empty());
    }

    #[test]
    fn an_old_archive_cache_key_in_the_file_is_ignored() {
        // The Archive Cache Limit is gone (ADR-0028): its key is no setting, and
        // a settings file that still has it loads, with the other keys kept.
        assert!(def_of("archiveCache").is_none());
        assert!(search("archive cache").is_empty());
        let p = Prefs::from_text("archiveCache\t5\nsyntaxColor\tfalse\n");
        assert!(!p.is_changed("archiveCache"));
        assert!(p.is_changed("syntaxColor") && !p.switch("syntaxColor"));
        assert_eq!(p.changed(), vec![("syntaxColor".to_string(), "false".to_string())]);
    }

    #[test]
    fn removed_keys_in_an_old_file_are_ignored_but_pretty_is_remembered() {
        let removed = ["timeHistogram", "sourceCol", "perfMonitor", "indexCache", "loadMore", "globScan", "xferAtOnce", "filesFollow"];
        let text: String = removed.iter().map(|k| format!("{k}\t1\n")).collect();
        let p = Prefs::from_text(&format!("{text}inspectorPretty\ttrue\nsyntaxColor\tfalse\n"));
        for k in removed {
            assert!(def_of(k).is_none() && !p.is_changed(k), "{k}");
        }
        assert!(def_of(INSPECTOR_PRETTY).is_none() && p.switch(INSPECTOR_PRETTY));
        assert!(!p.switch("syntaxColor"));
        let mut p = p;
        p.set(INSPECTOR_PRETTY, "false".into());
        assert!(!p.is_changed(INSPECTOR_PRETTY));
        assert!(def_of(LINE_NUMBERS_HIDDEN).is_none() && !p.switch(LINE_NUMBERS_HIDDEN), "line numbers show unless hidden");
        p.set(LINE_NUMBERS_HIDDEN, "true".into());
        assert_eq!(p.changed().iter().filter(|(k, _)| k == LINE_NUMBERS_HIDDEN).count(), 1);
    }

    #[test]
    fn the_data_font_is_a_name_and_a_size_that_stay_in_range() {
        let mut p = Prefs::default();
        assert_eq!(p.choice(DATA_FONT), "IBM Plex Mono");
        assert_eq!(p.data_font(), "IBM Plex Mono");
        assert_eq!(p.data_font_size(), 12.0);
        p.set(DATA_FONT, "  JetBrains Mono ".into());
        assert!(p.is_changed(DATA_FONT));
        assert_eq!(p.data_font(), "JetBrains Mono");
        p.set(DATA_FONT_SIZE, "24".into());
        assert_eq!(p.data_font_size(), 24.0);
        p.set("density", "compact".into());
        // Back at the defaults, nothing is kept.
        p.set(DATA_FONT, "IBM Plex Mono".into());
        p.set(DATA_FONT_SIZE, "12".into());
        p.set("density", "comfortable".into());
        assert!(p.changed().is_empty());
        // A size out of range in a hand-edited file is the default one.
        let p = Prefs::from_text("dataFontSize\t500\n");
        assert_eq!(p.data_font_size(), 12.0);
        assert!(range(DATA_FONT_SIZE).is_some_and(|r| r.contains(&8) && r.contains(&32) && !r.contains(&33)));
        assert_eq!(search("monospace").first().map(|d| d.key), Some(DATA_FONT));
    }

    #[test]
    fn the_interface_text_size_is_a_factor_of_one_of_its_steps() {
        let mut p = Prefs::default();
        assert_eq!(p.interface_scale(), 1.0);
        p.set(TEXT_SIZE, "110".into());
        assert_eq!(p.interface_scale(), 1.1);
        p.set(TEXT_SIZE, "100".into());
        assert!(!p.is_changed(TEXT_SIZE));
        assert_eq!(Prefs::from_text("textSize\t500\n").interface_scale(), 1.0);
    }

    #[test]
    fn theme_is_first_and_defaults_to_log_nsh_light() {
        assert_eq!(SetPage::ALL[0], SetPage::Appearance);
        let mut p = Prefs::default();
        assert_eq!(p.choice("theme"), "log_nsh Light");
        p.set("theme", "One Dark".into());
        assert!(p.is_changed("theme"));
        p.set("theme", "log_nsh Light".into());
        assert!(!p.is_changed("theme"));
        assert_eq!(search("theme").first().map(|d| d.key), Some("theme"));
    }

    #[test]
    fn plugins_follows_log_formats() {
        let at = |p| SetPage::ALL.iter().position(|x| *x == p).unwrap();
        assert_eq!(at(SetPage::Plugins), at(SetPage::Formats) + 1);
        assert_eq!((SetPage::Plugins.label(), SetPage::Plugins.id()), ("Plugins", "plugins"));
    }

    #[test]
    fn preference_pages_come_first_and_are_the_ones_with_rows() {
        let at = SetPage::ALL.iter().position(|p| p.section() == Section::Libraries).unwrap();
        assert!(SetPage::ALL[at..].iter().all(|p| p.section() == Section::Libraries));
        for p in SetPage::ALL {
            assert_eq!(p.section() == Section::Preferences, DEFS.iter().any(|d| d.page == p), "{p:?}");
        }
    }

    #[test]
    fn agents_follows_devices_and_starts_off() {
        let at = |p| SetPage::ALL.iter().position(|x| *x == p).unwrap();
        assert_eq!(at(SetPage::Agents), at(SetPage::Devices) + 1);
        let p = Prefs::default();
        assert!(!p.switch(MCP_SERVER) && !p.switch(MCP_CONTROL) && !p.switch(MCP_DEVICES));
        assert_eq!((p.number(MCP_PORT), p.mcp_port()), (47821, 47821));
        let agents: Vec<&str> = DEFS.iter().filter(|d| d.page == SetPage::Agents).map(|d| d.key).collect();
        assert_eq!(agents, [MCP_SERVER, MCP_PORT, MCP_CONTROL, MCP_DEVICES]);
        for k in [MCP_SERVER, MCP_CONTROL, MCP_DEVICES, MCP_PORT] {
            assert_eq!(def_of(k).map(|d| d.page), Some(SetPage::Agents));
        }
        assert!(search("mcp").iter().any(|d| d.key == MCP_SERVER));
    }

    #[test]
    fn allow_devices_needs_allow_control_and_goes_off_with_it() {
        let mut p = Prefs::default();
        p.set(MCP_SERVER, "true".into());
        p.set(MCP_DEVICES, "true".into());
        assert!(!p.switch(MCP_DEVICES), "Allow control is off: Allow devices stays off");
        p.set(MCP_CONTROL, "true".into());
        p.set(MCP_DEVICES, "true".into());
        assert!(p.switch(MCP_DEVICES));
        p.set(MCP_CONTROL, "false".into());
        assert!(!p.switch(MCP_CONTROL) && !p.switch(MCP_DEVICES));
        p.set(MCP_CONTROL, "true".into());
        assert!(!p.switch(MCP_DEVICES), "Allow control back on does not bring Allow devices back");
        p.set(MCP_DEVICES, "true".into());
        p.reset(MCP_CONTROL);
        assert!(!p.switch(MCP_DEVICES), "a reset of Allow control turns it off too");
    }

    #[test]
    fn the_permissions_need_the_server_and_go_off_with_it() {
        let mut p = Prefs::default();
        p.set(MCP_CONTROL, "true".into());
        assert!(!p.switch(MCP_CONTROL), "the server is off: Allow control stays off");
        let offs: [fn(&mut Prefs); 2] = [|p| p.set(MCP_SERVER, "false".into()), |p| p.reset(MCP_SERVER)];
        for off in offs {
            p.set(MCP_SERVER, "true".into());
            p.set(MCP_CONTROL, "true".into());
            p.set(MCP_DEVICES, "true".into());
            assert!(p.switch(MCP_DEVICES));
            off(&mut p);
            assert!(!p.switch(MCP_CONTROL) && !p.switch(MCP_DEVICES));
        }
        // A kept file with a permission on under a server that is off reads as off.
        let p = Prefs::from_text("mcpControl\ttrue\nmcpDevices\ttrue\n");
        assert!(!p.switch(MCP_CONTROL) && !p.switch(MCP_DEVICES));
    }

    #[test]
    fn a_port_out_of_range_falls_back_to_the_default() {
        let mut p = Prefs::default();
        p.set(MCP_PORT, "50100".into());
        assert_eq!(p.mcp_port(), 50100);
        p.set(MCP_PORT, "80".into());
        assert_eq!(p.mcp_port(), 47821);
        assert!(!range(MCP_PORT).unwrap().contains(&80) && range("liveWindow").is_none());
    }

    #[test]
    fn numbers_read_with_group_marks() {
        assert_eq!(parse_number("200,000"), Some(200_000));
        assert_eq!(parse_number("abc"), None);
    }

    #[test]
    fn agents_never_change_their_own_switches() {
        // The ADB program and the Editor are programs the app runs: the user's too.
        assert_eq!(agent_blocked_prefs(), [EDITOR, ADB_PROGRAM, MCP_SERVER, MCP_PORT, MCP_CONTROL, MCP_DEVICES]);
        for k in agent_blocked_prefs() {
            let err = agent_pref_change_allowed(k).unwrap_err();
            assert!(err.contains("only the user"), "{err}");
        }
        assert_eq!(agent_pref_change_allowed("syntaxColor"), Ok(()));
    }
}
