//! Bottom — the Bottom View (groups of tabs under the Main View).
//! Belongs here: laying out the Bottom View's groups and columns, docking, drag and drop of parts, windows of their own.
//! Not here: what is inside a group → its feature (`focus/`, `inspector/`, `marks/`, `terminal/`).
//!
//! The Bottom View (design 01b, ADR-0034): the pane under the Main View (the
//! log) that was the Focus Pane. Its groups are Focus Tabs | Bookmarks |
//! Patterns | Terminal | Inspector | OpenTelemetry. A tab shows its name only. The
//! Terminal group is there only on a Live Log Space that follows a Device
//! (`live::console::has_terminal`), the OpenTelemetry group only on a Log Space
//! with telemetry (`otel::has_telemetry`): elsewhere it is not drawn and its
//! own window says why, its place kept for when such a Log Space shows again.
//!
//! The Bottom View is a row of one to four equal columns (spec
//! `bottom-view-layout`). Each column is a tab row of its own holding one or
//! more groups, and shows its open group under it; with two columns or more
//! each is an island. By default one column holds every group. A group sits
//! in one column, or in a window of its own that leaves a chip in the first
//! column's tab row to bring it back. Nothing floats. A group moves whole.
//! In a tab row only the open group shows its tabs, scrolling in its box when they do not fit;
//! a group left folds to one tab with its name.
//! The open group of each column has one set of buttons after its last tab:
//! + (Focus Tabs and Bookmarks), the place icon, Copy, and ⋯ for Bookmarks.
//! The place icon (a maximize sign, which resizes nothing) and a right click
//! on a tab offer Split Left, Split Right, Move to ▸ another column, and Open
//! in new window. Any tab of a group drags the whole group (a long press holds
//! it up at once: its name at the pointer, the edge bands faint). A drag
//! changes nothing until the drop, but
//! shows where a drop would put the group: on its own column's tab row the
//! boxes slide to the new order; on another column's tab row an overlay says
//! "Join tabs" with an insertion line; in the edge band of a column's body it
//! says "Split left" or "Split right" over the half it would take; the middle
//! of a body is a dead zone. The drop does what was shown; Esc leaves the
//! layout unchanged.
//!
//! The Bottom View starts hidden on every opening of a Log Space; whether it
//! shows lives with the Log Space for the session (`saved::ViewState`), not
//! in a file. It shows by itself once per opening, on the first Search or
//! the first Filter condition added by hand; never again once it did or once
//! ⌘J or the log status bar's button showed or hid it. Hidden, it keeps its
//! columns. ⇧⌘F, ⇧⌘B, ⌃` and ⌘I open it on their group. The columns, open
//! groups and sizes are kept in `bottom_view.tsv` in the config folder;
//! "Reset Panel Layout" puts the first ones back. The Bookmarks lists (and
//! the names given to them: a double click on a list's tab, or "Rename…",
//! edits its name in place) are kept in `bottom_tabs.tsv` next to it; the
//! Focus Tabs are not kept over a restart (`focus_pane`).
//!
//! Split in three: `layout` (the columns, their groups and sizes, and
//! `bottom_view.tsv`), `dnd` (dropping a group, its preview, and the
//! splitters); what is drawn is `shell/bottom_view.rs` and `shell/bottom_tabs.rs` (it holds the tabs of the groups' features). The Bookmarks lists themselves
//! (open, new, close, rename, `bottom_tabs.tsv`) are the Bookmarks
//! feature's (`bookmarks`).

mod dnd;
mod layout;

pub(crate) use dnd::{DropKind, Rect, bottom_h, bottom_splitter, bottom_touch, column_splitter, dock_splitter, dock_w, docks_hidden, docks_shown, drag_left, drag_over, drop_group, drop_lift, edge_bands_but, lift, measure_soon, no_split_cols, right_dock_kept, window_dock_splitter, window_dock_w, WINDOW_WITH_DOCK_MIN_W};
pub(crate) use layout::{FpTab, KINDS, LEFT_DOCK_W, Slot, id_of, idx, key_of, name_of};

use crate::command::Command;
use crate::ws::*;
use layout::layout_file;
use nsh_core::prelude::*;

mod actions;
mod agent;
mod cmds;
mod state;

pub(crate) use actions::{MoveTo, absent_text, active, cols, focus_part, hide, in_column, in_sight, is_open, move_to, open_group, open_in, open_on, place_items, presence, present, reset, restore, set_open, slot, toggle};
use actions::{auto_show, fix_open, toggle_part, watch_telemetry};
use cmds::{COMMANDS, move_command};
pub(crate) use state::Bottom;
pub(crate) use agent::layout_json;

