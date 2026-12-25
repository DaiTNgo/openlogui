//! What an agent does with Terminal Commands over MCP (ADR-0025, "No shell
//! text of the agent's own"): it reads their definitions ([`state`], for
//! `get_state`'s `terminal_commands`) and organizes them (pin, move to a Set,
//! copy, rename, delete; a Set: Use here, Remove from this Project, Delete,
//! Export), as the user does in the Commands dock. It never writes a step:
//! `commands.new` and `commands.import` are refused for it
//! (`mcp::gate::command_steps_refusal`), and no Command here takes a step.
//! Where a command runs (its Connection Types, its Set's Devices) and "Ask
//! before running" are the user's too: they bound what an agent's run may do.

use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::command::Command;
use crate::ws::Ws;
use super::model::{CmdSet, SetKind, Source, TermCmd};
use serde_json::{Value, json};
use super::actions::{find, pinned, rename, sets, toggle_pin, try_copy, try_delete, try_delete_set, try_export_set, try_move_into, try_remove_here, try_use_here, write_waiting};
use super::model;

/// The most lines of a run's output `get_state` gives per Command.
const RUN_LINES: usize = 100;

fn command_json(w: Ws, set: &CmdSet, c: &TermCmd) -> Value {
    let hidden_by = w.cmds.loaded().with_untracked(|l| l.hidden_by(c));
    json!({
        "name": c.name,
        "args": c.args,
        "about": c.about,
        "steps": c.run,
        "key": c.key,
        "types": c.types.iter().map(|k| k.word()).collect::<Vec<_>>(),
        "ask": c.ask,
        "pinned": w.cmds.pins.with_untracked(|p| p.iter().any(|x| *x == c.name)),
        "set": set.label(),
        "hidden_by": hidden_by,
        "runs_nowhere": c.nowhere_error(),
        "last_run": last_run(w, &c.name),
    })
}

/// What the last run of `name` from the Commands tab printed: its Device,
/// where it is, the last [`RUN_LINES`] lines.
fn last_run(w: Ws, name: &str) -> Value {
    w.cmds.runs.with_untracked(|m| {
        let Some(r) = m.get(name) else { return Value::Null };
        let text = r.text();
        let all: Vec<&str> = text.lines().collect();
        let from = all.len().saturating_sub(RUN_LINES);
        json!({ "device": r.dev, "status": r.status_text(), "running": r.running(), "lines": all.len(), "truncated": from > 0, "output": all[from..].join("\n") })
    })
}

