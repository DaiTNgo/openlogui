//! Agent Groups on the tab bar (ADR-0025, design `agent-group-mcp` decisions 6 and 10):
//! the table of the groups an agent opened through the MCP Server, each
//! with the code the agent names it by, its name and colour, Follow agent
//! and whether one of its calls is under way; opening and closing their
//! Agent Tabs; Follow agent. For the session only: nothing here is written
//! to `spaces.json` (a tab with a group never is).
//!
//! A group's Agent Tabs are the tabs in `Ws::tabs` that carry its key
//! (`TabRef::group`), in tab order: the table does not keep a second list.
//! "Apply to my view" and the Highlight Rules of Agent Tabs are in `view/agent_groups.rs`.

use crate::kit::colors;
use crate::kit::tokens::Palette;
use crate::spaces::entry::TabRef;
use crate::ws::{GroupId, ViewId, Ws};
use nsh_core::prelude::*;

/// The most Agent Groups open at once.
pub const GROUPS_MAX: usize = 4;
/// The most Agent Tabs in one Agent Group.
pub const TABS_MAX: usize = 8;
/// A group's name when the agent gives none.
pub const DEFAULT_NAME: &str = "Agent";

/// One Agent Group.
#[derive(Clone, PartialEq, Debug)]
pub struct AgentGroup {
    pub id: GroupId,
    /// What the agent sends to name it in its later calls: 128 random bits,
    /// as 32 hex digits. Whoever holds it acts on the group (it sits behind
    /// the server's token, design decision 6).
    pub code: String,
    /// The MCP client's name ("Claude Code"), on its chip.
    pub name: String,
    /// Its colour: a place in [`group_colors`], not taken by another open group.
    pub color: usize,
    /// Follow agent: a call that changes one of its Agent Tabs shows that tab.
    /// Off at first; the user going to another tab turns it off.
    pub follow: bool,
    /// Calls of its agent under way (the chip's busy mark while above 0).
    pub busy: u32,
    /// Its Agent Tabs show on the tab bar (false: folded into its chip).
    pub open: bool,
}

/// The Agent Groups of the window, in the order they were opened.
#[derive(Clone, Copy)]
pub struct Groups {
    pub(in crate::spaces) list: Signal<Vec<AgentGroup>>,
    /// The key the next group gets: never one used before in the session.
    next: Signal<u32>,
    /// What an agent's Command said last (`Ctx::note`): a count, its View
    /// and the text. An MCP call waiting for work that ends later (Next
    /// Error on a big log) answers with it when the work found nothing.
    pub(in crate::spaces) said: Signal<(u64, ViewId, String)>,
    /// The Agent Tabs an MCP call runs on now, once per call (a tab two
    /// calls run on is here twice): their Log Spaces read until the calls
    /// end (`live::Reason::Call`, `live::call`). Not tracked.
    pub(in crate::spaces) called: Signal<Vec<ViewId>>,
    /// Goes up when the Highlight Template library changed
    /// ([`crate::view::agent_groups::agent_templates_changed`]): the Agent Tabs that follow a
    /// Template work their rules in force out again ([`TabView::rules_in_force`]).
    pub(in crate::spaces) templates: Signal<u64>,
    /// The Template just deleted, for the Agent Tabs that followed it to keep its rules as their
    /// own: set with the change of `templates`, taken by `view::agent_groups::install_window_rules`.
    deleted: Signal<Option<log_core::hl_template::Template>>,
}

impl Groups {
    /// An MCP call began on Agent Tab `view`.
    pub fn call_began(self, view: ViewId) {
        self.called.update(|c| c.push(view));
    }

    /// The call on the Agent Tab at place `i` of [`Groups::called`] ended.
    pub fn call_ended(self, i: usize) {
        self.called.update(|c| {
            c.remove(i);
        });
    }

    /// An agent's Command said `text` on `view` (the call waiting on it reads it).
    pub fn said_on(self, view: ViewId, text: String) {
        self.said.update(|s| *s = (s.0 + 1, view, text));
    }

