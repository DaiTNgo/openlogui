//! Agent Tabs' Views reached from tests (`tests/agent_tab_views.rs`, task
//! 2.8 of the openspec change `agent-group-mcp`): a bridge of its own onto
//! the UI thread, as `mcp::rows::testing` has, and what a test does there
//! (open an Agent Tab, set its Search or Filter, read what it found).
//! `view` None is the user's View (the window's own signals).

use crate::view::{TabView};
use crate::highlight::SpaceHighlightsExt as _;
use super::bridge::{WsBridge, WsHandle};
use crate::ws::{GroupId, ViewId, Ws};
use log_core::filter::{FilterPass, ValueState};
use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

static WANTED: AtomicBool = AtomicBool::new(false);
static HANDLE: Mutex<Option<WsHandle>> = Mutex::new(None);
thread_local! {
    static BRIDGE: RefCell<Option<WsBridge>> = const { RefCell::new(None) };
}

/// The next window starts a bridge (call before the engine starts).
pub fn enable() {
    WANTED.store(true, Ordering::Relaxed);
}

/// Called by the root component: starts the bridge if a test wants it.
pub(crate) fn install(w: Ws) {
    if WANTED.load(Ordering::Relaxed) {
        let b = super::bridge::start(w);
        *HANDLE.lock().unwrap() = Some(b.handle());
        BRIDGE.with(|s| *s.borrow_mut() = Some(b));
    }
}

fn handle() -> WsHandle {
    HANDLE.lock().unwrap().clone().expect("view_testing::enable() before the app starts")
}

async fn on_ui<T: Send + 'static>(f: impl FnOnce(Ws) -> T + Send + 'static) -> T {
    handle().on_ui(f).await.expect("the UI thread answers")
}

fn view_of(w: Ws, view: Option<u32>) -> TabView {
    crate::view::actions::view(w, view.map_or(ViewId::USER, ViewId)).expect("no such View")
}

/// What a View holds and has worked out, as a test reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    /// The Log Space it shows, as read (None: not read).
    pub space: Option<u64>,
    pub query: String,
    pub regex: bool,
    /// Search's Matches (rows), and whether a scan is still waiting.
    pub matches: Vec<usize>,
    pub searching: bool,
    /// The rows that pass the Filter (None: every row, or not worked out yet).
    pub passing: Option<Vec<usize>>,
    /// The lines its Focus Tabs list.
    pub listed: Vec<usize>,
    pub selected: Option<usize>,
}

/// The id of the Log Space the log tab shows.
pub async fn shown_space() -> Option<u64> {
    on_ui(|w| w.file.with_untracked(|f| f.as_ref().map(|f| f.id))).await
}

/// Opens (or gives) the Agent Tab of group `group` on the Log Space `space`: its View id.
pub async fn open_agent_tab(group: u32, space: u64) -> Option<u32> {
    on_ui(move |w| crate::view::actions::open_agent_tab(w, GroupId(group), space, None).map(|v| v.0)).await
}

/// Sets View `view`'s Search field and Regex switch.
pub async fn set_search(view: Option<u32>, query: &str, regex: bool) {
    let query = query.to_string();
    on_ui(move |w| {
        let v = view_of(w, view);
        v.regex.set(regex);
        v.query.set(query);
    })
    .await
}

/// Shows only `value` of column `key` in View `view`'s Filter (other values as they were).
pub async fn show_only(view: Option<u32>, key: &str, value: &str) {
    let (key, value) = (key.to_string(), value.to_string());
    on_ui(move |w| {
        let v = view_of(w, view);
        let mut f = v.filter.get_untracked();
        f.set_value(&key, &value, ValueState::Show);
        v.filter.set(f);
    })
    .await
}

/// Selects line `n` of View `view` (an Agent Tab's: nothing scrolls).
pub async fn select(view: Option<u32>, n: usize) {
    on_ui(move |w| view_of(w, view).selected.set(Some(n))).await
}

/// What View `view` holds now.
pub async fn seen(view: Option<u32>) -> Seen {
    on_ui(move |w| {
        let v = view_of(w, view);
        let (matches, compiled) = v.found.with_untracked(|m| (m.rows.to_vec(), m.compiled.is_some()));
        Seen {
            space: v.file.with_untracked(|f| f.as_ref().map(|f| f.id)),
            query: v.query.get_untracked(),
            regex: v.regex.get_untracked(),
            matches: if compiled { matches } else { Vec::new() },
            searching: v.pending.get_untracked(),
            passing: v.passing.with_untracked(|p| match p.as_ref().map(|p| &p.rows) {
                Some(FilterPass::Rows(r)) => Some(r.to_vec()),
                _ => None,
            }),
            listed: match (v.file.get_untracked(), crate::focus::tabs::for_reader(w, v.into())) {
                (Some(f), Some(lines)) => lines.read(&f.space).0.to_vec(),
                _ => Vec::new(),
            },
            selected: v.selected.get_untracked(),
        }
    })
    .await
}