/// `get_state`'s `terminal_commands`: every Command Set (the Project's, "My
/// commands", the named ones) with whether it is used here, the Devices it
/// runs on and each Command's steps, Set, Devices (its `types`), `ask`, pin
/// and last run from the Commands tab; the built-in names; why a file could not be read.
pub fn state(w: Ws) -> Value {
    write_waiting(w);
    let loaded = w.cmds.loaded().get_untracked();
    let sets: Vec<Value> = loaded
        .sets
        .iter()
        .map(|s| {
            json!({
                "name": s.label(),
                "kind": match s.kind { SetKind::Project => "project", SetKind::Mine => "mine", SetKind::Named => "named" },
                "here": s.here,
                "devices": s.devices,
                "commands": s.cmds.iter().map(|c| command_json(w, s, c)).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "sets": sets,
        "built_in": model::builtins().into_iter().map(|c| c.name).collect::<Vec<_>>(),
        "errors": loaded.errors,
    })
}

/// A Command of this Project by its name (a `/` first is allowed).
fn command_named(w: Ws, cx: &Ctx) -> Result<TermCmd, String> {
    let name = cx.text("name").unwrap_or_default().trim().trim_start_matches('/').to_string();
    find(w, &name).ok_or_else(|| format!("there is no Terminal Command \"/{name}\" (get_state with include terminal_commands lists them)"))
}

/// A Set by the name `terminal_commands` gives it.
fn set_named(w: Ws, name: &str) -> Result<CmdSet, String> {
    let n = name.trim();
    sets(w).into_iter().find(|s| s.label().eq_ignore_ascii_case(n)).ok_or_else(|| format!("there is no Command Set \"{n}\" (get_state with include terminal_commands lists them)"))
}

const NAME: Arg = Arg::required("name", ArgKind::Text, "The Terminal Command's name, as `terminal_commands` gives it (without the `/`).");

const PIN_ARGS: &[Arg] = &[NAME, Arg::optional("pinned", ArgKind::Bool, "true pins it above the Terminal's prompt, false unpins it (default: switch it).")];

const MOVE_ARGS: &[Arg] = &[NAME, Arg::required("to_set", ArgKind::Text, "The Set to move it into: \"Project\", \"My commands\" or a named Set's name (one used in this Project).")];

const NAME_ARGS: &[Arg] = &[NAME];

const USE_HERE_ARGS: &[Arg] = &[Arg::required("set", ArgKind::Text, "The named Set to use in this Project too.")];

const RENAME_ARGS: &[Arg] = &[NAME, Arg::required("to", ArgKind::Text, "Its new name: letters, digits, - and _, not taken by another Terminal Command.")];

const REMOVE_HERE_ARGS: &[Arg] = &[Arg::required("set", ArgKind::Text, "The named Set to take out of this Project (it stays in the others).")];

const DELETE_SET_ARGS: &[Arg] = &[
    Arg::required("set", ArgKind::Text, "The named Set to delete with its commands."),
    Arg::required("confirm", ArgKind::Bool, "Must be true: the Set goes in every Project, not only this one. The status bar says which agent did it, with Undo."),
];

const EXPORT_SET_ARGS: &[Arg] = &[Arg::required("set", ArgKind::Text, "The Set to save as a `.toml` file in the Download folder: \"Project\", \"My commands\" or a named Set's name. A file of that name there is not replaced.")];

fn pin(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let c = command_named(w, cx)?;
    let want = cx.flag("pinned").unwrap_or(!pinned(w, &c.name));
    if want != pinned(w, &c.name) {
        toggle_pin(w, &c.name);
    }
    Ok(json!({ "name": c.name, "pinned": want }))
}

fn move_to(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let c = command_named(w, cx)?;
    let to = set_named(w, cx.text("to_set").unwrap_or_default())?;
    if !to.here {
        return Err(format!("{} is not used in {}: Use here first", to.label(), crate::commands::project_name(w)));
    }
    try_move_into(w, &c, &to.file)?;
    Ok(json!({ "name": c.name, "set": to.label() }))
}

fn copy_of(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let made = try_copy(w, &command_named(w, cx)?)?;
    Ok(json!({ "copy": made.name, "set": "My commands" }))
}

fn delete_cmd(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let c = command_named(w, cx)?;
    if c.from == Source::Built {
        return Err(format!("/{} is built in: it cannot be deleted", c.name));
    }
    try_delete(w, &c)?;
    Ok(json!({ "deleted": c.name }))
}

fn use_here_cmd(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let set = set_named(w, cx.text("set").unwrap_or_default())?;
    if set.kind != SetKind::Named {
        return Err(format!("{} is always used here: only a named Set is added to a Project", set.label()));
    }
    try_use_here(w, &set)?;
    Ok(json!({ "set": set.label(), "here": true }))
}

fn rename_cmd(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let c = command_named(w, cx)?;
    if c.from == Source::Built {
        return Err(format!("/{} is built in: it cannot be renamed", c.name));
    }
    let to = cx.text("to").unwrap_or_default();
    rename(w, &c, to)?;
    Ok(json!({ "name": to.trim().trim_start_matches('/'), "was": c.name }))
}

/// The Set `cx` names, as its file holds it now.
fn set_arg(cx: &Ctx) -> Result<CmdSet, String> {
    crate::commands::reload_now(cx.w);
    set_named(cx.w, cx.text("set").unwrap_or_default())
}

fn remove_here_cmd(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let set = set_arg(cx)?;
    if set.kind != SetKind::Named {
        return Err(format!("{} is always used here: only a named Set is removed from a Project", set.label()));
    }
    if !set.here {
        return Err(format!("{} is not used in {}", set.label(), crate::commands::project_name(w)));
    }
    try_remove_here(w, &set)?;
    Ok(json!({ "set": set.label(), "here": false }))
}

fn delete_set_cmd(cx: &Ctx) -> Result<Value, String> {
    if cx.flag("confirm") != Some(true) {
        return Err("Delete Set: the Set goes in every Project: pass `confirm: true` once the user wants it".into());
    }
    let set = set_arg(cx)?;
    if set.kind != SetKind::Named {
        return Err(format!("{} cannot be deleted: only a named Set", set.label()));
    }
    try_delete_set(cx.w, &set)?;
    Ok(json!({ "deleted": set.label(), "commands": set.cmds.len() }))
}

fn export_set_cmd(cx: &Ctx) -> Result<Value, String> {
    let set = set_arg(cx)?;
    if !set.made {
        return Err(format!("{} has no file yet: there is nothing to export", set.label()));
    }
    let to = try_export_set(cx.w, &set, false)?;
    Ok(json!({ "set": set.label(), "path": to.display().to_string() }))
}

/// The Commands only agents run: organize Terminal Commands and Sets, never write one.
pub fn install(w: Ws) {
    let c = |id: &'static str, title: &'static str, args: &'static [Arg], run: fn(&Ctx) -> Result<Value, String>| Command { args, palette: false, ..Command::view(id, "Commands", title, run) };
    w.palette.add(c("commands.pin", "Pin or Unpin Command", PIN_ARGS, pin));
    w.palette.add(c("commands.move", "Move Command to a Set", MOVE_ARGS, move_to));
    w.palette.add(c("commands.copy", "Copy Command", NAME_ARGS, copy_of));
    w.palette.add(c("commands.delete", "Delete Command", NAME_ARGS, delete_cmd));
    w.palette.add(c("commands.use_here", "Use Set Here", USE_HERE_ARGS, use_here_cmd));
    w.palette.add(c("commands.rename", "Rename Command", RENAME_ARGS, rename_cmd));
    w.palette.add(c("commands.remove_here", "Remove Set from this Project", REMOVE_HERE_ARGS, remove_here_cmd));
    w.palette.add(c("commands.delete_set", "Delete Set", DELETE_SET_ARGS, delete_set_cmd));
    w.palette.add(c("commands.export_set", "Export Set", EXPORT_SET_ARGS, export_set_cmd));
}