    pub fn called(self) -> ReadSignal<Vec<ViewId>> {
        self.called.read_only()
    }

    pub fn list(self) -> ReadSignal<Vec<AgentGroup>> {
        self.list.read_only()
    }

    pub fn templates(self) -> ReadSignal<u64> {
        self.templates.read_only()
    }

    /// The Highlight Template library changed: the Agent Tabs that follow a Template work their rules out again.
    /// `deleted` is the Template just deleted (`ChangeKind::Deleted`): an Agent Tab that followed
    /// it keeps its rules as its own list.
    pub fn templates_changed(self, deleted: Option<log_core::hl_template::Template>) {
        self.deleted.set(deleted);
        self.templates.update(|n| *n += 1);
    }

    /// The Template deleted with the last change, once.
    pub fn take_deleted(self) -> Option<log_core::hl_template::Template> {
        let mut t = None;
        self.deleted.update(|d| t = d.take());
        t
    }

    /// The group `id` goes (its Agent Tabs are closed already).
    pub fn remove(self, id: GroupId) {
        self.list.update(|v| v.retain(|g| g.id != id));
    }

    /// What an agent's Command said last: a count, its View and the text.
    pub fn said(self) -> ReadSignal<(u64, ViewId, String)> {
        self.said.read_only()
    }
}

impl Groups {
    pub fn new() -> Self {
        Groups { list: signal(Vec::new()), next: signal(1), said: signal((0, ViewId::USER, String::new())), called: signal(Vec::new()), templates: signal(0), deleted: signal(None) }
    }
}

/// A new group code: 128 random bits, as 32 hex digits.
fn new_code() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| format!("Could not make a group code: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// How far a colour used again moves toward the text colour, so it still
/// differs from its first use.
const REPEAT_TOWARD_FG: f32 = 0.45;
/// How far apart two group colours must be (RGB distance) to tell apart.
const COLOR_APART: f32 = 64.0;

fn apart(a: u32, b: u32) -> bool {
    let d = |s: u32| ((a >> s & 0xFF) as f32 - (b >> s & 0xFF) as f32).powi(2);
    (d(16) + d(8) + d(0)).sqrt() >= COLOR_APART
}

/// The four Agent Group colours of the Theme in use, in the order groups
/// take them. Tokens first (the palette's rule): the Syntax Color hues the
/// Theme already keeps clear of red, amber and the accent (SYN_IDENT,
/// SYN_NUMBER, SYN_STRING), then its ANSI magenta, cyan and green, then
/// PLACEHOLDER; a hue too near red (errors), amber (warnings), the accent
/// (what is pressed or chosen) or a colour already taken is passed over.
/// Each is made `readable` on the tab bar's ground. A Theme with fewer
/// hues than that has the first ones again, moved toward the text colour.
pub fn group_colors(p: &Palette) -> [u32; GROUPS_MAX] {
    let bg = p.chrome();
    let meaning = [p.error(), p.warn(), p.warn_text(), p.accent()];
    let tried = [p.syn_ident(), p.syn_number(), p.syn_string(), p.ansi(5), p.ansi(6), p.ansi(2), p.placeholder(), p.ansi(13), p.ansi(14)];
    let mut out: Vec<u32> = Vec::with_capacity(GROUPS_MAX);
    for c in tried {
        if out.len() == GROUPS_MAX {
            break;
        }
        let c = crate::kit::ansi::readable(p, c, bg);
        if meaning.iter().chain(out.iter()).all(|&o| apart(o, c)) {
            out.push(c);
        }
    }
    if out.is_empty() {
        out.push(crate::kit::ansi::readable(p, p.syn_ident(), bg));
    }
    let hues = out.len();
    while out.len() < GROUPS_MAX {
        let base = out[out.len() % hues];
        out.push(crate::kit::ansi::readable(p, colors::mix(base, p.fg(), REPEAT_TOWARD_FG), bg));
    }
    [out[0], out[1], out[2], out[3]]
}

/// The colour of a group's place `i` (its `AgentGroup::color`).
pub fn group_color(p: &Palette, i: usize) -> u32 {
    group_colors(p)[i % GROUPS_MAX]
}

/// Opens an Agent Group named `name` ("Agent" when None or blank): its
/// key and code. Refused while [`GROUPS_MAX`] are open.
pub fn open_group(w: Ws, name: Option<String>) -> Result<(GroupId, String), String> {
    let list = w.groups.list;
    if list.with_untracked(|v| v.len()) >= GROUPS_MAX {
        return Err(format!("There are already {GROUPS_MAX} Agent Groups open, the most there can be: ask the user to close one (its chip's menu, Close group) before opening another."));
    }
    let code = new_code()?;
    let id = GroupId(w.groups.next.get_untracked());
    w.groups.next.set(id.0 + 1);
    let name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| DEFAULT_NAME.to_string());
    // The first colour no open group has: two groups never share one.
    let taken: Vec<usize> = list.with_untracked(|v| v.iter().map(|g| g.color).collect());
    let color = (0..GROUPS_MAX).find(|c| !taken.contains(c)).unwrap_or(0);
    list.update(|v| v.push(AgentGroup { id, code: code.clone(), name, color, follow: false, busy: 0, open: true }));
    Ok((id, code))
}

