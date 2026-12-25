//! The tool `get_state` (openspec `agent-group-mcp`, task 7.6): what the
//! window has open, and one View in full (`target`: an Agent Tab, or
//! `user`, the tab the user is looking at). `include` adds the big parts:
//! `bookmarks`, `highlight_rules`, `settings`, `log_formats`, and the lists
//! to pick from (`themes`, `fonts`, `keymap`, `storage`, `performance`: `state_lists`). Reads
//! untracked on the UI thread; changes nothing. No Sign-in Prompt answer,
//! password, token, key file or Server id is ever in it.

use crate::view::{TabView};
use crate::mcp::agent_groups::group_color;
use crate::mcp::state_lists;
use crate::highlight::SpaceHighlightsExt as _;
use log_core::hl_template::{AUTO_DETECT_KEY, FormatKey};
use log_core::hl_template_store as templates;
use crate::mcp::target::{Who, enter, resolve, tab_id};
use log_core::prefs::{self, Kind as PrefKind, MCP_CONTROL, MCP_DEVICES, MCP_SERVER};
use crate::spaces::entry::SpaceKind;
use crate::ws::{GroupId, LeftPanel, Page, Panel, StripTab, ViewId, Ws};
use log_core::filter::FilterPass;
use log_core::scope::Scope;
use serde_json::{Value, json};

pub const GET_STATE_DESC: &str = "What the log_nsh window has open: every Log Space (id, name, static or live, `row_order` (`received`, `time`, `file` or `auto`: whether the rows `read_rows` gives are in the order lines came, by time, file after file, or by time with rotated files in sequence), its files with paths, whether a tab has read it, `made_by` when an agent made it), the user's tabs in order and the one shown (or the page shown, such as Settings), the Agent Groups with their Agent Tabs (yours marked `mine` when you send `group`), each tab with `watch` (on Watch: it reads new lines while not shown; at most 3 tabs), the docks and panels, the status bar's note, the Devices (name, connection type, connected or not, `agents` whether agents may use it, and the open `tabs` of a connected Browser) and the three permission switches. A Log Space with a Scope also has `scope` there (same shape as in `view`). `view`: the View of `target` (one of your Agent Tab ids, or \"user\" for the tab the user is looking at, the default): rows (the kept rows: lines its Scope dropped are not rows), rows passing its Filter, `scope` of its Log Space (`applied`: it drops lines; `off`: Show all lines is on; `columns` with each column's `show`, `show_containing`, `hide`, `hide_containing`; `dropped`: lines its files dropped; `held_outside`: lines a live Log Space still holds that the Scope does not keep), Search with Regex and Matches, Filter (each column's Show and Hide values) and Time Range, columns shown and hidden, the selected row, Focus Tabs with Focus Find and Find Filter, Follow (null for a tab not on screen: it does not scroll) and Pause (live); none while the user looks at a page. `include` adds: \"bookmarks\" (Bookmarks lists with their rows and who made each), \"highlight_rules\" (the Highlight Rules of `target` in force, with the Highlight Template it follows and whether it was edited away from it), \"settings\" (every setting and its value), \"log_formats\" (each Log Format and Auto-detect with the names and ★ of its Highlight Templates, read only), \"themes\" (the names `theme.select` takes, their appearances, the one in use), \"fonts\" (the font families of this computer, the Data Font in use), \"keymap\" (every Keymap command with its Shortcuts, its Command Palette Command if it has one, and Shortcuts two commands hold), \"storage\" (Index Cache, Archive Cache, Remote Copies: folder, bytes, files), \"performance\" (the Performance Monitor's mode and latest numbers), \"terminal_commands\" (every Command Set with whether it is used here and the Devices it runs on, and each Terminal Command's steps, `ask`, Connection Types, pin and what its last run from the Commands tab printed; agents organize them with the commands.* Commands of list_commands but never write a step: `commands.new` and `commands.import` are refused). `mcp`: the MCP Server's `state` (off, running or failed) and port, never the token. More `include` parts: \"kept_bookmarks\" (the Bookmarks kept with Log Spaces not read now: their list, note, files and number of lines), \"inspector\" (the block of the selected row, or of `row`, as the Inspector shows it: raw text, pretty JSON, the Time band's Δt), \"history\" (the Search and Focus Find histories), \"search_hits\" (the rows matching the View's Search, 200 from `from_hit`: row, time, level, message), \"file_formats\" (each open Log Space with the Log Format it reads with, and each file's format when read alone and the one its name picks), \"plugins\" (the installed Reader Plugins: version, kind, settings, the Log Formats using each, last read, why one cannot be used; read only: only the user installs, reloads or removes one), \"recent\" (the Open picker's Recent list, newest first: `index` for workspace.open_recent, name, verb open/follow/copy, device, paths, glob, ago). \"bookmarks\" gives every list with its `name`, whether it is `open`, and its cards in order: `id`, rows, `file`, `first_line`..`last_line`, `time` (the clock of its first line, then the Δt), `note`, `by`, `gone_lines` (`file`, `seq`, `line`, `name`), and whether it is the `target` of \"+ Add lines\" or the `last` one. \"log_formats\" also gives each format's `fields`, `template_error`, `reader` (none, otlp or a Reader Plugin with its settings) and `used_by` (open Log Spaces). `view` also has: `levels` (errors and warnings as the status bar counts them), `search.position` (\"2 of 5\"), `selection` (the Line Selection of the tab on screen: its rows and Δt), `columns.order` with each column's manual width, and for a Live Log Space `live` (`paused_since`, `unseen`, the lines each file holds and has `waiting`, Breaks, seconds until a lost file is tried again, whether Load more has older lines). `undo` says what Undo would take back. `docks.bottom` has `layout`: its `columns` (each with its `groups` left to right, the `open` one and `width`), `windows` (groups in a window of their own), `absent` (groups this Log Space has none of), and `search_highlight`. Each Device also has its `transfers` (finished ones too), `settings` (port, user, jump, default logs, ADB logcat buffers and app, Variable names only: never a secret), `forwards` with their state (only the user changes Port Forwards), an ADB Device's `apps` once read and `bug_report` progress, and `shell_tail`, the last lines of a connected, agent-allowed Device's Shell, read only. Changes nothing.";