/// The tabs: each one's Log Space and Agent Group (None: the user's).
pub async fn tabs() -> Vec<(u64, Option<u32>)> {
    on_ui(|w| w.tabs.with_untracked(|v| v.iter().map(|t| (t.space, t.group.map(|g| g.0))).collect())).await
}

/// Closes the user's tab of the Log Space `space`.
pub async fn close_user_tab(space: u64) {
    on_ui(move |w| {
        if let Some(i) = w.tabs.with_untracked(|v| v.iter().position(|t| t.is_user() && t.space == space && t.part.is_none())) {
            crate::view::tabs::close_tab(w, i);
        }
    })
    .await
}

/// Whether the Log Space `space` keeps its lines read.
pub async fn is_loaded(space: u64) -> bool {
    on_ui(move |w| w.spaces.with_untracked(|v| v.iter().any(|e| e.id == space && e.loaded.is_some()))).await
}

// ----- Agent Groups (tests/agent_groups.rs, task 3.7) ------------------------

/// An Agent Group as a test reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupSeen {
    pub name: String,
    pub follow: bool,
    pub busy: bool,
    /// Its Agent Tabs show (not folded into its chip).
    pub open: bool,
    /// Its place among the group colours (`agent_group::group_colors`).
    pub color: usize,
    /// Its Agent Tabs' Views, in tab order.
    pub tabs: Vec<u32>,
}

/// Opens an Agent Group named `name`: its key and code.
pub async fn open_group(name: Option<String>) -> Result<(u32, String), String> {
    on_ui(move |w| crate::spaces::agent_groups::open_group(w, name).map(|(g, code)| (g.0, code))).await
}

/// The key of the group whose code is `code`.
pub async fn group_by_code(code: String) -> Result<u32, String> {
    on_ui(move |w| crate::spaces::agent_groups::group_by_code(w, &code).map(|g| g.0)).await
}

/// Opens (or gives) group `group`'s Agent Tab on the Log Space `space`: its View.
pub async fn open_group_tab(group: u32, space: u64) -> Result<u32, String> {
    on_ui(move |w| crate::view::agent_groups::open_group_tab(w, GroupId(group), space, None).map(|v| v.0)).await
}

/// Group `group` as it is now (None: closed).
pub async fn group(group: u32) -> Option<GroupSeen> {
    on_ui(move |w| {
        let g = crate::spaces::agent_groups::group(w, GroupId(group))?;
        Some(GroupSeen { name: g.name, follow: g.follow, busy: g.busy > 0, open: g.open, color: g.color, tabs: crate::spaces::agent_groups::group_tabs(w, GroupId(group)).into_iter().map(|(_, t)| t.view.0).collect() })
    })
    .await
}

/// Follow agent of group `group` on or off (as its chip's menu does).
pub async fn set_follow(group: u32, on: bool) {
    on_ui(move |w| crate::spaces::agent_groups::set_follow(w, GroupId(group), on)).await
}

/// What the MCP layer does after a call of group `group` changed View `view`.
pub async fn agent_touched(group: u32, view: u32) {
    on_ui(move |w| crate::view::agent_groups::agent_touched(w, GroupId(group), ViewId(view))).await
}

/// A call of group `group`'s agent starts (`true`) or ends.
pub async fn group_busy(group: u32, on: bool) {
    on_ui(move |w| crate::spaces::agent_groups::group_busy(w, GroupId(group), on)).await
}

/// Close group (as its chip's menu does).
pub async fn close_group(group: u32) {
    on_ui(move |w| crate::view::agent_groups::close_group(w, GroupId(group))).await
}

/// The View the log tab shows (0: the user's).
pub async fn shown_view() -> u32 {
    on_ui(|w| w.shown.get_untracked().0).await
}

/// "Apply to my view" of the Agent Tab of View `view` (as its button does).
pub async fn apply_to_my_view(view: u32) {
    on_ui(move |w| crate::view::agent_groups::apply_to_my_view(w, ViewId(view))).await
}

