//! Terminal Commands: their files, read and parsed. A Command Set is one
//! `commands.toml`; the Terminal and the Commands dock both read [`Loaded`].
//!
//! # `commands.toml`
//!
//! The project's commands are in `.logviewer/commands.toml`, in the folder of
//! the shown Log Space's first file or the nearest folder above it that has
//! one; the user's own are in `commands.toml` of the app's config folder. A
//! Live Log Space's files are on its Device, so it looks from the first Log
//! Space open from this Mac instead, else from the folder the app started in.
//! Named Command Sets are in `command-sets/<name>.toml` of the config folder,
//! each used in the Projects (folders) its `projects = [...]` lists and run
//! on the Devices its `devices = [...]` lists (none: every Device); the
//! Commands dock (`commands`) makes and edits them. A name taken twice is the
//! Project's first, then a Set's, then the user's (the others are hidden).
//! All are read again when they change. The format:
//!
//! ```toml
//! # What /launch <screen> runs on the Device; {screen} is the screen typed.
//! launch = "adb shell am start -W -d 'myapp://{screen}'"
//!
//! [[command]]
//! name = "checkout"                     # typed as /checkout
//! args = "<order>"                      # what it takes (shown in the list)
//! about = "Place a test order on staging"
//! run = "curl -s -X POST https://stg-api.internal/checkout -d order={1}"
//! key = "ctrl+1"                        # its shortcut, as nsh writes keys (`cmd` or ⌘: Ctrl off macOS)
//! types = ["ssh"]                       # the Connection Types it runs on (none: every type)
//! ask = true                            # asks "Run /checkout on prod-2?" before it runs
//!
//! [[command]]
//! name = "smoke"
//! about = "Open home, then check the api"
//! run = ["/launch home", "!systemctl is-active api"]
//! ```
//!
//! `run` is one step or a list of steps run in order: a step starting with
//! `/` is another Terminal Command, any other is a shell command on the
//! Device (a leading `!` is allowed). `{args}` is all that was typed after
//! the name, `{1}` … `{9}` its words; `\{1}` is the text `{1}` itself, and
//! the shell's `${NAME}` is never a value. A shortcut is bound through the Command
//! Palette's registry (id `terminal./<name>`), so the Keymap lists it; a
//! command that takes args opens the Terminal with its name typed instead of
//! running.
//!
//! `types` names the Connection Types a command runs on (`ssh`, `adb`,
//! `serial`, `telnet`, `browser`; none: `ssh` and `adb`, the only types that
//! run commands): it is not offered on a Device of another type, and does not
//! run there. Serial, Telnet and Browser never run a command. `ask` makes
//! it ask before it runs, wherever it is run from; an agent (MCP) cannot
//! answer that question, so it never runs one that asks.

use log_core::device::{Device, Kind};
use crate::files::paths::{Platform, config_dir};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Where a Terminal Command comes from.
#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    Built,
    Project(PathBuf),
    /// "My commands": the user's own file, in every Project.
    User(PathBuf),
    /// A named Command Set (`command-sets/<name>.toml` in the config folder).
    Set(PathBuf),
}

impl Source {
    /// The file it comes from (none for a built-in).
    pub fn file(&self) -> Option<&Path> {
        match self {
            Source::Built => None,
            Source::Project(f) | Source::User(f) | Source::Set(f) => Some(f),
        }
    }
}

/// What a Command Set is: one `commands.toml`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SetKind {
    /// `.logviewer/commands.toml` of the Project: in this Project only.
    Project,
    /// The user's `commands.toml`: in every Project.
    Mine,
    /// A named Set: in the Projects it lists.
    Named,
}

/// A Command Set: a named file of commands, used in the Projects chosen for
/// it, run on the Devices chosen for it (none: every Device).
#[derive(Clone, PartialEq, Debug)]
pub struct CmdSet {
    pub name: String,
    pub file: PathBuf,
    pub kind: SetKind,
    /// The Projects (their folders) it is used in; Mine and the Project's own say nothing.
    pub projects: Vec<PathBuf>,
    /// Device names, or `#tag`s; empty: every Device.
    pub devices: Vec<String>,
    /// Used in this Project.
    pub here: bool,
    /// Its file is there (the Project's and Mine are Sets before they have one).
    pub made: bool,
    pub cmds: Vec<TermCmd>,
}