/// What `include` may name.
pub const INCLUDES: &[&str] = &["bookmarks", "kept_bookmarks", "highlight_rules", "settings", "log_formats", "themes", "fonts", "keymap", "storage", "performance", "terminal_commands", "inspector", "history", "search_hits", "file_formats", "plugins", "recent"];

/// What `get_state` reads off the UI thread first (a blocking read), for `state_of`.
#[derive(Default)]
struct Slow {
    fonts: Option<std::sync::Arc<Vec<crate::settings::font_picker::Family>>>,
    storage: Option<Value>,
}

/// Arguments of `get_state`.
#[derive(Default, serde::Deserialize, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct GetState {
    /// The View to give in full: one of your Agent Tab ids, or "user" (default) for the tab the user is looking at.
    #[serde(default)]
    pub target: Option<String>,
    /// Your group's code (from open_group): your group is marked `mine`.
    #[serde(default)]
    pub group: Option<String>,
    /// Big parts to add: "bookmarks", "kept_bookmarks", "highlight_rules", "settings", "log_formats", "themes", "fonts", "keymap", "storage", "performance", "terminal_commands", "inspector", "history", "search_hits", "file_formats", "plugins", "recent".
    #[serde(default)]
    pub include: Option<Vec<String>>,
    /// With `include: ["inspector"]`: the row whose block to give (default: the View's selected row).
    #[serde(default)]
    pub row: Option<usize>,
    /// With `include: ["search_hits"]`: the first Match to give (0-based, default 0); up to 200 rows of it.
    #[serde(default)]
    pub from_hit: Option<usize>,
}

pub async fn get_state(ui: &crate::mcp::bridge::WsHandle, a: GetState, who: &Who) -> Result<Value, String> {
    let include: Vec<String> = a.include.clone().unwrap_or_default().into_iter().map(|s| s.trim().to_ascii_lowercase()).collect();
    if let Some(bad) = include.iter().find(|i| !INCLUDES.contains(&i.as_str())) {
        return Err(format!("`include` \"{bad}\": use any of {}", INCLUDES.join(", ")));
    }
    let _busy = enter(ui, a.group.clone(), a.target.clone(), who).await?;
    // The font list and the folder sizes are read off the UI thread.
    let mut slow = Slow::default();
    if include.iter().any(|i| i == "fonts") {
        slow.fonts = match ui.on_ui(state_lists::known_fonts).await.map_err(|e| e.to_string())? {
            Some(known) => Some(known),
            None => Some(std::sync::Arc::new(tokio::task::spawn_blocking(crate::settings::font_picker::read_system).await.map_err(|e| e.to_string())?)),
        };
    }
    if include.iter().any(|i| i == "storage") {
        let s = ui.on_ui(state_lists::storage_settings).await.map_err(|e| e.to_string())?;
        slow.storage = Some(tokio::task::spawn_blocking(move || state_lists::storage(&s)).await.map_err(|e| e.to_string())?);
    }
    ui.on_ui(move |w| nsh_core::prelude::untracked(|| state_of(w, a, &include, slow))).await.map_err(|e| e.to_string())?
}

fn kind(k: SpaceKind) -> &'static str {
    match k {
        SpaceKind::Static => "static",
        SpaceKind::Live => "live",
    }
}

fn page_json(p: &Page) -> Value {
    let (kind, name) = match p {
        Page::Settings => ("settings", None),
        Page::LogFormat(n) => ("log_format", Some(n.clone())),
        Page::Device(n) => ("device", Some(n.clone())),
        Page::Command(n) => ("command", Some(n.clone())),
        Page::Compare(id) => ("compare", Some(id.to_string())),
    };
    json!({ "kind": kind, "name": name, "title": p.label() })
}

