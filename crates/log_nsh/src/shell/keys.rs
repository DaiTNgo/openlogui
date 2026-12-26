//! The window's keys that move between tabs and show the left dock, as in VS Code.
//!
//! The tab numbers are Fixed Keys (`log_core::keymap`): ⌘1–⌘8 show that tab of the strip and
//! ⌘9 the last, Alt+1–Alt+9 on Windows and Linux. ⌃Tab and ⌘B are Commands (`cmds.rs`).

use crate::command::ctx::Ctx;
use crate::spaces::entry::TabRef;
use crate::ws::*;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use serde_json::Value;

/// A tab of the strip: one of `Ws::tabs` by its place there, or a page's.
#[derive(Clone, PartialEq, Debug)]
enum Stop {
    Log(usize),
    Page(Page),
}

/// The tabs in the order the strip draws them (`tab_bar`): the user's with the pages (`user`), each unfolded Agent
/// Group's (`groups`: its id and whether it is open), those of no group listed.
fn stops(user: Vec<StripTab>, tabs: &[TabRef], groups: &[(GroupId, bool)]) -> Vec<Stop> {
    let at = |keep: &dyn Fn(&TabRef) -> bool| tabs.iter().enumerate().filter(|(_, t)| keep(t)).map(|(i, _)| Stop::Log(i)).collect::<Vec<_>>();
    let mut out: Vec<Stop> = user
        .into_iter()
        .filter_map(|s| match s {
            StripTab::Log(..) => super::tab_order::place_of(tabs, &s).map(Stop::Log),
            StripTab::Page(p) => Some(Stop::Page(p)),
        })
        .collect();
    for (id, _) in groups.iter().filter(|(_, open)| *open) {
        out.extend(at(&|t| t.group == Some(*id)));
    }
    out.extend(at(&|t| t.group.is_some_and(|g| !groups.iter().any(|(id, _)| *id == g))));
    out
}

/// The place `forward` (or back) of `at` among `n`, wrapping around; with none shown, the first or the last.
fn next_place(at: Option<usize>, n: usize, forward: bool) -> Option<usize> {
    if n == 0 {
        return None;
    }
    Some(match (at, forward) {
        (Some(i), true) => (i + 1) % n,
        (Some(i), false) => (i + n - 1) % n,
        (None, true) => 0,
        (None, false) => n - 1,
    })
}

fn stops_now(w: Ws) -> Vec<Stop> {
    let groups: Vec<(GroupId, bool)> = w.groups.list().with_untracked(|v| v.iter().map(|g| (g.id, g.open)).collect());
    let user = untracked(|| drawn_strip(w));
    w.tabs.with_untracked(|t| stops(user, t, &groups))
}

/// Shows the user's tab `t`, as a press on it does.
pub(super) fn show_tab(w: Ws, t: &StripTab) {
    let s = match t {
        StripTab::Page(p) => Some(Stop::Page(p.clone())),
        log => w.tabs.with_untracked(|v| super::tab_order::place_of(v, log)).map(Stop::Log),
    };
    if let Some(s) = s {
        show(w, s);
    }
}

/// Shows `s`, as a press on its tab does.
fn show(w: Ws, s: Stop) {
    match s {
        Stop::Log(i) if crate::spaces::show::shown_tab(w) == Some(i) => w.page.set(None),
        Stop::Log(i) => {
            crate::spaces::agent_groups::follow_off(w);
            crate::view::tabs::activate_tab(w, i);
        }
        Stop::Page(p) => {
            crate::spaces::agent_groups::follow_off(w);
            crate::ws::show_page(w, p);
        }
    }
}

/// Next Tab / Previous Tab: the one beside the tab shown, wrapping around. An agent is refused
/// one that would connect again to a Device it may not use.
pub(super) fn step_tab(cx: &Ctx, forward: bool) -> Result<Value, String> {
    let w = cx.w;
    let all = stops_now(w);
    let shown = match w.page.get_untracked() {
        Some(p) => Some(Stop::Page(p)),
        None => crate::spaces::show::shown_tab(w).map(Stop::Log),
    };
    let at = shown.and_then(|s| all.iter().position(|x| *x == s));
    if let Some(s) = next_place(at, all.len(), forward).filter(|i| Some(*i) != at).and_then(|i| all.get(i).cloned()) {
        if let Stop::Log(i) = s
            && let Some(id) = w.tabs.with_untracked(|v| v.get(i).map(|t| t.space))
        {
            crate::live::space_group::gate_reopen(cx, id)?;
        }
        show(w, s);
    }
    Ok(Value::Null)
}

/// Tab `n` of the strip, from 1; 9 is the last one, however many there are.
fn go_to_tab(w: Ws, n: usize) {
    let mut all = stops_now(w);
    let s = if n == 9 { all.pop() } else { (n <= all.len()).then(|| all.swap_remove(n - 1)) };
    if let Some(s) = s {
        show(w, s);
    }
}

/// Left Sidebar: hides the left dock, or shows it on the panel it showed last.
pub(super) fn toggle_left_sidebar(w: Ws) {
    let on = w.left.get_untracked().is_some() && !w.dock_hidden.get_untracked().0;
    w.left.set(if on { None } else { Some(w.sb.last.get_untracked()) });
}

/// Binds the tab numbers, and keeps which panel the left dock showed last.
pub fn install(w: Ws) {
    effect(move || {
        if let Some(p) = w.left.get() {
            w.sb.last.set(p);
        }
    });
    let modifier = if apple_keys() { "mod" } else { "alt" };
    for n in 1..=9 {
        // In a text field too: Alt with a digit types nothing off macOS.
        on_key_with(&format!("{modifier}+{n}"), KeyOptions { when: When::Always, ..KeyOptions::default() }, move |_| {
            crate::palette::close(w);
            go_to_tab(w, n);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_tab_wraps_around() {
        assert_eq!(next_place(Some(0), 3, true), Some(1));
        assert_eq!(next_place(Some(2), 3, true), Some(0));
        assert_eq!(next_place(Some(0), 3, false), Some(2));
        assert_eq!((next_place(None, 3, true), next_place(None, 3, false)), (Some(0), Some(2)));
        assert_eq!(next_place(None, 0, true), None);
    }
}