/// ⌘Z.
pub async fn undo() {
    on_ui(|w| w.undo()).await
}

/// Whether column `key` shows in View `view`.
pub async fn col_on(view: Option<u32>, key: &str) -> bool {
    let key = key.to_string();
    on_ui(move |w| view_of(w, view).cols.with_untracked(|c| c.on(&key))).await
}

/// Switches column `key` of View `view` (on to off, or back).
pub async fn flip_col(view: Option<u32>, key: &str) {
    let key = key.to_string();
    on_ui(move |w| view_of(w, view).cols.update(|c| c.flip(&key))).await
}

/// Sets View `view`'s Time Range (as typed).
pub async fn set_time_range(view: Option<u32>, from: &str, to: &str) {
    let (from, to) = (from.to_string(), to.to_string());
    on_ui(move |w| {
        let v = view_of(w, view);
        v.time_from.set(from);
        v.time_to.set(to);
    })
    .await
}

/// View `view`'s Time Range (as typed).
pub async fn time_range(view: Option<u32>) -> (String, String) {
    on_ui(move |w| {
        let v = view_of(w, view);
        (v.time_from.get_untracked(), v.time_to.get_untracked())
    })
    .await
}

/// The tabs `spaces.json` would get now, read back as the app starts with
/// them: each one's Log Space and Agent Group (None: the user's).
pub async fn tabs_after_restart() -> Vec<(u64, Option<u32>)> {
    on_ui(|w| {
        let f = crate::spaces::entry::SpacesFile::from_json(&crate::spaces::entry::SpacesFile::now(w).to_json()).expect("spaces.json reads back");
        f.tabs.iter().map(|t| (t.space, t.group.map(|g| g.0))).collect()
    })
    .await
}

/// Puts `line` in the status line after the tabs, as an open under way does.
pub async fn set_status(line: &str) {
    let line = line.to_string();
    on_ui(move |w| crate::spaces::set_status(w, line)).await
}

/// Opens the file `path` as a new Log Space (read in the background).
pub async fn open_new_space(path: std::path::PathBuf) {
    on_ui(move |w| crate::spaces::open::open_new_space(w, vec![path], None, Vec::new())).await
}

/// Every Log Space's id, in sidebar order.
pub async fn space_ids() -> Vec<u64> {
    on_ui(|w| w.spaces.with_untracked(|v| v.iter().map(|e| e.id).collect())).await
}

/// Shows the Agent Tab of View `view` (as a press on its tab does).
pub async fn show_view(view: u32) {
    on_ui(move |w| crate::view::actions::show_view(w, ViewId(view))).await
}

/// Every Command of the registry that asks but takes no `args` (task 4.8).
pub async fn asking_without_args() -> Vec<String> {
    on_ui(|w| w.palette.commands().with_untracked(|v| crate::command::asking_without_args(v))).await
}

/// Runs Command `id` on View `view` with `args`, as an agent named "test"
/// (where the Command Palette would not list it, refused with the reason).
pub async fn run_command(view: Option<u32>, id: &str, args: serde_json::Value) -> Result<serde_json::Value, String> {
    let id = id.to_string();
    on_ui(move |w| {
        let c = w.palette.commands().with_untracked(|v| v.iter().find(|c| *c.id == *id).cloned()).ok_or_else(|| format!("no command {id}"))?;
        let view = view.map_or(ViewId::USER, ViewId);
        crate::palette::available(w, view, &c).map_err(str::to_string)?;
        crate::command::args::check(Some(&args), c.args)?;
        // As `mcp::cmds` runs it: what it does knows that an agent acts.
        crate::ws::acting(Some("test"), || c.call(&crate::command::ctx::Ctx::on(w, view, args, Some("test".into()))))
    })
    .await
}

/// The status bar's note now ("" with none).
pub async fn note() -> String {
    on_ui(|w| w.toast.with_untracked(|t| t.as_ref().map(|t| t.text.clone()).unwrap_or_default())).await
}

/// The tool `get_state` with `args`, as a client sends them.
pub async fn get_state(args: serde_json::Value) -> Result<serde_json::Value, String> {
    let a = serde_json::from_value(args).map_err(|e| e.to_string())?;
    super::get_state::get_state(&handle(), a, &super::target::Who::default()).await
}

/// The tool `close_tab` on the user's tab, as a client sends it (needs Allow control).
pub async fn close_shown_tab() -> Result<serde_json::Value, String> {
    let a = super::groups::CloseTab { target: Some("user".into()), group: None };
    super::groups::close_tab(&handle(), a, &super::target::Who::default()).await
}