/// How many rows pass View `v`'s Filter and Time Range, once worked out
/// for the rows it shows now (None: still being worked out, or no rows).
pub fn passing_count(v: &TabView) -> Option<usize> {
    let key = v.file.with_untracked(|f| f.as_ref().map(|f| f.key()))?;
    v.passing.with_untracked(|p| {
        p.as_ref().filter(|p| p.space == key).map(|p| match &p.rows {
            FilterPass::All { rows } => *rows,
            FilterPass::Rows(r) => r.len(),
        })
    })
}

/// The Scope of a Log Space as `get_state` gives it: `applied` (it has a
/// condition and is not off), `off` ("Show all lines"), the conditions per
/// column (`show`, `show_containing`, `hide`, `hide_containing`, as the
/// Filter's), `dropped` (lines its files dropped at ingest) and
/// `held_outside` (lines a live Log Space still holds that the Scope does
/// not keep). Pure: the counts come from the caller.
fn scope_json(scope: &Scope, dropped: u64, held_outside: u64) -> Value {
    let columns: Vec<Value> = scope
        .columns
        .iter()
        .filter(|c| c.is_active())
        .map(|c| {
            json!({
                "column": c.condition.column,
                "show": c.condition.values,
                "show_containing": c.condition.custom,
                "hide": c.hidden,
                "hide_containing": c.hidden_custom,
            })
        })
        .collect();
    let mut out = json!({
        "applied": scope.is_applied(),
        "off": scope.off,
        "columns": columns,
        "dropped": dropped,
        "held_outside": held_outside,
    });
    // The patterns Hide pattern put in the Scope (change `line-patterns`), only when there are some.
    if !scope.patterns.is_empty() {
        out["hide_patterns"] = json!(scope.patterns.iter().map(|t| t.text()).collect::<Vec<_>>());
    }
    out
}

/// [`scope_json`] of Log Space `id`, with the counts its files keep (0 while it is not live).
fn scope_of_space(w: Ws, id: u64) -> Value {
    let (held_outside, dropped) = crate::live::scope_counts(id).map(|(o, d, _)| (o, d)).unwrap_or((0, 0));
    scope_json(&crate::live::scope::scope_of(w, id), dropped, held_outside)
}

