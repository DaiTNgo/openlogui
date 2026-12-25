//! Commands on Settings (openspec agent-group-mcp, task 5.9): set a
//! setting by its key, give a command a Shortcut. Settings are the app's,
//! not a View's: they run whatever the View of their [`Ctx`].
//!
//! Run by an agent (`cx.actor`), a key of Settings › Agents (MCP Server,
//! Allow control, Allow devices, Port) is refused (`log_core::prefs::
//! agent_pref_change_allowed`): only the user grants an agent more. Both mean
//! nothing without `args`: not in the Command Palette (Settings and the
//! Keymap page are where the user does this).

use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::command::Command;
use crate::ws::Ws;
use log_core::prefs::{self, Kind};
use log_core::keymap::Shortcut;
use serde_json::{Value, json};

const SET_ARGS: &[Arg] = &[
    Arg::required("key", ArgKind::Text, "The setting's key, as get_state with include settings lists them (syntaxColor, density, liveWindow…)."),
    Arg::optional("value", ArgKind::Scalar, "Its new value: true/false for a switch, a whole number for a number, one of the choices for a choice, a theme's name for theme."),
    Arg::optional("reset", ArgKind::Bool, "true: back to its default (no `value` then)."),
];

const SHORTCUT_ARGS: &[Arg] = &[
    Arg::required("command", ArgKind::Text, "The command: its id in list_commands (navigate.next_error) or its Keymap id."),
    Arg::required("shortcut", ArgKind::Text, "The Shortcut as keymap.json writes it: cmd-shift-f, alt-g, f5 (cmd is Ctrl on Windows and Linux)."),
    Arg::optional("replace", ArgKind::Bool, "true: in place of all the Shortcuts the command has (default: added to them)."),
];

const RESET_SHORTCUT_ARGS: &[Arg] = &[
    Arg::required("command", ArgKind::Text, "The command: its id in list_commands (navigate.next_error) or its Keymap id."),
    Arg::optional("shortcut", ArgKind::Text, "Take only this Shortcut from the command (cmd-shift-f). Left out: the command is back to its default Shortcuts."),
];

pub fn commands() -> Vec<Command> {
    vec![
        Command { args: SET_ARGS, palette: false, ..Command::view("settings.set", "Settings", "Set a Setting", set) },
        Command { args: SHORTCUT_ARGS, palette: false, ..Command::view("settings.set_shortcut", "Settings", "Set a Shortcut", set_shortcut) },
        Command { args: RESET_SHORTCUT_ARGS, palette: false, ..Command::view("settings.reset_shortcut", "Settings", "Remove or Reset a Shortcut", reset_shortcut) },
    ]
}

/// View: Larger Text, Smaller Text, Reset Text Size: the Data Font Size, a point at a time.
pub fn text_size() -> Vec<Command> {
    use log_core::keymap::Command as K;
    let c = |id: &'static str, title: &'static str, k: K, run: fn(Ws)| Command { keymap: Some(k), ..Command::shared(id, "View", title, run) };
    vec![
        c("view.zoom_in", "Larger Text", K::ZoomIn, |w| step_text_size(w, 1)),
        c("view.zoom_out", "Smaller Text", K::ZoomOut, |w| step_text_size(w, -1)),
        c("view.zoom_reset", "Reset Text Size", K::ResetZoom, |w| crate::settings::reset(w, prefs::DATA_FONT_SIZE)),
    ]
}

/// The Data Font Size `by` points larger, within its range.
fn step_text_size(w: Ws, by: i64) {
    let now = w.set.prefs().with_untracked(|p| p.number(prefs::DATA_FONT_SIZE));
    let next = now.saturating_add_signed(by).clamp(prefs::DATA_FONT_SIZE_MIN, prefs::DATA_FONT_SIZE_MAX);
    if next != now {
        crate::settings::set_value(w, prefs::DATA_FONT_SIZE, next.to_string());
    }
}

/// The Palette's toggle of the Performance Monitor (for this run only; whatever the View).
pub fn performance_monitor() -> Vec<Command> {
    vec![Command { on: Some(perf_on), ..Command::shared("workspace.toggle_performance_monitor", "Workspace", "Toggle Performance Monitor", toggle_perf) }]
}

fn perf_on(w: Ws) -> bool {
    w.set.perf_monitor.get()
}

fn toggle_perf(w: Ws) {
    let next = !w.set.perf_monitor.get_untracked();
    crate::diagnostics::perf_monitor::apply(next);
    w.set.perf_monitor.set(next);
}

/// The text a setting of kind `d` keeps for `v`, checked.
fn value_for(key: &str, kind: Kind, v: &Value) -> Result<String, String> {
    let text = match v {
        Value::String(s) => s.trim().to_string(),
        other => other.to_string(),
    };
    match kind {
        Kind::Switch(_) => match text.as_str() {
            "true" | "on" => Ok("true".into()),
            "false" | "off" => Ok("false".into()),
            _ => Err(format!("\"{key}\" is a switch: true or false")),
        },
        Kind::Number { .. } => {
            let n = prefs::parse_number(&text).ok_or_else(|| format!("\"{key}\" is a whole number"))?;
            match prefs::range(key) {
                Some(r) if !r.contains(&n) => Err(format!("\"{key}\" is from {} to {}", r.start(), r.end())),
                _ => Ok(n.to_string()),
            }
        }
        Kind::Choice { opts, .. } => opts
            .iter()
            .find(|(id, label)| id.eq_ignore_ascii_case(&text) || label.eq_ignore_ascii_case(&text))
            .map(|(id, _)| id.to_string())
            .ok_or_else(|| format!("\"{key}\" is one of {}", opts.iter().map(|(id, _)| *id).collect::<Vec<_>>().join(", "))),
        // Checked against the themes there are by "Theme: Select…".
        Kind::Theme => Ok(text),
        Kind::Text { .. } | Kind::Folder { .. } | Kind::Path { .. } | Kind::Command { .. } => Ok(text),
    }
}