/// The group an agent names by `code`; the error says it was closed.
pub fn group_by_code(w: Ws, code: &str) -> Result<GroupId, String> {
    let code = code.trim();
    w.groups
        .list
        .with_untracked(|v| v.iter().find(|g| g.code == code).map(|g| g.id))
        .ok_or_else(|| "This Agent Group is closed: the user closed it, or the app started again. Open a new one with open_group.".to_string())
}

/// Group `id` as it is now (None: closed).
pub fn group(w: Ws, id: GroupId) -> Option<AgentGroup> {
    w.groups.list.with_untracked(|v| v.iter().find(|g| g.id == id).cloned())
}

/// The Agent Tabs of group `id`: each one's place in `Ws::tabs` and tab, in tab order.
pub fn group_tabs(w: Ws, id: GroupId) -> Vec<(usize, TabRef)> {
    w.tabs.with_untracked(|v| v.iter().copied().enumerate().filter(|(_, t)| t.group == Some(id)).collect())
}

/// Changes group `id` (nothing if it is closed).
pub(crate) fn change_group(w: Ws, id: GroupId, f: impl FnOnce(&mut AgentGroup)) {
    if w.groups.list.with_untracked(|v| v.iter().any(|g| g.id == id)) {
        w.groups.list.update(|v| {
            if let Some(g) = v.iter_mut().find(|g| g.id == id) {
                f(g);
            }
        });
    }
}

/// Follow agent on group `id` on or off (the chip's menu).
pub fn set_follow(w: Ws, id: GroupId, on: bool) {
    change_group(w, id, |g| g.follow = on);
}

/// Folds group `id` into its chip, or shows its Agent Tabs again (a press on the chip).
pub fn flip_group_open(w: Ws, id: GroupId) {
    change_group(w, id, |g| g.open = !g.open);
}

/// The user went to another tab themselves: Follow agent turns off in every group.
pub fn follow_off(w: Ws) {
    if w.groups.list.with_untracked(|v| v.iter().any(|g| g.follow)) {
        w.groups.list.update(|v| v.iter_mut().for_each(|g| g.follow = false));
    }
}

/// For the MCP layer: a call of group `id`'s agent starts (`true`) or
/// ends (`false`). The chip shows its busy mark while one is under way
/// (calls may overlap: they are counted).
pub fn group_busy(w: Ws, id: GroupId, on: bool) {
    change_group(w, id, |g| g.busy = if on { g.busy + 1 } else { g.busy.saturating_sub(1) });
}