/// `get_state`, on the UI thread (untracked): changes nothing.
fn state_of(w: Ws, a: GetState, include: &[String], slow: Slow) -> Result<Value, String> {
    let page = w.page.get_untracked();
    // The View of `target` (default: the user's), and the caller's group.
    let target = a.target.as_deref().map(str::trim).filter(|t| !t.is_empty()).unwrap_or(crate::mcp::target::USER);
    let on = resolve(w, Some(target), a.group.as_deref(), false)?;
    let mine: Option<GroupId> = crate::mcp::target::group_of(w, a.group.as_deref())?;
    let spaces: Vec<Value> = w.spaces.with_untracked(|v| {
        v.iter()
            .map(|e| {
                let files: Vec<Value> = match &e.loaded {
                    Some(sp) => sp.files.iter().map(|f| json!({ "name": f.name, "path": f.path.display().to_string(), "missing": f.missing })).collect(),
                    None => e
                        .sources
                        .iter()
                        .enumerate()
                        .map(|(i, s)| json!({ "name": e.names.get(i).cloned().unwrap_or_default(), "path": s.label() }))
                        .collect(),
                };
                let mut out = json!({ "id": e.id, "name": e.name, "kind": kind(e.kind), "row_order": e.row_order().name(), "files": files, "loaded": e.loaded.is_some(), "made_by": e.made_by });
                // The Scope, for a Log Space that has one: its rows are the kept lines only.
                if !e.scope.is_empty() {
                    let (held_outside, dropped) = crate::live::scope_counts(e.id).map(|(o, d, _)| (o, d)).unwrap_or((0, 0));
                    out["scope"] = scope_json(&e.scope, dropped, held_outside);
                }
                out
            })
            .collect()
    });
    let file_name = |id: u64, part: Option<usize>| -> Option<String> {
        let i = part?;
        w.spaces.with_untracked(|v| {
            let e = v.iter().find(|e| e.id == id)?;
            e.loaded.as_ref().and_then(|sp| sp.files.get(i).map(|f| f.name.clone())).or_else(|| e.names.get(i).cloned())
        })
    };
    let all_tabs = w.tabs.get_untracked();
    let shown_i = if page.is_none() { crate::spaces::show::shown_tab(w) } else { None };
    let preview = w.preview.tab().get_untracked();
    // The user's tabs: their place among the user's tabs (`tab`).
    let tabs: Vec<Value> = all_tabs
        .iter()
        .enumerate()
        .filter(|(_, t)| t.is_user())
        .map(|(i, t)| json!({ "space": t.space, "file": file_name(t.space, t.part), "pinned": t.pinned, "preview": preview.as_ref() == Some(&StripTab::Log(t.space, t.part)), "shown": shown_i == Some(i), "watch": t.watch }))
        .collect();
    let groups: Vec<Value> = w.groups.list().with_untracked(|v| {
        v.iter()
            .map(|g| {
                let gtabs: Vec<Value> = all_tabs
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.group == Some(g.id))
                    .map(|(i, t)| {
                        let rows = crate::view::actions::view(w, t.view).and_then(|v| v.file.with_untracked(|f| f.as_ref().map(|f| f.space.len())));
                        json!({ "tab": tab_id(t.view), "space": t.space, "file": file_name(t.space, t.part), "rows": rows, "shown": shown_i == Some(i), "watch": t.watch })
                    })
                    .collect();
                // The code is never given: only its own client holds it.
                json!({
                    "name": g.name,
                    "mine": mine == Some(g.id),
                    "color": crate::kit::css_hex(group_color(&crate::kit::tokens::Palette::now(), g.color)),
                    "follow": g.follow,
                    "busy": g.busy > 0,
                    "open": g.open,
                    "tabs": gtabs,
                })
            })
            .collect()
    });
    let pages: Vec<Value> = w.pages.with_untracked(|v| {
        v.iter()
            .map(|p| {
                let mut j = page_json(p);
                j["preview"] = json!(preview.as_ref() == Some(&StripTab::Page(p.clone())));
                j
            })
            .collect()
    });
    let shown = match &page {
        Some(p) => json!({ "kind": "page", "page": page_json(p) }),
        None => match shown_i.and_then(|i| all_tabs.get(i).map(|t| (i, *t))) {
            Some((_, t)) if !t.is_user() => json!({ "kind": "agent_tab", "tab": tab_id(t.view), "space": t.space }),
            Some((i, t)) => json!({ "kind": "log", "tab": all_tabs[..i].iter().filter(|t| t.is_user()).count(), "space": t.space }),
            None => json!({ "kind": "none" }),
        },
    };
    // The View of `target`: none for the user while a page shows.
    let view = if on.user && page.is_some() { None } else { crate::view::actions::view(w, on.view).and_then(|v| view_of(w, &v)) };
    let left = w.left.get_untracked().map(|l| match l {
        LeftPanel::Spaces => "log_spaces",
        LeftPanel::Devices => "devices",
        LeftPanel::Commands => "commands",
    });
    let panel = match w.panel.get_untracked() {
        Panel::Scope => "scope",
        Panel::Filter => "filter",
        Panel::Highlights => "highlights",
        Panel::Columns => "columns",
    };
    let bottom_tab = crate::bottom::open_group(w).map_or_else(String::new, |k| format!("{k:?}").to_ascii_lowercase());
    let mut out = json!({
        "spaces": spaces,
        "tabs": tabs,
        "groups": groups,
        "pages": pages,
        "shown": shown,
        "target": if on.user { "user".to_string() } else { tab_id(on.view) },
        // `space` is kept for the clients of the first MCP Server.
        "space": view,
        "docks": {
            "left": left,
            "right": { "open": w.side.get_untracked(), "panel": panel },
            "bottom": {
                "open": w.focus_open.get_untracked(),
                "tab": bottom_tab,
                // The columns, their groups, windows of their own and absent groups.
                "layout": crate::bottom::layout_json(w),
                // Search's Matches painted in the Bottom View (the setting Search Highlight).
                "search_highlight": crate::focus::tabs::search_highlight(w),
            },
            "palette_open": w.palette.open().get_untracked(),
            "picker_open": w.pk.open().get_untracked(),
        },
        "status_bar": {
            "text": crate::live::ui::state_label(w),
            // Reading files: "Opening 3 files…" (none when done).
            "progress": w.status.with_untracked(|s| (!s.is_empty() && s != "No Log Space").then(|| s.clone())),
            "note": w.toast.with_untracked(|t| t.as_ref().map(|t| t.text.clone())),
        },
        "devices": devices(w),
        "mcp": state_lists::mcp(w),
        "permissions": w.set.prefs().with_untracked(|p| json!({
            "mcp_server": p.switch(MCP_SERVER),
            "allow_control": p.switch(MCP_CONTROL),
            "allow_devices": p.switch(MCP_DEVICES) && p.switch(MCP_CONTROL),
        })),
    });
    out["view"] = out["space"].clone();
    out["undo"] = crate::mcp::view_read::undo(w);
    for i in include {
        match i.as_str() {
            "inspector" => {
                out["inspector"] = match (on.user && page.is_some(), crate::view::actions::view(w, on.view)) {
                    (false, Some(v)) => crate::mcp::view_read::inspector(w, &v, a.row)?,
                    _ => Value::Null,
                }
            }
            "history" => out["history"] = crate::mcp::view_read::history(w),
            "search_hits" => {
                out["search_hits"] = match (on.user && page.is_some(), crate::view::actions::view(w, on.view)) {
                    (false, Some(v)) => crate::mcp::view_read::search_hits(&v, a.from_hit.unwrap_or(0)),
                    _ => Value::Null,
                }
            }
            "bookmarks" => out["bookmarks"] = bookmarks(w),
            "kept_bookmarks" => out["kept_bookmarks"] = kept_bookmarks(w),
            "highlight_rules" => out["highlight_rules"] = highlight_rules(w, on.view, on.user),
            "settings" => out["settings"] = settings(w),
            "terminal_commands" => out["terminal_commands"] = crate::commands::terminal_commands_state(w),
            "themes" => out["themes"] = state_lists::themes(w),
            "fonts" => out["fonts"] = state_lists::fonts(w, slow.fonts.as_deref().map_or(&[][..], |v| v.as_slice())),
            "keymap" => out["keymap"] = state_lists::keymap(w),
            "storage" => out["storage"] = slow.storage.clone().unwrap_or(Value::Null),
            "performance" => out["performance"] = state_lists::performance(w),
            "log_formats" => out["log_formats"] = log_formats(w),
            "file_formats" => out["file_formats"] = state_lists::file_formats(w),
            "plugins" => out["plugins"] = crate::formats::editor::plugins_json(w),
            "recent" => out["recent"] = recent(w),
            _ => {}
        }
    }
    Ok(out)
}