impl CmdSet {
    /// "My commands", or the Set's name.
    pub fn label(&self) -> String {
        match self.kind {
            SetKind::Mine => "My commands".to_string(),
            SetKind::Project => "Project".to_string(),
            SetKind::Named => self.name.clone(),
        }
    }
    /// Whether it runs on `d` (a Device, or none yet).
    pub fn runs_on(&self, d: Option<&Device>) -> bool {
        self.devices.is_empty() || d.is_some_and(|d| self.devices.iter().any(|x| match x.strip_prefix('#') {
            Some(tag) => d.tags.iter().any(|t| t.trim_start_matches('#') == tag),
            None => *x == d.name,
        }))
    }
    /// `every Device`, or the names and tags ticked.
    pub fn scope(&self) -> String {
        if self.devices.is_empty() { "every Device".to_string() } else { self.devices.join(", ") }
    }
}

/// A Terminal Command: `/name args`.
#[derive(Clone, PartialEq, Debug)]
pub struct TermCmd {
    /// Without the `/`.
    pub name: String,
    pub args: String,
    pub about: String,
    /// The steps it runs (empty for a built-in).
    pub run: Vec<String>,
    /// Its shortcut as nsh writes keys, or "".
    pub key: String,
    /// The Connection Types it runs on; empty: `[Ssh, Adb]`, the types that run commands.
    pub types: Vec<Kind>,
    /// It asks "Run /name on <device>?" before it runs.
    pub ask: bool,
    pub from: Source,
}

impl TermCmd {
    /// Whether it runs on a Device of type `k`: only SSH and ADB run commands,
    /// so Serial, Telnet and Browser never do, whatever `types` says. No type
    /// written is `[Ssh, Adb]`.
    pub fn runs_on_kind(&self, k: Kind) -> bool {
        k.runs_commands() && (self.types.is_empty() || self.types.contains(&k))
    }
    /// "SSH", "SSH or ADB": the types it runs on, as the Devices dock names them
    /// (none written: the ones that run commands).
    pub fn types_text(&self) -> String {
        let kinds = if self.types.is_empty() { Kind::command_kinds() } else { self.types.clone() };
        kinds.iter().map(|k| k.label()).collect::<Vec<_>>().join(" or ")
    }
    /// Its types (a hand-written `types = ["adb"]`) name only types that
    /// cannot run commands: it runs nowhere. None named is every type that can.
    pub fn runs_nowhere(&self) -> bool {
        nowhere_text(&self.types).is_some()
    }
    /// Why it does not run, when it runs nowhere: "/adbonly runs nowhere: its
    /// Connection Types (ADB) cannot run commands", as the Commands tab says it
    /// ([`nowhere_text`]).
    pub fn nowhere_error(&self) -> Option<String> {
        self.runs_nowhere().then(|| format!("/{} runs nowhere: its Connection Types ({}) cannot run commands", self.name, types_list(&self.types)))
    }
}

/// What the Commands tab says in place of a command's Connection Types when
/// they name only types that cannot run commands: "Its Connection Types
/// (ADB) cannot run commands: it runs nowhere". `None` when it runs somewhere
/// (none named: every type that can).
pub fn nowhere_text(types: &[Kind]) -> Option<String> {
    (!types.is_empty() && !types.iter().any(|k| k.runs_commands())).then(|| format!("Its Connection Types ({}) cannot run commands: it runs nowhere", types_list(types)))
}

/// "ADB", "ADB, Serial": types in a list.
fn types_list(types: &[Kind]) -> String {
    types.iter().map(|k| k.label()).collect::<Vec<_>>().join(", ")
}

/// A Connection Type as `commands.toml` writes it (`ssh`).
pub fn kind_of_word(word: &str) -> Option<Kind> {
    let word = word.trim().to_lowercase();
    Kind::ALL.into_iter().find(|k| k.word() == word)
}

/// The built-in commands: their name, args, what they do, what the Settings page shows them running, shortcut.
pub(crate) const BUILT: [(&str, &str, &str, &str, &str); 4] = [
    ("launch", "<screen>", "Open a screen of the app on the test device", "/launch home", "ctrl+shift+l"),
    ("bookmark", "[note]", "Bookmark the lines the last command caused", "/bookmark payment timeout", ""),
    ("clear", "", "Clear the Terminal", "", "ctrl+l"),
    ("help", "", "List every command and key", "", ""),
];

