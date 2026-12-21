//! The Bottom View's Move and Split commands.

use crate::ws::*;
use crate::bottom::MoveTo;
use crate::bottom::absent_text;
use crate::bottom::move_to;
use crate::bottom::present;
use super::layout::FpTab;

/// (id, title, group, where) of each Move command. The ids are those of the
/// commands they replace (Tab, Left, Right as `_split`, Window), so a
/// Shortcut bound to one still runs.
pub(super) const COMMANDS: [(&str, &str, FpTab, MoveTo); 8] = [
    ("bottom_view.inspector_tab", "Move Inspector to the First Column", FpTab::Inspector, MoveTo::First),
    ("bottom_view.inspector_left", "Split Inspector Left", FpTab::Inspector, MoveTo::Split(false)),
    ("bottom_view.inspector_split", "Split Inspector Right", FpTab::Inspector, MoveTo::Split(true)),
    ("bottom_view.inspector_window", "Move Inspector to a New Window", FpTab::Inspector, MoveTo::Window),
    ("bottom_view.terminal_tab", "Move Terminal to the First Column", FpTab::Terminal, MoveTo::First),
    ("bottom_view.terminal_left", "Split Terminal Left", FpTab::Terminal, MoveTo::Split(false)),
    ("bottom_view.terminal_split", "Split Terminal Right", FpTab::Terminal, MoveTo::Split(true)),
    ("bottom_view.terminal_window", "Move Terminal to a New Window", FpTab::Terminal, MoveTo::Window),
];

pub(super) fn move_command(w: Ws, k: FpTab, to: MoveTo) {
    if !present(w, k) {
        w.say(absent_text(k).to_string());
        return;
    }
    move_to(w, k, to);
}