/// One View in full: what it shows and how.
fn view_of(w: Ws, v: &TabView) -> Option<Value> {
    let sp = v.file.get_untracked()?;
    let (name, kind_of) = w.spaces.with_untracked(|s| s.iter().find(|e| e.id == sp.id).map(|e| (e.name.clone(), e.kind)).unwrap_or_default());
    let query = v.query.get_untracked();
    let search = (!query.trim().is_empty()).then(|| {
        let (compiled, matches) = v.found.with_untracked(|m| (m.compiled.is_some(), m.rows.len()));
        json!({
            "query": query,
            "regex": v.regex.get_untracked(),
            "matches": compiled.then_some(matches),
            "searching": v.pending.get_untracked(),
            "position": crate::mcp::view_read::search_position(v),
            "error": v.search_error.with_untracked(|e| e.as_ref().map(|e| e.message.clone())),
        })
    });
    let f = v.filter.get_untracked();
    let columns: Vec<Value> = f
        .columns
        .iter()
        .filter(|c| !c.condition.values.is_empty() || !c.condition.custom.is_empty() || !c.hidden.is_empty() || !c.hidden_custom.is_empty())
        .map(|c| {
            json!({
                "column": c.condition.column,
                "show": c.condition.values,
                "show_containing": c.condition.custom,
                "hide": c.hidden,
                "hide_containing": c.hidden_custom,
            })
        })
        .collect();
    let (from, to) = (v.time_from.get_untracked(), v.time_to.get_untracked());
    let time_range = (!from.trim().is_empty() || !to.trim().is_empty()).then(|| json!({ "from": from, "to": to }));
    let fields = sp.space.reading.fields.clone();
    let merged = sp.space.is_merged();
    let columns_json = crate::mcp::view_read::columns(v, &fields, merged);
    let active = v.focus_active.get_untracked();
    let focus: Vec<Value> = v
        .focus_tabs
        .get_untracked()
        .iter()
        .enumerate()
        .map(|(i, t)| json!({ "number": t.number, "find": t.find, "regex": t.find_regex, "find_filter": t.find_filter, "open": i == active }))
        .collect();
    // The list's scroll and the gutter's selection are the window's: they are of the tab on screen, the user's or an Agent Tab.
    let on_screen = w.shown.get_untracked() == v.id;
    let mut out = json!({
        "id": sp.id,
        "name": name,
        "kind": kind(kind_of),
        "file": sp.part.and_then(|i| sp.space.files.get(i).map(|f| f.name.clone())),
        "rows": sp.space.len(),
        "passing": passing_count(v),
        "scope": scope_of_space(w, sp.id),
        "search": search,
        "filter": {
            "applied": f.is_applied(),
            "paused": f.paused,
            "columns": columns,
            "time_range": time_range,
        },
        "columns": columns_json,
        "levels": crate::mcp::view_read::levels(v),
        "selection": if on_screen { crate::mcp::view_read::selection(w, v) } else { None },
        "selected_row": v.selected.get_untracked(),
        "focus_tabs": focus,
    });
    if kind_of == SpaceKind::Live {
        let paused = w.live.info().with_untracked(|m| m.get(&sp.id).map(|i| i.paused.is_some()));
        // A tab not on screen does not scroll: it neither follows nor stays (null).
        out["follow"] = json!(on_screen.then(|| w.live.at_end().get_untracked()));
        out["paused"] = json!(paused.unwrap_or(false));
        out["live"] = crate::mcp::view_read::live(w, sp.id, sp.part, on_screen).unwrap_or(Value::Null);
    }
    Some(out)
}