pub fn builtins() -> Vec<TermCmd> {
    BUILT.iter().map(|(n, a, about, runs, k)| TermCmd { name: n.to_string(), args: a.to_string(), about: about.to_string(), run: vec![runs.to_string()], key: k.to_string(), types: Vec::new(), ask: false, from: Source::Built }).collect()
}

/// One `commands.toml`.
#[derive(Deserialize, Default, Debug)]
#[serde(deny_unknown_fields)]
struct FileDef {
    launch: Option<String>,
    /// A named Set's Projects (their folders) and Devices.
    #[serde(default)]
    projects: Vec<String>,
    #[serde(default)]
    devices: Vec<String>,
    #[serde(default)]
    command: Vec<CmdDef>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct CmdDef {
    name: String,
    #[serde(default)]
    args: String,
    #[serde(default, alias = "description")]
    about: String,
    run: Steps,
    #[serde(default)]
    key: String,
    /// The Connection Types it runs on (`ssh`, `adb`, `serial`, `telnet`).
    #[serde(default)]
    types: Vec<String>,
    /// Ask before running.
    #[serde(default)]
    ask: bool,
}

#[derive(Deserialize, Debug)]
#[serde(untagged)]
enum Steps {
    One(String),
    Many(Vec<String>),
}

/// What the `commands.toml` files hold now.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Loaded {
    /// The project's file, when there is one.
    pub project: Option<PathBuf>,
    /// This Project's folder (where `.logviewer/` is, or would be).
    pub root: Option<PathBuf>,
    pub user: PathBuf,
    /// The commands usable here: the Project's, then the Sets' used here, then
    /// Mine's; a name already taken is hidden by the first one.
    pub cmds: Vec<TermCmd>,
    /// Every Command Set: the Project's, Mine, then the named ones (by name).
    pub sets: Vec<CmdSet>,
    /// The project's (else the user's) `launch`.
    pub launch: Option<String>,
    /// Why a file could not be read.
    pub errors: Vec<String>,
    /// When each file was last changed (to read again only on a change).
    pub(crate) stamp: Vec<Option<SystemTime>>,
}

/// What is said of a name [`name_ok`] refuses.
pub const BAD_NAME: &str = "A name is letters, digits, - and _";