/// Keeps the layout whenever it changes; keeps each column's open group
/// right; shows the Bottom View on the first Search or Filter; adds the
/// commands. Whether it shows is the Log Space's (hidden at first).
pub fn install(w: Ws) {
    effect(move || {
        let l = w.bottom.layout.get();
        // Kept once a splitter is let go, not at every move of it.
        if w.bottom.grab.with(|g| g.is_some()) {
            return;
        }
        let _t = crate::diagnostics::probe::timed("write.bottom_view");
        layout_file().save_later(l.to_text());
    });
    effect(move || fix_open(w));
    // Copied, not a memo in `Ws`: working it out takes the whole `Ws` (the docks, the layout, the window's width) and
    // `bottom`, which `Ws` sits below (ADR 0048). `devices` and `shell` read it from `Ws`.
    effect(move || w.dock_hidden.set(docks_hidden(w)));
    // A dock asked for is the one a narrow window shows. `side` and `left`
    // notify on every write, so asking again for a hidden one brings it up.
    // The first run is the window opening, where the left one stays.
    let start_right = stored(true);
    effect(move || {
        let asked = w.side.get();
        if !start_right.replace(false) && asked {
            w.dock_front.set(Dock::Right);
        }
    });
    let start_left = stored(true);
    effect(move || {
        let asked = w.left.get().is_some();
        if !start_left.replace(false) && asked {
            w.dock_front.set(Dock::Left);
        }
    });
    effect(move || {
        let _ = w.focus_open.get();
        let _ = w.bottom.layout.get();
        // A window of another size, or a dock shown or hidden, moves it.
        let _ = nsh_core::element::window();
        let _ = (w.left.get().is_some(), w.side.get(), w.dock_front.get());
        // The columns drawn change too when a group comes or goes (the
        // Terminal on another Log Space): measured again, a press is
        // never weighed against a column that is not there any more.
        let _ = cols(w);
        let _ = w.fp.tabs().get();
        let _ = w.marks.lists().get();
        // The part the user works in shows its buttons after its box (the
        // others do not): the box is wider or narrower with no change of
        // layout, and a drop is weighed against the boxes as they are.
        let _ = active(w);
        set_timeout(std::time::Duration::from_millis(16), move || {
            dnd::measure_view(w);
        });
    });
    auto_show(w);
    watch_telemetry(w);
    // A Command asked for a group to open (`ask_open`).
    effect(move || {
        if w.bottom.open_asked.get() > 0 {
            untracked(|| open_on(w, FpTab::Otel));
        }
    });
    // The Bottom View is the window's: its Commands run where it shows.
    for (id, title, k, to) in COMMANDS {
        w.palette.add(Command { log_only: true, ..Command::window(id, "Bottom View", title, move |w| move_command(w, k, to)) });
    }
    for c in agent::commands() {
        w.palette.add(c);
    }
    // ⌘I and ⌃` hide what they show (the same ids as the commands they replace).
    w.palette.add(Command { keymap: Some(log_core::keymap::Command::ToggleInspector), log_only: true, on: Some(|w| in_sight(w, FpTab::Inspector)), ..Command::window("inspector.toggle", "Inspector", "Show / Hide", |w| toggle_part(w, FpTab::Inspector)) });
    w.palette.add(Command { keymap: Some(log_core::keymap::Command::ToggleTerminal), log_only: true, on: Some(|w| in_sight(w, FpTab::Terminal)), ..Command::window("terminal.toggle", "Terminal", "Show / Hide", |w| {
        // On a Terminal Log Space ⌃` is its Log Terminal's: open, focus, or collapse it.
        if crate::live::terminal_panel::is_here(w) {
            crate::live::terminal_panel::toggle(w);
        } else {
            toggle_part(w, FpTab::Terminal);
        }
    }) });
    // No key of its own (task 6.3).
    w.palette.add(Command { log_only: true, on: Some(|w| in_sight(w, FpTab::Otel)), refuses: Some(|w| (!present(w, FpTab::Otel)).then(|| crate::otel::traces::no_telemetry(w, crate::live::format_apply::choose_shown_format))), ..Command::window("otel.show_traces", "OpenTelemetry", "Show Traces", |w| open_on(w, FpTab::Otel)) });
    // What an agent reads and does in the OpenTelemetry group (`otel::cmds`).
    for c in crate::otel::cmds::commands() {
        w.palette.add(c);
    }
    // No key of its own (change `line-patterns`, task 4.6).
    w.palette.add(Command { log_only: true, on: Some(|w| in_sight(w, FpTab::Patterns)), ..Command::window("patterns.show", "Patterns", "Show", |w| open_on(w, FpTab::Patterns)) });
    w.palette.add(Command { log_only: true, ..Command::window("bottom_view.reset", "Bottom View", "Reset Panel Layout", reset) });
}