/// The Devices: never a password, an answer, a key file or a Server id.
fn devices(w: Ws) -> Value {
    let list = w.dev.list().get_untracked();
    let rt = w.dev.rt().get_untracked();
    Value::Array(
        list.iter()
            .map(|d| {
                let r = rt.get(&d.name);
                let conn = match r.map(|r| r.conn).unwrap_or_default() {
                    crate::devices::Conn::Off => "off",
                    crate::devices::Conn::Connecting => "connecting",
                    crate::devices::Conn::On => "connected",
                    crate::devices::Conn::Lost => "lost",
                };
                let transfers: Vec<Value> = r
                    .map(|r| r.transfers.iter().filter(|t| !t.editing).map(crate::mcp::view_read::transfer).collect())
                    .unwrap_or_default();
                let mut out = json!({
                    "name": d.name,
                    "connection_type": d.kind.label(),
                    "host": d.host,
                    "tags": d.tags,
                    "connection": conn,
                    "asks_user": r.is_some_and(|r| r.ask.is_some() || r.host_key.is_some()),
                    "error": r.map(|r| r.error.clone()).filter(|e| !e.is_empty()),
                    "agents": d.agents,
                    "transfers": transfers,
                });
                // A connected Device Browser: its open tabs, to follow by URL (`devices.follow_browser`).
                if d.kind.has_tabs() {
                    let tabs: Vec<Value> = r
                        .and_then(|r| r.browser.state.as_ref())
                        .map(|s| s.tabs.iter().map(|t| json!({ "title": t.title, "url": t.url, "worker": t.kind.is_worker() })).collect())
                        .unwrap_or_default();
                    out["tabs"] = Value::Array(tabs);
                }
                // Device Settings' fields, but for secrets (no password, key or Server id; the Device
                // Variables by name only: their values can hold one).
                out["settings"] = json!({
                    "port": d.port,
                    "user": d.user,
                    "sign_in": d.sign_in.label(),
                    "asks": d.asks,
                    "jump": d.jump,
                    "default_logs": d.default_logs,
                    "variables": d.variables.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>(),
                });
                if d.kind.is_android() {
                    out["settings"]["adb_serial"] = json!(d.adb_serial);
                    out["settings"]["logcat_buffers"] = json!(crate::devices::adb_app::buffers_text(d));
                    out["settings"]["logcat_app"] = json!(d.apps());
                    // What the phone has installed, once the tab read it (not read until then).
                    if let Some(Ok(apps)) = r.and_then(|r| r.adb.apps.as_ref()) {
                        out["apps"] = json!(apps);
                    }
                }
                if let Some(b) = r.and_then(|r| r.bug.as_ref()) {
                    out["bug_report"] = json!({ "percent": b.pct, "downloading": b.pulling });
                }
                // The Shell's last lines, read only (typing into it is the user's); only for a Device agents may use.
                if d.agents && r.is_some_and(|r| r.conn == crate::devices::Conn::On) {
                    out["shell_tail"] = json!(crate::devices::shell_tail(&d.name, 40, 8 * 1024));
                }
                // Port Forward rules and what each is doing (read only: switching them is the user's).
                if !d.forwards.is_empty() {
                    out["forwards"] = Value::Array(d.forwards.iter().map(|f| forward_json(f, r)).collect());
                }
                out
            })
            .collect(),
    )
}

/// A Port Forward rule as an agent reads it: what it listens on and goes to, and whether it is on.
fn forward_json(f: &log_core::remote::server::Forward, r: Option<&crate::devices::Rt>) -> Value {
    use log_core::remote::RuleState;
    let state = r.and_then(|r| r.rules.iter().find(|(id, _)| *id == f.id).map(|(_, s)| s));
    let (words, why) = match state {
        Some(RuleState::On) => ("on", None),
        Some(RuleState::Reconnecting) => ("reconnecting", None),
        Some(RuleState::WaitingForSignIn) => ("waiting for sign-in", None),
        Some(RuleState::Failed(why)) => ("failed", Some(why.clone())),
        None if r.is_some_and(|r| r.rules_pending.contains(&f.id)) => ("connecting", None),
        None => ("off", r.and_then(|r| r.rules_error.get(&f.id).cloned())),
    };
    json!({ "id": f.id, "type": f.kind.label(), "label": f.label, "bind_addr": f.bind_addr, "bind_port": f.bind_port, "dest_host": f.dest_host, "dest_port": f.dest_port, "state": words, "why": why })
}

/// The Open picker's Recent list, newest first: what `workspace.open_recent` takes by `index`.
fn recent(w: Ws) -> Value {
    let now = crate::files::paths::now();
    Value::Array(
        w.recent
            .get_untracked()
            .iter()
            .enumerate()
            .map(|(index, r)| {
                json!({
                    "index": index,
                    "name": r.name,
                    "verb": r.verb.label().to_ascii_lowercase(),
                    "device": r.device,
                    "paths": r.paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
                    "glob": r.glob,
                    "ago": crate::files::paths::ago(r.at, now),
                })
            })
            .collect(),
    )
}