/// Set a Setting: `key` takes `value` (or its default, `reset`), kept and
/// applied at once as Settings does. A key of Settings › Agents is refused
/// to an agent.
fn set(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let key = cx.text("key").map(str::trim).ok_or("missing `key`")?;
    let d = prefs::def_of(key).ok_or_else(|| format!("there is no setting \"{key}\""))?;
    if cx.actor.is_some() {
        log_core::prefs::agent_pref_change_allowed(key)?;
    }
    let key = d.key;
    if cx.flag("reset") == Some(true) {
        if cx.arg("value").is_some() {
            return Err("give `value` or `reset`, not both".into());
        }
        crate::settings::reset(w, key);
    } else {
        let v = cx.arg("value").ok_or("missing `value` (or `reset`: true)")?;
        let text = value_for(key, d.kind, v)?;
        if d.kind == Kind::Theme {
            // The theme's own run: it knows the themes there are.
            return crate::settings::appearance::select(&cx.with_args(json!({ "name": text })));
        }
        if let Some(parent) = prefs::switch_parent(key).filter(|parent| text == "true" && !w.set.prefs().with_untracked(|p| p.switch(parent))) {
            let parent = prefs::def_of(parent).map_or(parent, |p| p.label);
            return Err(format!("\"{}\" turns on only while \"{parent}\" is on", d.label));
        }
        crate::settings::set_value(w, key, text);
    }
    Ok(json!({ "key": key, "value": w.set.prefs().with_untracked(|p| p.value_json(key)) }))
}

/// The Keymap command `command` names.
fn command_of(cx: &Ctx) -> Result<log_core::keymap::Command, String> {
    let name = cx.text("command").map(str::trim).ok_or("missing `command`")?;
    crate::settings::keymap_command(cx.w, name).ok_or_else(|| format!("\"{name}\" has no Shortcut to set: only the commands of the Keymap page do"))
}

fn shortcut_of(typed: &str) -> Result<Shortcut, String> {
    Shortcut::parse(typed).ok_or_else(|| format!("\"{typed}\" is not a Shortcut: write it as cmd-shift-f"))
}

/// Remove or Reset a Shortcut: `shortcut` goes from `command`, or, without,
/// `command` has its default Shortcuts again, as the Keymap page's menu does.
fn reset_shortcut(cx: &Ctx) -> Result<Value, String> {
    let cmd = command_of(cx)?;
    let Some(typed) = cx.text("shortcut").map(str::trim) else {
        return Ok(cx.note(crate::settings::actions::default_shortcuts(cx.w, cmd)));
    };
    let sc = shortcut_of(typed)?;
    let has = cx.w.set.keymap.with_untracked(|km| km.shortcuts(cmd));
    if !has.contains(&sc) {
        let has: Vec<String> = has.iter().map(|s| s.text()).collect();
        return Err(format!("{typed} does not run {}: its Shortcuts are {}", cmd.name(), if has.is_empty() { "none".to_string() } else { has.join(", ") }));
    }
    Ok(cx.note(crate::settings::actions::take_shortcut(cx.w, cmd, &sc)))
}

/// Set a Shortcut: `command` gets `shortcut` (one that had it loses it), as
/// a key pressed on the Keymap page gives it; `replace`: in place of all it had.
fn set_shortcut(cx: &Ctx) -> Result<Value, String> {
    let cmd = command_of(cx)?;
    let typed = cx.text("shortcut").map(str::trim).ok_or("missing `shortcut`")?;
    let sc = shortcut_of(typed)?;
    let replace = cx.arg("replace").and_then(Value::as_bool).unwrap_or(false);
    let note = if replace { crate::settings::actions::replace_shortcut(cx.w, cmd, sc)? } else { crate::settings::set_shortcut(cx.w, cmd, sc)? };
    Ok(cx.note(note))
}

/// Appearance (Follow System, Light, Dark) and Theme › Select… (a Keymap command like any other).
pub fn appearance() -> Vec<Command> {
    vec![
        // A setting (`name`); without, the list of themes.
        // Appearance: the setting, from the palette (a Keymap command like any other).
        Command::shared("appearance.system", "Appearance", "Follow System", |w| crate::settings::appearance::choose_appearance(w, "system")),
        Command::shared("appearance.light", "Appearance", "Light", |w| crate::settings::appearance::choose_appearance(w, "light")),
        Command::shared("appearance.dark", "Appearance", "Dark", |w| crate::settings::appearance::choose_appearance(w, "dark")),
        Command { asks: true, args: crate::settings::appearance::SELECT_ARGS, ..Command::view("theme.select", "Theme", "Select…", crate::settings::appearance::select) },
    ]
}