/// Whether `name` (without its `/`) can be a command's.
pub fn name_ok(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

/// The last part of a path, to show: a Set's file, a Project's folder.
pub fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// A part of a step.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Piece<'a> {
    Text(&'a str),
    /// `{name}`: a value goes there, if there is one of that name.
    Value(&'a str),
    /// `\{name}`: the text `{name}` itself.
    Literal(&'a str),
}

/// Whether `{name}` can be a value of a script: a name, or `1` … `9`.
fn value_name(name: &str) -> bool {
    let digits = name.chars().all(|c| c.is_ascii_digit());
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') && (!digits || (name.len() == 1 && name != "0"))
}

/// The parts of `step`. The shell's `${NAME}`, the `{{…}}` of a template and a `{` with a space after it
/// (a group of commands) are text.
pub(crate) fn pieces(step: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    // Where the text not given yet starts, and where to look on.
    let (mut from, mut i) = (0, 0);
    while let Some(at) = step[i..].find('{').map(|n| i + n) {
        let Some(end) = step[at + 1..].find(['{', '}']).map(|n| at + 1 + n) else { break };
        if step[end..].starts_with('{') {
            i = end;
            continue;
        }
        i = end + 1;
        let name = &step[at + 1..end];
        let before = &step[..at];
        if name.is_empty() || name.contains(char::is_whitespace) || before.ends_with('$') || (before.ends_with('{') && step[i..].starts_with('}')) {
            continue;
        }
        let literal = before.ends_with('\\') && value_name(name);
        let text = &step[from..if literal { at - 1 } else { at }];
        if !text.is_empty() {
            out.push(Piece::Text(text));
        }
        out.push(if literal { Piece::Literal(name) } else { Piece::Value(name) });
        from = i;
    }
    if from < step.len() {
        out.push(Piece::Text(&step[from..]));
    }
    out
}

/// Whether the value `name` goes in `step`.
pub(crate) fn has_value(step: &str, name: &str) -> bool {
    pieces(step).contains(&Piece::Value(name))
}

/// The step that runs exactly the shell line `line`: what would be a value in it is written `\{name}`,
/// and a line that starts as a `/command` or with the shell's `!` gets a `!` before it.
pub fn shell_step(line: &str) -> String {
    let line = line.trim();
    let mut out = if line.starts_with(['/', '!']) { "!".to_string() } else { String::new() };
    for p in pieces(line) {
        match p {
            Piece::Text(t) => out.push_str(t),
            Piece::Value(n) if value_name(n) => out.push_str(&format!("\\{{{n}}}")),
            Piece::Value(n) => out.push_str(&format!("{{{n}}}")),
            // Its own `\` is text too.
            Piece::Literal(n) => out.push_str(&format!("\\\\{{{n}}}")),
        }
    }
    out
}

/// The values a script takes, in order: `{service}`, not `{args}` / `{1}` / `{device}`.
pub fn vars_of(script: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in pieces(script) {
        let Piece::Value(v) = p else { continue };
        if value_name(v) && !["args", "device", "user"].contains(&v) && !v.chars().all(|c| c.is_ascii_digit()) && !out.iter().any(|x| x == v) {
            out.push(v.to_string());
        }
    }
    out
}

/// What the command takes, from its script; a script of `{1}` / `{args}` keeps what it had.
pub fn args_for(script: &str, had: &str) -> String {
    let v = vars_of(script);
    if v.is_empty() { if has_value(script, "1") || has_value(script, "args") { had.to_string() } else { String::new() } } else { v.iter().map(|x| format!("<{x}>")).collect::<Vec<_>>().join(" ") }
}

/// Parses one `commands.toml`.
pub fn parse(text: &str, from: Source) -> Result<(Vec<TermCmd>, Option<String>), String> {
    parse_set(text, from).map(|(c, l, _, _)| (c, l))
}

/// Parses one `commands.toml`, with a named Set's Projects and Devices.
fn parse_set(text: &str, from: Source) -> Result<(Vec<TermCmd>, Option<String>, Vec<String>, Vec<String>), String> {
    let def: FileDef = toml::from_str(text).map_err(|e| e.message().to_string())?;
    let (projects, devices) = (def.projects.clone(), def.devices.clone());
    let mut out = Vec::new();
    for c in def.command {
        let name = c.name.trim().trim_start_matches('/').to_string();
        if !name_ok(&name) {
            return Err(format!("“{}” is not a command name: letters, digits, - and _", c.name));
        }
        let run = match c.run {
            Steps::One(s) => vec![s],
            Steps::Many(v) => v,
        };
        let mut types = Vec::new();
        for t in &c.types {
            let Some(k) = kind_of_word(t) else {
                return Err(format!("/{name}: “{t}” is not a Connection Type: {}", Kind::ALL.map(|k| k.word()).join(", ")));
            };
            if !types.contains(&k) {
                types.push(k);
            }
        }
        out.push(TermCmd { name, args: c.args, about: c.about, run, key: to_stroke(&c.key), types, ask: c.ask, from: from.clone() });
    }
    Ok((out, def.launch, projects, devices))
}

/// What is said of two commands whose keys differ in their files and are one
/// key on `platform`: `⌘1` and `⌃1` are both Ctrl+1 off macOS.
fn key_clashes(cmds: &[TermCmd], platform: Platform) -> Vec<String> {
    let pressed = |key: &str| {
        let mut parts: Vec<&str> = key.split('+').map(|p| if p == "mod" && platform != Platform::MacOs { "ctrl" } else { p }).collect();
        parts.sort_unstable();
        parts.dedup();
        parts.join("+")
    };
    let mut out = Vec::new();
    for (i, c) in cmds.iter().enumerate().filter(|(_, c)| !c.key.is_empty()) {
        if let Some(first) = cmds[..i].iter().find(|x| x.key != c.key && !x.key.is_empty() && pressed(&x.key) == pressed(&c.key)) {
            out.push(format!("/{} and /{} have the same key here: {}", first.name, c.name, crate::kit::shortcut_label(&c.key, platform)));
        }
    }
    out
}

/// `⌃⇧1` or `ctrl+shift+1` -> `ctrl+shift+1`. ⌘, as a sign or a word, is
/// `mod` (⌘ on macOS, Ctrl elsewhere), as in the Keymap: nsh reads `cmd` as
/// the Windows key off macOS.
fn to_stroke(k: &str) -> String {
    let k = k.trim();
    if k.is_empty() || k.contains('+') {
        let part = |p: &str| match p.trim() {
            "cmd" | "command" | "super" => "mod".to_string(),
            p => p.to_string(),
        };
        return k.to_lowercase().split('+').map(part).collect::<Vec<_>>().join("+");
    }
    let mut parts = Vec::new();
    let mut key = String::new();
    for ch in k.chars() {
        match ch {
            '⌃' => parts.push("ctrl".to_string()), // key-sign-ok: reads the signs a file has
            '⇧' => parts.push("shift".to_string()), // key-sign-ok: as above
            '⌥' => parts.push("alt".to_string()), // key-sign-ok: as above
            '⌘' => parts.push("mod".to_string()), // key-sign-ok: as above
            c => key.push(c),
        }
    }
    parts.push(key.to_lowercase());
    parts.join("+")
}

/// The project's `commands.toml` for files in `dir`: in it or the nearest folder above.
pub fn project_file(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().map(|d| d.join(".logviewer").join("commands.toml")).find(|f| f.is_file())
}

pub fn user_file() -> PathBuf {
    config_dir().join("commands.toml")
}

/// The folder of the named Command Sets.
pub fn sets_dir() -> PathBuf {
    config_dir().join("command-sets")
}

/// The named Sets' files, by name.
pub(crate) fn set_files() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(sets_dir()).map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect()).unwrap_or_default();
    v.sort();
    v
}

/// A Set's name: its file's.
pub fn set_name(f: &Path) -> String {
    f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// Whether `projects` (as a Set lists them) has the Project at `root`.
fn lists(projects: &[PathBuf], root: Option<&Path>) -> bool {
    root.is_some_and(|r| projects.iter().any(|p| p == r))
}

pub(crate) fn stamp(f: &Path) -> Option<SystemTime> {
    std::fs::metadata(f).and_then(|m| m.modified()).ok()
}

/// Reads the project's file, the named Sets and the user's file (blocking, small files).
pub fn load(root: Option<PathBuf>, project: Option<PathBuf>) -> Loaded {
    let user = user_file();
    let named = set_files();
    let mut stamps = vec![project.as_deref().and_then(stamp), stamp(&user)];
    stamps.extend(named.iter().map(|f| stamp(f)));
    let mut out = Loaded { project: project.clone(), root: root.clone(), user: user.clone(), stamp: stamps, ..Loaded::default() };
    let mut user_launch = None;
    let mut files: Vec<(PathBuf, Source, SetKind)> = Vec::new();
    // The Project's own Set shows even before its file is made.
    let pf = project.clone().or_else(|| root.as_ref().map(|r| r.join(".logviewer").join("commands.toml")));
    if let Some(f) = pf {
        files.push((f.clone(), Source::Project(f), SetKind::Project));
    }
    for f in named {
        files.push((f.clone(), Source::Set(f), SetKind::Named));
    }
    files.push((user.clone(), Source::User(user.clone()), SetKind::Mine));
    for (f, from, kind) in files {
        let text = super::store::read_text(&f);
        // One that cannot be read is there too.
        let made = !matches!(text, Ok(None));
        let name = match kind {
            SetKind::Project => root.as_ref().and_then(|r| r.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Project".into()),
            SetKind::Mine => "Mine".to_string(),
            SetKind::Named => set_name(&f),
        };
        let mut set = CmdSet { name, file: f.clone(), kind, projects: Vec::new(), devices: Vec::new(), here: kind != SetKind::Named, made, cmds: Vec::new() };
        let read = text.and_then(|t| parse_set(&t.unwrap_or_default(), from.clone()).map_err(|e| format!("{}: {e}", f.display())));
        match read {
            Ok((cmds, launch, projects, devices)) => {
                set.projects = projects.into_iter().map(PathBuf::from).collect();
                set.devices = devices;
                if kind == SetKind::Named {
                    set.here = lists(&set.projects, root.as_deref());
                }
                for c in &cmds {
                    if BUILT.iter().any(|b| b.0 == c.name) {
                        out.errors.push(format!("{}: /{} is already a command", f.display(), c.name));
                        continue;
                    }
                    // A name already taken here stays the first one's (the other is hidden).
                    if set.here && !out.cmds.iter().any(|x| x.name == c.name) {
                        out.cmds.push(c.clone());
                    }
                }
                set.cmds = cmds.into_iter().filter(|c| !BUILT.iter().any(|b| b.0 == c.name)).collect();
                match kind {
                    SetKind::Mine => user_launch = launch,
                    SetKind::Project => out.launch = launch,
                    SetKind::Named => {}
                }
            }
            Err(e) => out.errors.push(e),
        }
        out.sets.push(set);
    }
    out.launch = out.launch.or(user_launch);
    let clashes = key_clashes(&out.cmds, Platform::current());
    out.errors.extend(clashes);
    out
}

impl Loaded {
    /// The command `name` of the Set file `file` (`None`: a built-in), as it is now.
    pub fn command_at(&self, file: Option<&Path>, name: &str) -> Option<TermCmd> {
        match file {
            None => builtins().into_iter().find(|c| c.name == name),
            Some(f) => self.sets.iter().find(|s| s.file == f)?.cmds.iter().find(|c| c.name == name).cloned(),
        }
    }
    /// What the Commands dock shows: the commands without their steps, and
    /// without the files' stamps. A keystroke in a Script changes only those,
    /// so a memo of this stays equal and the dock's rows are not made again.
    pub fn without_steps(&self) -> Loaded {
        let mut l = self.clone();
        l.stamp.clear();
        for c in l.cmds.iter_mut().chain(l.sets.iter_mut().flat_map(|s| s.cmds.iter_mut())) {
            c.run.clear();
        }
        l
    }
    /// Whether `/name` asks before it runs: it, or a command its steps run.
    pub fn asks(&self, name: &str) -> bool {
        self.asker(name).is_some()
    }
    /// The command that makes `/name` ask before it runs: itself, else the
    /// first command its steps run (followed in order, nested too) that asks.
    /// `None`: it does not ask.
    pub fn asker(&self, name: &str) -> Option<String> {
        fn go(l: &Loaded, name: &str, depth: usize) -> Option<String> {
            // As deep as the steps are followed when it runs (`engine`).
            if depth > 4 {
                return None;
            }
            let c = l.cmds.iter().find(|c| c.name == name)?;
            if c.ask {
                return Some(c.name.clone());
            }
            c.run.iter().filter_map(|s| s.trim().strip_prefix('/')).find_map(|s| go(l, s.split_whitespace().next().unwrap_or(""), depth + 1))
        }
        go(self, name, 0)
    }
    /// The Set a command comes from.
    pub fn set_of(&self, from: &Source) -> Option<&CmdSet> {
        let f = from.file()?;
        self.sets.iter().find(|s| s.file == f)
    }
    /// The command `c` of a Set used here is hidden by: the label of the Set whose `/name` is used instead.
    pub fn hidden_by(&self, c: &TermCmd) -> Option<String> {
        let first = self.cmds.iter().find(|x| x.name == c.name)?;
        (first.from != c.from).then(|| self.set_of(&first.from).map(|s| s.label()).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_takes_its_named_values() {
        assert_eq!(vars_of("sudo systemctl restart {service}\nsystemctl status {service} | head -{n}"), vec!["service", "n"]);
        assert!(vars_of("echo {1} {args} {device}").is_empty());
        // Text: written so, the shell's own, a template's. A group of commands hides no value.
        assert!(vars_of("awk '\\{print}' ${TAG} --format '{{end}}{{.Name}}' {a,b} {}").is_empty());
        assert_eq!(vars_of("cd ~/app && { ./deploy.sh {env} || echo failed; }"), vec!["env"]);
        // `{user}` is the Device's, as `{device}`: never asked.
        assert!(vars_of("ssh {user}@{device} uptime").is_empty());
        assert_eq!(args_for("chown {user} {path}", ""), "<path>");
        assert_eq!(args_for("restart {service}", ""), "<service>");
        assert_eq!(args_for("curl -d order={1}", "<order>"), "<order>");
        assert_eq!(args_for("df -h", "<x>"), "");
    }

    #[test]
    fn a_name_is_letters_digits_dash_and_underscore() {
        assert!(name_ok("restart-api_2"));
        assert!(!name_ok("") && !name_ok("a b") && !name_ok("a/b"));
    }

    #[test]
    fn a_shell_line_as_a_step() {
        for (line, step) in [
            ("ls {} \\;", "ls {} \\;"),
            ("stash@{1}", "stash@\\{1}"),
            ("grep -E '^[0-9]{3} {10} {1,2}'", "grep -E '^[0-9]\\{3} {10} {1,2}'"),
            ("a ${1} {{end}} \\{print}", "a ${1} {{end}} \\\\{print}"),
            ("/usr/bin/tool", "!/usr/bin/tool"),
            ("! grep x", "!! grep x"),
        ] {
            assert_eq!(shell_step(line), step);
        }
        assert_eq!(pieces("a{b}\\{c}$"), [Piece::Text("a"), Piece::Value("b"), Piece::Literal("c"), Piece::Text("$")]);
    }

    #[test]
    fn parses_commands_and_launch() {
        let text = r#"
launch = "am start {screen}"
[[command]]
name = "checkout"
args = "<order>"
about = "Place a test order"
run = "curl -d order={1}"
key = "⌃1"
[[command]]
name = "smoke"
run = ["/launch home", "!systemctl is-active api"]
"#;
        let (cmds, launch) = parse(text, Source::User(PathBuf::from("x"))).unwrap();
        assert_eq!(launch.as_deref(), Some("am start {screen}"));
        assert_eq!(cmds.len(), 2);
        assert_eq!(cmds[0].key, "ctrl+1");
        assert_eq!(cmds[1].run, vec!["/launch home", "!systemctl is-active api"]);
        assert!(parse("[[command]]\nname = \"a b\"\nrun = \"x\"", Source::Built).is_err());
        assert!(parse("[[command]]\nname = \"a\"\nrun = \"x\"\nwat = 1", Source::Built).is_err());
    }

    #[test]
    fn the_command_key_is_ctrl_off_macos() {
        for (written, stroke) in [("⌘1", "mod+1"), ("cmd+1", "mod+1"), ("Shift+Command+K", "shift+mod+k"), ("mod+1", "mod+1"), ("⌃1", "ctrl+1"), ("⌥⇧x", "alt+shift+x"), ("", "")] {
            assert_eq!(to_stroke(written), stroke, "{written}");
        }
        let label = |k: &str, p| crate::kit::shortcut_label(&to_stroke(k), p);
        assert_eq!((label("⌘1", Platform::MacOs), label("⌘1", Platform::Windows)), ("⌘1".to_string(), "Ctrl+1".to_string()));
        assert_eq!((label("⌃1", Platform::MacOs), label("⌃1", Platform::Windows)), ("⌃1".to_string(), "Ctrl+1".to_string()));
        let text = "[[command]]\nname = \"a\"\nrun = \"x\"\nkey = \"⌘1\"\n[[command]]\nname = \"b\"\nrun = \"x\"\nkey = \"⌃1\"\n[[command]]\nname = \"c\"\nrun = \"x\"\nkey = \"⌃2\"\n";
        let (cmds, _) = parse(text, Source::Built).unwrap();
        assert!(key_clashes(&cmds, Platform::MacOs).is_empty());
        assert_eq!(key_clashes(&cmds, Platform::Windows), ["/a and /b have the same key here: Ctrl+1"]);
    }

    #[test]
    fn parses_types_and_ask() {
        let text = r#"
[[command]]
name = "restart"
run = "sudo systemctl restart api"
types = ["ssh", "SSH", "adb"]
ask = true
[[command]]
name = "safe"
run = ["/restart", "df -h"]
[[command]]
name = "plain"
run = "df -h"
"#;
        let (cmds, _) = parse(text, Source::User(PathBuf::from("x"))).unwrap();
        assert_eq!(cmds[0].types, vec![Kind::Ssh, Kind::Adb]);
        assert!(cmds[0].ask);
        assert_eq!(cmds[0].types_text(), "SSH or ADB");
        assert!(cmds[0].runs_on_kind(Kind::Adb) && !cmds[0].runs_on_kind(Kind::Serial));
        // No type written is SSH and ADB: Serial, Telnet and Browser never run it.
        assert!(cmds[2].types.is_empty() && !cmds[2].ask);
        assert!(cmds[2].runs_on_kind(Kind::Ssh) && cmds[2].runs_on_kind(Kind::Adb));
        assert!(!cmds[2].runs_on_kind(Kind::Serial) && !cmds[2].runs_on_kind(Kind::Telnet) && !cmds[2].runs_on_kind(Kind::Browser));
        assert_eq!(cmds[2].types_text(), "SSH or ADB");
        // SSH and ADB can run commands: neither runs nowhere.
        assert!(!cmds[0].runs_nowhere() && !cmds[2].runs_nowhere() && cmds[0].nowhere_error().is_none());
        let e = parse("[[command]]\nname = \"a\"\nrun = \"x\"\ntypes = [\"usb\"]", Source::Built).unwrap_err();
        assert!(e.contains("usb") && e.contains("ssh, adb, serial, telnet, browser"), "{e}");
        assert!(parse("[[command]]\nname = \"a\"\nrun = \"x\"\nask = \"yes\"", Source::Built).is_err());
        // A command that runs one that asks asks too.
        let l = Loaded { cmds, ..Loaded::default() };
        assert!(l.asks("restart") && l.asks("safe") && !l.asks("plain") && !l.asks("nope"));
        // Which one asks: itself, or the one its steps run.
        assert_eq!(l.asker("restart").as_deref(), Some("restart"));
        assert_eq!(l.asker("safe").as_deref(), Some("restart"));
        assert_eq!(l.asker("plain"), None);
    }

    #[test]
    fn types_that_cannot_run_commands_run_nowhere() {
        let text = "[[command]]\nname = \"portonly\"\nrun = \"echo port\"\ntypes = [\"serial\", \"telnet\", \"browser\"]\n";
        let (cmds, _) = parse(text, Source::User(PathBuf::from("x"))).unwrap();
        assert!(cmds[0].runs_nowhere());
        assert_eq!(nowhere_text(&cmds[0].types).as_deref(), Some("Its Connection Types (Serial, Telnet, Browser) cannot run commands: it runs nowhere"));
        assert_eq!(cmds[0].nowhere_error().as_deref(), Some("/portonly runs nowhere: its Connection Types (Serial, Telnet, Browser) cannot run commands"));
        // ADB can: a command for ADB and Serial runs somewhere.
        assert_eq!(nowhere_text(&[Kind::Adb, Kind::Serial]), None);
    }

    /// The "Run on" list offers only Devices of a type that runs commands.
    #[test]
    fn run_on_lists_only_ssh_and_adb_devices() {
        let cmd = |types: Vec<Kind>| TermCmd { name: "tail".into(), args: String::new(), about: String::new(), run: vec!["tail -f x".into()], key: String::new(), types, ask: false, from: Source::Built };
        let devices: Vec<Device> = [("prod-2", Kind::Ssh), ("tv-box", Kind::Adb), ("board-01", Kind::Serial), ("router-old", Kind::Telnet), ("chrome-dev", Kind::Browser)].iter().map(|(n, k)| Device::new(n, *k)).collect();
        let run_on = |c: &TermCmd| -> Vec<&str> { devices.iter().filter(|d| c.runs_on_kind(d.kind)).map(|d| d.name.as_str()).collect() };
        // No Connection Type written: SSH and ADB, never the others.
        assert_eq!(run_on(&cmd(Vec::new())), vec!["prod-2", "tv-box"]);
        // Written ones narrow it; the types that never run commands add nothing.
        assert_eq!(run_on(&cmd(vec![Kind::Ssh])), vec!["prod-2"]);
        assert_eq!(run_on(&cmd(vec![Kind::Adb, Kind::Telnet])), vec!["tv-box"]);
        assert!(run_on(&cmd(vec![Kind::Serial, Kind::Telnet, Kind::Browser])).is_empty());
    }

    #[test]
    fn finds_the_project_file_up_the_tree() {
        let root = std::env::temp_dir().join(format!("log_nsh_term_up_{}", std::process::id()));
        let deep = root.join("a/b/c");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(root.join(".logviewer")).unwrap();
        std::fs::write(root.join(".logviewer/commands.toml"), "").unwrap();
        assert_eq!(project_file(&deep), Some(root.join(".logviewer/commands.toml")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