/// Every Bookmarks list (open or not, empty or not): its name and its
/// cards in their order, with where they are, their time and Δt, and
/// whether one is the target of "+ Add lines" or the one used last.
fn bookmarks(w: Ws) -> Value {
    let kept = w.marks.kept().get_untracked();
    let open = w.marks.list().get_untracked();
    let mut lists: Vec<u32> = w.marks.lists().get_untracked();
    lists.extend(kept.bookmarks.iter().map(|b| b.list));
    lists.sort_unstable();
    lists.dedup();
    Value::Array(
        lists
            .into_iter()
            .map(|l| {
                let cards: Vec<Value> = kept
                    .bookmarks
                    .iter()
                    .filter(|b| b.list == l)
                    .map(|b| {
                        let space = crate::spaces::show::name_of(w, b.space);
                        let sp = crate::spaces::show::loaded_space_untracked(w, b.space);
                        // Each row with where it comes from (its Source File and line), once read.
                        let rows: Vec<Value> = b
                            .rows
                            .iter()
                            .map(|&n| {
                                let found = sp.as_ref().and_then(|sp| Some((sp.space.file_name(n).map(str::to_string), sp.space.line_in_file(n)?, sp.space.record_number(n))));
                                let Some((source, line, record)) = found else { return json!({ "row": n }) };
                                let mut row = json!({ "row": n, "source": source, "line": line });
                                if let Some((i, of)) = record {
                                    row["record"] = json!({ "n": i, "of": of });
                                }
                                row
                            })
                            .collect();
                        let gone_lines: Vec<Value> = b.gone.iter().map(|g| json!({ "file": g.file, "seq": g.seq, "line": g.line, "name": g.name })).collect();
                        let mut card = json!({
                            "id": b.id, "space": b.space, "space_name": space, "rows": rows, "gone": b.gone.len(), "gone_lines": gone_lines,
                            "note": b.note, "by": b.by.clone().unwrap_or_else(|| "user".into()),
                            "target": kept.target == Some(b.id), "last": kept.last == Some(b.id),
                        });
                        if let Some(sp) = &sp {
                            let (file, first, last) = crate::marks::range_in(sp, b);
                            card["file"] = json!(file);
                            card["first_line"] = json!(first);
                            card["last_line"] = json!(last);
                            card["time"] = json!(crate::marks::card_time_in(sp, b));
                        }
                        card
                    })
                    .collect();
                json!({ "list": l, "name": crate::marks::actions::list_name(w, l), "open": l == open, "bookmarks": cards })
            })
            .collect(),
    )
}

/// The Bookmarks kept with Log Spaces not read now (their tab is closed):
/// by list, note, files and lines, as the entry keeps them. Reading the
/// Log Space again brings them back as Bookmarks with ids.
fn kept_bookmarks(w: Ws) -> Value {
    w.spaces.with_untracked(|spaces| {
        Value::Array(
            spaces
                .iter()
                .filter(|e| e.loaded.is_none() && !e.bookmarks.is_empty())
                .map(|e| {
                    let cards: Vec<Value> = e
                        .bookmarks
                        .iter()
                        .map(|s| json!({ "list": s.list, "note": s.note, "by": s.by.clone().unwrap_or_else(|| "user".into()), "files": s.paths.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>(), "lines": s.lines.len() + s.lost.len() }))
                        .collect();
                    json!({ "space": e.id, "space_name": e.name, "bookmarks": cards })
                })
                .collect(),
        )
    })
}

/// The Highlight Rules of the View of `target` (an Agent Tab's own, or the
/// user's Log Space's): the list in force, the Highlight Template it follows
/// or was copied from (`highlight_template.*` Commands change them), and whether
/// it left the Template (`edited`, the title's ●).
fn highlight_rules(w: Ws, view: ViewId, user: bool) -> Value {
    let target = if user { "user".to_string() } else { tab_id(view) };
    let Some(h) = crate::highlight::of_view::highlights_of(w, view) else {
        return json!({ "target": target, "template": null, "following": false, "edited": false, "template_changed": false, "rules": [] });
    };
    templates::with(|s| {
        let head = h.header(s);
        let rules: Vec<Value> = h
            .effective_now(s)
            .iter()
            .map(|r| {
                let kind = match &r.kind {
                    crate::filter::compute::RuleKind::Column(_) => "column",
                    crate::filter::compute::RuleKind::Expr(_) => "expression",
                };
                json!({ "id": r.id, "rule": r.text, "kind": kind, "color": crate::kit::css_hex(r.color), "on": r.on, "pinned": r.pinned })
            })
            .collect();
        json!({
            "target": target,
            // The Template followed (`following`) or the one an own list was copied from.
            "template": h.linked_template().map(|id| json!({ "id": id, "name": head.name, "gone": head.gone })),
            "following": h.is_following(),
            "edited": head.edited,
            "template_changed": h.changed_notice(s).is_some(),
            "rules": rules,
            "text_highlights": text_highlights(w),
        })
    })
}

