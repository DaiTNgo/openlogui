//! The Highlight Rules' and Highlight Templates' Commands for agents (the
//! Project's rules: from any tab). Thin: the rules' work is `view::cmds` and
//! `mcp::agent_groups`; the Templates' is here, on the Highlight state of the
//! View of the run (as the Highlights panel's title and rows do on the tab shown).

use crate::view::agent_groups::change_highlights;
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::palette::Command;
use log_core::hl_template::TemplateId;
use log_core::hl_template_store as templates;
use serde_json::{Value, json};

/// Add Rule, Edit Rule, Move Rule, Remove Rule (agent-group-mcp 5.7) and the Template ones.
pub fn commands() -> Vec<Command> {
    use crate::view::cmds as vc;
    // The Project's rules: from any tab.
    let any = |c: Command| Command { log_only: false, ..c };
    vec![
        any(vc::agent("highlight.add_rule", "Highlight", "Add Rule", vc::ADD_RULE, vc::add_rule)),
        any(vc::agent("highlight.edit_rule", "Highlight", "Edit Rule", vc::EDIT_RULE, vc::edit_rule)),
        any(vc::agent("highlight.move_rule", "Highlight", "Move Rule", vc::MOVE_RULE, vc::move_rule)),
        any(vc::agent("highlight.remove_rule", "Highlight", "Remove Rule", vc::REMOVE_RULE, vc::remove_rule)),
        any(vc::agent("highlight_template.pick", "Highlight Template", "Pick", PICK, pick)),
        any(vc::agent("highlight_template.only_here", "Highlight Template", "Only This Log Space", &[], only_here)),
        any(vc::agent("highlight_template.save_as", "Highlight Template", "Save as New", SAVE_AS, save_as)),
        any(vc::agent("highlight_template.save_to", "Highlight Template", "Save to Template", &[], save_to)),
        any(vc::agent("highlight_template.back_to", "Highlight Template", "Back to Template", &[], back_to)),
        any(vc::agent("highlight_template.take", "Highlight Template", "Take Template", &[], take)),
        any(vc::agent("highlight_template.dismiss", "Highlight Template", "Dismiss", &[], dismiss)),
        any(vc::agent("highlight_template.take_rule", "Highlight Template", "Take Rule", TAKE_RULE, take_rule)),
        any(vc::agent("highlight_template.rename", "Highlight Template", "Rename", RENAME, rename)),
        any(vc::agent("highlight_template.set_default", "Highlight Template", "Set Default", SET_DEFAULT, set_default)),
        any(vc::agent("highlight_template.delete", "Highlight Template", "Delete", DELETE, delete)),
    ]
}

const TEMPLATE_ID: Arg = Arg::required("id", ArgKind::Int, "The Highlight Template's id (get_state with include log_formats lists them under each format).");

const PICK: &[Arg] = &[TEMPLATE_ID];
const SAVE_AS: &[Arg] = &[Arg::required("name", ArgKind::Text, "The new Template's name (not one the format has already).")];
const TAKE_RULE: &[Arg] = &[Arg::required("rule", ArgKind::Int, "The id of the rule of the Template it came from (the \"Only in the template\" and \"Different here\" rows).")];
const RENAME: &[Arg] = &[TEMPLATE_ID, Arg::required("name", ArgKind::Text, "Its new name (not blank, not one the format has already).")];
const SET_DEFAULT: &[Arg] = &[TEMPLATE_ID, Arg::optional("on", ArgKind::Bool, "false: the format has no default Template (left out or true: this one is the ★ default).")];
const DELETE: &[Arg] = &[TEMPLATE_ID];

/// Argument `name` as a Template id.
fn template_id(cx: &Ctx, name: &str) -> Result<TemplateId, String> {
    cx.arg(name).and_then(Value::as_u64).ok_or_else(|| format!("missing `{name}`"))
}

/// A Template there is, by argument `id`.
fn known(cx: &Ctx) -> Result<TemplateId, String> {
    let id = template_id(cx, "id")?;
    if templates::with(|s| s.get(id).is_none()) {
        return Err(format!("there is no Highlight Template {id}"));
    }
    Ok(id)
}

/// What a Template call says of the Highlight state it left.
fn state(cx: &Ctx) -> Value {
    let Some(h) = cx.w.highlights_of(cx.view) else { return Value::Null };
    templates::with(|s| {
        let head = h.header(s);
        json!({ "template": h.linked_template().map(|id| json!({ "id": id, "name": head.name, "gone": head.gone })), "following": h.is_following(), "edited": head.edited })
    })
}

/// The picker's menu: the View follows Template `id`, its own list dropped.
fn pick(cx: &Ctx) -> Result<Value, String> {
    let id = known(cx)?;
    let name = templates::with(|s| s.get(id).map(|t| t.name.clone())).unwrap_or_default();
    change_highlights(cx, &format!("Follows the Highlight Template “{name}”"), |s, h| {
        h.choose_template(s, id);
        Ok(())
    })?;
    Ok(state(cx))
}

/// "Only this Log Space": an empty list of its own.
fn only_here(cx: &Ctx) -> Result<Value, String> {
    change_highlights(cx, "Highlight Rules of this Log Space only", |_, h| {
        h.choose_none();
        Ok(())
    })?;
    Ok(state(cx))
}