// ----- Commands with args on a View (tests/view_commands.rs, task 5.11) ------

/// One column of a View's Filter: its key, the Filter Values it shows and
/// hides (folded), and its Custom Values shown and hidden.
#[derive(Debug, Clone, PartialEq)]
pub struct FilterCol {
    pub key: String,
    pub show: Vec<String>,
    pub hide: Vec<String>,
    pub custom: Vec<String>,
    pub hidden_custom: Vec<String>,
}

/// View `view`'s Filter: its columns with a condition, and whether it is paused.
pub async fn filter_of(view: Option<u32>) -> (Vec<FilterCol>, bool) {
    on_ui(move |w| {
        view_of(w, view).filter.with_untracked(|f| {
            let cols = f
                .columns
                .iter()
                .map(|c| FilterCol { key: c.condition.column.clone(), show: c.condition.values.clone(), hide: c.hidden.clone(), custom: c.condition.custom.clone(), hidden_custom: c.hidden_custom.clone() })
                .collect();
            (cols, f.paused)
        })
    })
    .await
}

/// The key the Bookmarks and Markers of what View `view` shows are kept by (`SharedSpace::key`).
pub async fn space_key(view: Option<u32>) -> Option<u64> {
    on_ui(move |w| view_of(w, view).file.with_untracked(|f| f.as_ref().map(|f| f.key()))).await
}

/// A Bookmark as a test reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct BookmarkSeen {
    pub id: u64,
    pub space: u64,
    pub rows: Vec<usize>,
    pub note: String,
    pub list: u32,
    pub by: Option<String>,
}

/// Every Bookmark, in order.
pub async fn bookmarks() -> Vec<BookmarkSeen> {
    on_ui(|w| w.marks.kept().with_untracked(|k| k.bookmarks.iter().map(|b| BookmarkSeen { id: b.id, space: b.space, rows: b.rows.to_vec(), note: b.note.clone(), list: b.list, by: b.by.clone() }).collect())).await
}

/// The Bookmarks lists, the open one, and the names given to lists.
pub async fn bookmark_lists() -> (Vec<u32>, u32, Vec<(u32, String)>) {
    on_ui(|w| (w.marks.lists().get_untracked(), w.marks.list().get_untracked(), w.marks.names().get_untracked())).await
}

/// The Markers of row `row` of `space` (a `SharedSpace::key`): each one's bytes and who painted it.
pub async fn markers(space: u64, row: usize) -> Vec<(std::ops::Range<usize>, Option<String>)> {
    on_ui(move |w| w.marks.kept().with_untracked(|k| k.markers.iter().filter(|m| m.space == space && m.row == row).flat_map(|m| m.marks.iter().map(|t| (t.range.clone(), t.by.clone()))).collect())).await
}

/// The Highlight Rules: each one's id, condition as listed, and switch.
pub async fn rules() -> Vec<(u64, String, bool)> {
    on_ui(|w| w.hl.rules().with_untracked(|v| v.iter().map(|r| (r.id, r.text.clone(), r.on)).collect())).await
}

/// The Highlight Rules in force in View `view` (None: the user's), as
/// [`rules`] lists the ones of the tab shown: an Agent Tab has its own list.
pub async fn rules_of(view: Option<u32>) -> Vec<(u64, String, bool)> {
    on_ui(move |w| {
        let Some(h) = crate::highlight::of_view::highlights_of(w, view.map_or(ViewId::USER, ViewId)) else { return Vec::new() };
        log_core::hl_template_store::with(|s| h.effective_now(s)).into_iter().map(|r| (r.id, r.text, r.on)).collect()
    })
    .await
}

/// View `view`'s Focus Tabs (number, Focus Find, Find Filter) and the place
/// of the open one. The user's open tab's Find is the pane's (not here).
pub async fn focus_tabs(view: Option<u32>) -> (Vec<(u32, String, bool)>, usize) {
    on_ui(move |w| {
        let v = view_of(w, view);
        (v.focus_tabs.with_untracked(|t| t.iter().map(|t| (t.number, t.find.clone(), t.find_filter)).collect()), v.focus_active.get_untracked())
    })
    .await
}

/// The window's Line Selection (rows selected in the gutter).
pub async fn line_selection() -> Vec<usize> {
    on_ui(|w| w.marks.lines().get_untracked()).await
}