/// The Text Highlights (the selected text painted everywhere): text, color and whether each is on.
/// They are the window's, not a View's.
fn text_highlights(w: Ws) -> Vec<Value> {
    let off = w.marks.hl_off().get_untracked();
    w.marks.kept().with_untracked(|k| {
        k.highlights.iter().map(|h| json!({ "text": h.text, "color": crate::kit::css_hex(crate::marks::paint_rgb(&h.color)), "on": !off.contains(&h.key()) })).collect()
    })
}

/// Every setting with its value now (the Agents page's too: read only).
fn settings(w: Ws) -> Value {
    w.set.prefs().with_untracked(|p| {
        Value::Array(
            prefs::DEFS
                .iter()
                .map(|d| {
                    let value = match d.kind {
                        PrefKind::Switch(_) => json!(p.switch(d.key)),
                        PrefKind::Number { .. } => json!(p.number(d.key)),
                        PrefKind::Choice { .. } | PrefKind::Theme | PrefKind::Text { .. } | PrefKind::Folder { .. } | PrefKind::Path { .. } | PrefKind::Command { .. } => json!(p.choice(d.key)),
                    };
                    let mut o = json!({ "key": d.key, "label": d.label, "page": format!("{:?}", d.page).to_ascii_lowercase(), "value": value });
                    if log_core::prefs::agent_blocked_pref(d.key) {
                        o["user_only"] = Value::Bool(true);
                    }
                    if let PrefKind::Choice { opts, .. } = d.kind {
                        o["choices"] = json!(opts.iter().map(|o| o.0).collect::<Vec<_>>());
                    }
                    o
                })
                .collect(),
        )
    })
}

/// Every Log Format with the names of its Highlight Templates and which is
/// the ★, then Auto-detect (which keeps Templates too). Read only.
fn log_formats(w: Ws) -> Value {
    templates::with(|s| {
        let of = |key: &FormatKey| {
            let default = s.default_id(key);
            let list: Vec<Value> = s
                .templates(key)
                .iter()
                .map(|t| {
                    let rules: Vec<Value> = t.rules.iter().map(|r| json!({ "id": r.id, "rule": r.text, "color": r.color.name() })).collect();
                    json!({ "id": t.id, "name": t.name, "default": default == Some(t.id), "rev": t.rev, "rules": rules })
                })
                .collect();
            json!({ "default": default, "templates": list })
        };
        let mut out: Vec<Value> = crate::formats::library()
            .iter()
            .map(|f| {
                let mut o = json!({ "id": f.id, "name": f.name, "template": f.template, "globs": f.globs, "highlight_templates": of(&FormatKey::Format(f.id.clone())) });
                if let (Value::Object(m), Value::Object(facts)) = (&mut o, crate::formats::editor::format_facts(f, &crate::formats::editor::users(w, &f.id))) {
                    m.extend(facts);
                }
                o
            })
            .collect();
        out.push(json!({ "id": AUTO_DETECT_KEY, "name": "Auto-detect", "auto_detect": true, "highlight_templates": of(&FormatKey::AutoDetect) }));
        Value::Array(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::filter::ValueState;

    #[test]
    fn an_empty_scope_is_not_applied_and_has_no_columns() {
        let v = scope_json(&Scope::default(), 0, 0);
        assert_eq!(v, json!({ "applied": false, "off": false, "columns": [], "dropped": 0, "held_outside": 0 }));
    }

    #[test]
    fn the_scope_gives_its_conditions_and_both_counts() {
        let mut s = Scope::default();
        s.set_value("module", "chatty", ValueState::Hide);
        s.set_value("level", "error", ValueState::Show);
        s.add_hidden_custom("message", "heartbeat");
        let v = scope_json(&s, 18_204, 1_204);
        assert_eq!(v["applied"], json!(true));
        assert_eq!(v["off"], json!(false));
        assert_eq!(v["dropped"], json!(18_204));
        assert_eq!(v["held_outside"], json!(1_204));
        let cols = v["columns"].as_array().unwrap();
        assert_eq!(cols.len(), 3);
        let of = |name: &str| cols.iter().find(|c| c["column"] == json!(name)).unwrap_or_else(|| panic!("no column {name}"));
        assert_eq!(of("module")["hide"], json!(["chatty"]));
        assert_eq!(of("level")["show"], json!(["error"]));
        assert_eq!(of("message")["hide_containing"], json!(["heartbeat"]));
    }

    #[test]
    fn show_all_lines_keeps_the_conditions_and_says_off() {
        let mut s = Scope::default();
        s.set_value("module", "chatty", ValueState::Hide);
        s.show_all();
        let v = scope_json(&s, 0, 7);
        assert_eq!(v["applied"], json!(false));
        assert_eq!(v["off"], json!(true));
        assert_eq!(v["columns"].as_array().unwrap().len(), 1);
        assert_eq!(v["held_outside"], json!(7));
    }
}