/// "Save as new template": a new Template with the list in force, under the format of the Log Space, followed from now on.
fn save_as(cx: &Ctx) -> Result<Value, String> {
    let name = cx.text("name").ok_or("missing `name`")?;
    let w = cx.w;
    let before = w.highlights_of(cx.view).ok_or("no Log Space shows in the user's tab, so it has no Highlight Rules")?;
    let key = crate::highlight::panel::key_of_view(w, cx.view);
    let mut h = before.clone();
    let id = templates::update(|s| h.save_as_new(s, &key, name)).map_err(|e| e.to_string())?;
    let created = crate::highlight::panel::TemplateUndo::Created { id };
    put(cx, h, before, &format!("Saved the list as the template “{}”", name.trim()), created)?;
    Ok(json!({ "id": id, "name": name.trim() }))
}

/// "Save to template": the own list is written into the Template it came from, which is followed again; the Log Spaces that follow it change with it.
fn save_to(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let before = w.highlights_of(cx.view).ok_or("no Log Space shows in the user's tab, so it has no Highlight Rules")?;
    let (id, _) = before.from().ok_or("the list was not copied from a Template (nothing to save into)")?;
    let (old, name) = templates::with(|s| s.get(id).map(|t| (t.rules.clone(), t.name.clone()))).ok_or("that Template is gone")?;
    let mut h = before.clone();
    templates::update(|s| h.save_into_template(s)).ok_or("the list was not copied from a Template (nothing to save into)")?;
    put(cx, h, before, &format!("Saved the list into the template “{name}”"), crate::highlight::panel::TemplateUndo::Rules { id, rules: old })?;
    Ok(state(cx))
}

/// The View's Highlight state becomes `h` after a change of the library, with the one Undo step of the user's tab (an Agent Tab's has none).
fn put(cx: &Ctx, h: log_core::hl_template::SpaceHighlights, before: log_core::hl_template::SpaceHighlights, toast: &str, template: crate::highlight::panel::TemplateUndo) -> Result<(), String> {
    let w = cx.w;
    let space = w.user_space();
    w.set_highlights_of(cx.view, h)?;
    w.fh.diff_open.set(false);
    if cx.view.is_user() {
        if let Some(space) = space {
            crate::command::ctx::acting(cx.actor.as_deref(), || w.did(toast.to_string(), crate::highlight::Undo::TemplateHighlights { view: cx.view, space, before: Box::new(before), template }));
        }
    }
    Ok(())
}

/// "Back to template": the own list is dropped and the Template followed again.
fn back_to(cx: &Ctx) -> Result<Value, String> {
    go_back(cx, "Went back to the template")
}

/// "Take template" (on the "template changed" line): as Back to template.
fn take(cx: &Ctx) -> Result<Value, String> {
    go_back(cx, "Took the template")
}

fn go_back(cx: &Ctx, toast: &str) -> Result<Value, String> {
    cx.w.fh.diff_open.set(false);
    let mut changed = false;
    change_highlights(cx, toast, |s, h| {
        changed = h.revert(s);
        Ok(())
    })?;
    if !changed {
        return Err("the list was not copied from a Template that still exists".into());
    }
    Ok(state(cx))
}

/// "Dismiss" on the "template changed" line: hidden until the Template changes again (no Undo step).
fn dismiss(cx: &Ctx) -> Result<Value, String> {
    let w = cx.w;
    let mut h = w.highlights_of(cx.view).ok_or("no Log Space shows in the user's tab, so it has no Highlight Rules")?;
    if !templates::with(|s| h.dismiss(s)) {
        return Err("its Template has not changed since (no \"template changed\" line to dismiss)".into());
    }
    w.fh.diff_open.set(false);
    w.set_highlights_of(cx.view, h)?;
    Ok(state(cx))
}

/// "Add" / "Take" in the differences: the Template's rule `rule` goes into the own list.
fn take_rule(cx: &Ctx) -> Result<Value, String> {
    let rule = template_id(cx, "rule")?;
    let mut took = false;
    change_highlights(cx, "Took a rule from the template", |s, h| {
        took = h.take_rule(s, rule);
        Ok(())
    })?;
    if !took {
        return Err(format!("the Template this list came from has no rule {rule}"));
    }
    Ok(state(cx))
}

/// Settings › Log Formats: Rename.
fn rename(cx: &Ctx) -> Result<Value, String> {
    let id = known(cx)?;
    let name = cx.text("name").ok_or("missing `name`")?;
    let same = templates::with(|s| s.get(id).is_some_and(|t| t.name == name.trim()));
    if !same {
        templates::update(|s| s.rename(id, name)).map_err(|e| e.to_string())?;
        cx.w.set.tpl.refresh();
    }
    Ok(json!({ "id": id, "name": name.trim() }))
}

/// Settings › Log Formats: Make ★ default / Remove ★.
fn set_default(cx: &Ctx) -> Result<Value, String> {
    let id = known(cx)?;
    let on = cx.flag("on").unwrap_or(true);
    if on {
        templates::update(|s| s.set_default(id));
    } else {
        let key = templates::with(|s| s.key_of(id)).ok_or("that Template is gone")?;
        templates::update(|s| s.clear_default(&key));
    }
    cx.w.set.tpl.refresh();
    Ok(json!({ "id": id, "default": on }))
}

/// Settings › Log Formats: Delete. The Log Spaces that followed it keep its rules as their own (an Undo on the status bar gives it back).
fn delete(cx: &Ctx) -> Result<Value, String> {
    let id = known(cx)?;
    crate::highlight::panel::delete_template(cx.w, id);
    cx.w.set.tpl.refresh();
    Ok(json!({ "deleted": id }))
}