// ----- Workspace, Log Space, Settings and Devices Commands (tests/agent_commands.rs, tasks 4.5, 5.8–5.10)

/// A Command of the registry as a test reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct CmdSeen {
    pub id: String,
    pub asks: bool,
    /// Listed in the Command Palette.
    pub palette: bool,
    /// `needs` as `list_commands` writes it (control, devices).
    pub needs: &'static str,
    /// The argument that names its Device.
    pub device_arg: Option<&'static str>,
    /// As the Command Palette lists it ("Group: Title").
    pub name: String,
    /// Its arguments: name, and whether required.
    pub args: Vec<(&'static str, bool)>,
    /// The Keymap command it runs, by its `keymap.json` id.
    pub keymap: Option<&'static str>,
}

/// Every Command of the registry now.
pub async fn registry() -> Vec<CmdSeen> {
    on_ui(|w| {
        w.palette.commands().with_untracked(|v| {
            v.iter()
                .map(|c| CmdSeen { id: c.id.to_string(), name: c.name(), asks: c.asks, palette: c.palette, needs: c.needs.word(), device_arg: c.device_arg, args: c.args.iter().map(|a| (a.name, a.required)).collect(), keymap: c.keymap.map(|k| k.id()) })
                .collect()
        })
    })
    .await
}

/// A Log Space as a test reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceSeen {
    pub id: u64,
    pub name: String,
    /// Its files' names, in order.
    pub files: Vec<String>,
    pub live: bool,
    /// A tab reads it now.
    pub loaded: bool,
}

/// Every Log Space, in sidebar order.
pub async fn spaces() -> Vec<SpaceSeen> {
    on_ui(|w| {
        w.spaces.with_untracked(|v| {
            v.iter()
                .map(|e| SpaceSeen {
                    id: e.id,
                    name: e.loaded.as_ref().map_or_else(|| e.name.clone(), |s| s.name.clone()),
                    files: e.loaded.as_ref().map_or_else(|| e.names.clone(), |s| s.files.iter().map(|f| f.name.clone()).collect()),
                    live: e.kind == crate::spaces::entry::SpaceKind::Live,
                    loaded: e.loaded.is_some(),
                })
                .collect()
        })
    })
    .await
}

/// Setting `key` now (a switch: true/false; a number; a choice's id; a theme's name).
pub async fn setting(key: &str) -> serde_json::Value {
    let key = key.to_string();
    on_ui(move |w| w.set.prefs().with_untracked(|p| p.value_json(&key))).await
}

/// Sets `key` to `value` as the user does in Settings (Allow control…).
pub async fn set_setting(key: &str, value: &str) {
    let (key, value) = (key.to_string(), value.to_string());
    on_ui(move |w| crate::settings::set_value(w, &key, value)).await
}

/// Every Shortcut of Command `id` now (a Keymap one), as nsh writes keystrokes (`mod+alt+e`).
pub async fn shortcuts(id: &str) -> Vec<String> {
    let id = id.to_string();
    on_ui(move |w| {
        let k = w.palette.commands().with_untracked(|v| v.iter().find(|c| *c.id == *id).and_then(|c| c.keymap));
        k.map(|k| w.palette.keymap().with_untracked(|m| m.shortcuts(k).iter().map(crate::kit::stroke_of).collect())).unwrap_or_default()
    })
    .await
}

/// A saved Device as a test reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceSeen {
    pub name: String,
    pub host: String,
    pub user: String,
    pub port: u16,
    pub tags: Vec<String>,
    /// Its Device Variables, in order.
    pub variables: Vec<(String, String)>,
    /// "Agents may use this Device".
    pub agents: bool,
    /// Connected now.
    pub connected: bool,
}

/// Every saved Device, by name.
pub async fn devices() -> Vec<DeviceSeen> {
    on_ui(|w| {
        w.dev.list().get_untracked().into_iter().map(|d| DeviceSeen { connected: w.dev.rt_of(&d.name).conn == crate::devices::Conn::On, name: d.name, host: d.host, user: d.user, port: d.port, tags: d.tags, variables: d.variables, agents: d.agents }).collect()
    })
    .await
}

/// Ticks (or unticks) "Agents may use this Device" of `name`, as the user does in its Settings.
pub async fn let_agents_use(name: &str, on: bool) {
    let name = name.to_string();
    on_ui(move |w| {
        let mut d = w.dev.get(&name).expect("no such Device");
        d.agents = on;
        crate::devices::cmds::save_device(w, &name, &d, false).expect("saved");
    })
    .await
}
