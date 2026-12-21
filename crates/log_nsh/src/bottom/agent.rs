//! The Bottom View for agents: `bottom_view.move` and the layout as
//! `get_state` reads it.

use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use crate::command::{Command, Scope};
use crate::ws::*;
use nsh_core::prelude::*;
use serde_json::{Value, json};
use super::layout::{KINDS, name_of};
use super::*;

/// What Bottom View: Move takes.
const MOVE_ARGS: &[Arg] = &[
    Arg::required("tab", ArgKind::OneOf(&["focus", "bookmarks", "patterns", "traces", "inspector", "terminal"]), "The group to move (traces: the OpenTelemetry group). It moves whole, with all its tabs."),
    Arg::required("to", ArgKind::OneOf(&["left", "right", "split", "bottom", "window", "column"]), "left, right (split is the same): a new column just left or right of the group's own; bottom: back to the end of the first column; window: a window of its own; column: the end of column `group`."),
    Arg::optional("group", ArgKind::Int, "With `to` column: the column to join, 0 is the leftmost (get_state docks.bottom.columns)."),
];

/// The group a name in `args` stands for.
fn group_named(name: &str) -> Option<FpTab> {
    Some(match name {
        "focus" => FpTab::Focus,
        "bookmarks" => FpTab::Bookmarks,
        "patterns" => FpTab::Patterns,
        "traces" | "otel" => FpTab::Otel,
        "inspector" => FpTab::Inspector,
        "terminal" => FpTab::Terminal,
        _ => return None,
    })
}

/// The name of group `k` as agents read it.
fn key_named(k: FpTab) -> &'static str {
    match k {
        FpTab::Focus => "focus",
        FpTab::Bookmarks => "bookmarks",
        FpTab::Patterns => "patterns",
        FpTab::Otel => "traces",
        FpTab::Inspector => "inspector",
        FpTab::Terminal => "terminal",
    }
}

/// Bottom View: Move: a group to another place, as the place icon and the drag do.
fn move_group(cx: &Ctx) -> Result<Value, String> {
    let w = cx.window()?;
    let k = cx.text("tab").and_then(group_named).ok_or("missing or unknown `tab`")?;
    if !present(w, k) {
        return Err(absent_text(k).to_string());
    }
    let l = w.bottom.layout.get_untracked();
    let to = match cx.text("to").ok_or("missing `to`")? {
        "left" => MoveTo::Split(false),
        "right" | "split" => MoveTo::Split(true),
        "bottom" => MoveTo::First,
        "window" => MoveTo::Window,
        "column" => {
            let c = cx.arg("group").and_then(Value::as_i64).ok_or("`to` column needs `group`: the column to join")?;
            match usize::try_from(c) {
                Ok(c) if c < l.n_cols() => MoveTo::Join(c),
                _ => return Err(format!("there is no column {c}: the Bottom View has {} (0 is the leftmost)", l.n_cols())),
            }
        }
        other => return Err(format!("unknown `to` \"{other}\"")),
    };
    move_to(w, k, to);
    Ok(layout_json(w))
}

/// The Bottom View's layout as `get_state` gives it: its columns (the
/// groups of each, left to right, and the open one), the groups in a window
/// of their own, and which groups are there at all.
pub fn layout_json(w: Ws) -> Value {
    let l = w.bottom.layout.get_untracked();
    let columns: Vec<Value> = (0..l.n_cols())
        .map(|c| json!({ "groups": l.column(c).into_iter().map(key_named).collect::<Vec<_>>(), "open": key_named(l.open[c]), "width": l.width(c) }))
        .collect();
    let windows: Vec<&str> = KINDS.into_iter().filter(|&k| l.col(k).is_none()).map(key_named).collect();
    let absent: Vec<&str> = KINDS.into_iter().filter(|&k| !untracked(|| present(w, k))).map(key_named).collect();
    json!({ "columns": columns, "windows": windows, "absent": absent, "height": l.bottom_h })
}

/// The agent-only Commands of the Bottom View.
pub(super) fn commands() -> Vec<Command> {
    vec![Command { log_only: true, palette: false, args: MOVE_ARGS, scope: Scope::Window, ..Command::view("bottom_view.move", "Bottom View", "Move Group", move_group) }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_group_has_a_name_that_names_it_back() {
        for k in KINDS {
            assert_eq!(group_named(key_named(k)), Some(k), "{}", name_of(k));
        }
        assert_eq!(group_named("otel"), Some(FpTab::Otel));
        assert_eq!(group_named("nothing"), None);
    }
}
