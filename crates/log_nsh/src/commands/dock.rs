//! The Commands dock: every Terminal Command usable in this Project, as a tree
//! of Command Sets (the Project's, the named ones, My commands, then Built in).
//! A press on a Set's row folds it (kept while the app runs); under the pointer
//! or with the focus its end is + (New Command in it) and ⋯ (its menu). A
//! command's row is as a Device's: a click opens it in its Commands tab to edit
//! it, a double click runs it there, on a Device chosen for it
//! ([`super::run`]); its end is then ▷ (Run) and ⋯. The head ("New Command…"
//! and its ▾) is `shell/left_dock.rs`'s; the ▾'s menu is [`add_menu`]. A
//! `.toml` dropped on the list becomes a Set used here.

use nsh_icon_lucide::Lucide;
use crate::commands::cmd_menu;
use super::actions::look_at;
use crate::commands::engine;
use crate::commands::import;
use crate::commands::import_dialog;
use crate::commands::model;
use crate::commands::new_dialog;
use crate::commands::variables;
use crate::commands::pinned;
use crate::commands::set_dialog;
use crate::commands::set_menu::{self, open_file};
use crate::commands::why_not;
use crate::ws::Page;
use crate::ws::Ws;
use std::path::Path;
use super::actions::whole;
use super::model::file_name;
use super::model::CmdSet;
use super::model::Loaded;
use super::model::SetKind;
use super::model::TermCmd;
use super::run::run_in_tab;
use super::run::shown_device;
use nsh_core::prelude::*;

use crate::kit::*;
use nsh_base::theme;
use crate::kit::overlay::tip;
use nsh_core::element::FileDropEvent;
use nsh_core::element::desktop::MenuItem;

/// How far a command's row is in: one step past its Set's name.
const CMD_INDENT: f32 = size::ICON_SM + sp::XXL + sp::XL;

pub fn panel(w: Ws) -> View {
    view()
        .flex_1()
        .min_h(px(0.0))
        .test_id("commands-dock")
        .child(dock_filter("cmds-filter", "Filter: name or description", w.cmds.q))
        .child(list(w))
}

/// The ▾ of the dock's head, at `at`: more ways to add commands, and the values Devices fill in them.
pub fn add_menu(w: Ws, at: Point<Points>) {
    let others = set_menu::other_sets(w);
    let none = others.is_empty();
    // Off, it says why in its own words: a second line shows only on macOS.
    let other = if none { MenuItem::new("Use a Set from another Project… (there is none)").disabled(true) } else { MenuItem::submenu("Use a Set from another Project…", others) };
    let items = vec![
        MenuItem::new("New Set…").on_select(move || set_dialog::open_new(w, None)),
        other,
        MenuItem::new("Import Set from file…").subtitle(".toml").on_select(move || import_dialog(w)),
        MenuItem::separator(),
        // Off, it says why in its own words, as above.
        if variables::can_open(w) { MenuItem::new("Device Variables…").on_select(move || variables::open(w)) } else { MenuItem::new("Device Variables… (there is no Device)").disabled(true) },
    ];
    let _ = crate::kit::overlay::native_menu(w.root, items, Some(at));
}

/// One Set of the list (`set` `None`: Built in): its commands that match the filter, and how many it has.
struct Group {
    set: Option<CmdSet>,
    cmds: Vec<TermCmd>,
    total: usize,
}

/// The Sets the list shows, in its order, for the filter `q` (in lower case; a Set with no match is left out).
fn groups(l: &Loaded, q: &str) -> Vec<Group> {
    l.sets
        .iter()
        .filter(|s| s.here)
        .map(|s| (Some(s.clone()), s.cmds.clone()))
        .chain(std::iter::once((None, model::builtins())))
        .filter_map(|(set, all)| {
            let total = all.len();
            let cmds: Vec<TermCmd> = all.into_iter().filter(|c| matches(c, q)).collect();
            (q.is_empty() || !cmds.is_empty()).then_some(Group { set, cmds, total })
        })
        .collect()
}

fn list(w: Ws) -> View {
    let c = w.cmds;
    // What the rows show, without the commands' steps: a keystroke in a Script
    // is saved and read back at once and changes only those, so the rows are
    // not made again. What a press needs of a command beyond this, its steps,
    // is asked for then ([`whole`]). The helpers below read `loaded`
    // untracked: this memo is what makes the list run again.
    let snap = computed(move || w.cmds.loaded().with(|l| l.without_steps()));
    // Focus goes to a neighbor row when the focused command is deleted or removed from the Project (the rows' own order).
    let rf = crate::kit::row_focus::RowFocus::new(move || {
        let l = snap.get();
        let q = c.q.get().to_lowercase();
        let folded = c.folded.get();
        let mut keys = Vec::new();
        for g in groups(&l, &q) {
            let file = g.set.as_ref().map(|s| s.file.clone());
            keys.push(set_key(file.as_deref()));
            if !q.is_empty() || !folded.contains(&file) {
                keys.extend(g.cmds.iter().map(row_key));
            }
        }
        keys
    });
    let body = dynamic(move || {
        let l = snap.get();
        let typed = c.q.get();
        let q = typed.to_lowercase();
        // The saved Devices: a row says which of them fill a value (Device Variables).
        let devs = w.dev.list().get();
        let mut v = view().py_1();
        let found = groups(&l, &q);
        if found.is_empty() {
            v = v.child(empty_state(format!("No command matches “{}”", typed.trim()), NoteTone::Muted, "cmds-none", Vec::new()));
        }
        for g in found {
            v = v.child(group(w, g, !q.is_empty(), l.root.as_deref(), devs.clone(), &rf));
        }
        for e in &l.errors {
            v = v.child(note(e.clone(), NoteTone::Error).mx_3().mt_1p5());
            // The file it is about, to open and mend (a message starts with its path).
            if let Some(s) = l.sets.iter().find(|s| e.starts_with(&format!("{}: ", s.file.display()))) {
                v = v.child(open_link(w, s));
            }
        }
        v
    });
    view()
        .flex_1()
        .min_h(px(0.0))
        .on_file_drop(move |e: &FileDropEvent| {
            for u in &e.uris {
                if let Some(p) = log_core::space_text::file_path(u).filter(|p| p.extension().is_some_and(|x| x == "toml")) {
                    import(w, &p);
                }
            }
        })
        .test_id("cmds-list")
        .child(scroll().flex_1().min_h(px(0.0)).child(body))
}

/// A Set's row and, while it is unfolded, its commands. Folding makes only the commands again, so the Set's row keeps
/// the focus. While the filter has text every Set shown is unfolded.
fn group(w: Ws, g: Group, filtering: bool, root: Option<&Path>, devs: Vec<log_core::device::Device>, rf: &crate::kit::row_focus::RowFocus<String>) -> View {
    let c = w.cmds;
    let file = g.set.as_ref().map(|s| s.file.clone());
    let open = computed(move || filtering || !c.folded.with(|f| f.contains(&file)));
    let head = set_row(w, g.set.as_ref(), g.total, filtering, open, root, rf);
    let Group { set, cmds, .. } = g;
    let rf = rf.clone();
    view().child(head).child(dynamic(move || {
        let mut v = view();
        if open.get() {
            for x in &cmds {
                v = v.child(row(w, set.clone(), x.clone(), &devs, &rf));
            }
        }
        v
    }))
}

/// "Open commands.toml" (the Set's file, by its name) under a file that could not be read.
fn open_link(w: Ws, s: &CmdSet) -> View {
    let file = s.file.clone();
    let label = format!("Open {}", file_name(&file));
    let said = file.display().to_string();
    view().flex_row().px_3().pt_0p5().child(link_btn(label, format!("cmds-open-{}", s.name)).on_press(move || open_file(w, file.clone())).tooltip(tip(said)))
}

fn matches(c: &TermCmd, q: &str) -> bool {
    q.is_empty() || c.name.to_lowercase().contains(q) || c.about.to_lowercase().contains(q)
}

/// Where a Set is limited: `also in payments · on #prod`; the Project's, its file. My commands (every Project) says nothing.
fn set_sub(s: &CmdSet, root: Option<&Path>) -> String {
    match s.kind {
        SetKind::Mine => String::new(),
        SetKind::Project => ".logviewer/commands.toml".to_string(),
        SetKind::Named => {
            let others: Vec<String> = s.projects.iter().filter(|p| Some(p.as_path()) != root).map(|p| file_name(p)).collect();
            let mut parts = Vec::new();
            if !others.is_empty() {
                parts.push(format!("also in {}", others.join(", ")));
            }
            if !s.devices.is_empty() {
                parts.push(format!("on {}", s.scope()));
            }
            parts.join(" · ")
        }
    }
}

/// What tells a Set's row from the others (`None`: Built in).
fn set_key(file: Option<&Path>) -> String {
    format!("set {file:?}")
}

/// A Set: chevron, name, where it is limited, and the number of its commands, which gives way to + and ⋯. A press folds
/// and unfolds it. An empty one has no chevron and no press.
fn set_row(w: Ws, set: Option<&CmdSet>, total: usize, filtering: bool, open: Memo<bool>, root: Option<&Path>, rf: &crate::kit::row_focus::RowFocus<String>) -> View {
    let c = w.cmds;
    let id = set.map_or("built".to_string(), |s| s.name.clone());
    let label = set.map_or("Built in".to_string(), CmdSet::label);
    let sub = set.map_or(String::new(), |s| set_sub(s, root));
    let file = set.map(|s| s.file.clone());
    let key = set_key(file.as_deref());
    let (hover, focus) = (signal(false), signal(false));
    // Built in has no buttons: its count stays.
    let has_menu = set.is_some();
    let hot = move || has_menu && (hover.get() || focus.get());

    let mut mark = view().w(px(size::ICON_SM)).flex_none();
    if total > 0 {
        mark = mark.child(dynamic(move || view().child(icon(if open.get() { Lucide::ChevronDown } else { Lucide::ChevronRight }, size::ICON_SM).text_color(theme().muted_foreground))));
    }
    let count = view().px_1p5().child(ui(total.to_string()).text_xs().text_color(theme().muted_foreground));
    let actions = match set {
        Some(s) => {
            // My commands is where a new command goes when no Set is named.
            let to = (s.kind != SetKind::Mine).then(|| s.file.clone());
            let menu_set = s.clone();
            view()
                .flex_row()
                .child(ibtn(Lucide::Plus, format!("New command in {label}"), format!("cmds-plus-{id}")).size(BtnSize::Xs).icon_color(theme().muted_foreground).in_row().on_press(move || new_dialog::open(w, to.clone())))
                .child(more_btn("More", format!("cmds-setmore-{id}")).size(BtnSize::Xs).icon_color(theme().muted_foreground).in_row().on_press(move || set_popup(w, &menu_set)))
        }
        None => view(),
    };

    let mut r = list_row(format!("cmds-set-{id}")).appearance(RowAppearance::Sidebar);
    if total == 0 {
        r = r.passive();
    }
    let at = rf.item(&key);
    at.on_focus_in(move || focus.set(true));
    at.on_focus_out(move || focus.set(false));
    let mut v = r
        .face()
        .element_ref(&at)
        .on_focus(rf.on_focus(&key))
        .on_blur(rf.on_blur(&key))
        .on_mouse_enter(move |_: &MouseEvent| hover.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hover.set(false))
        .child(mark)
        .child(ui(label.clone()).flex_shrink(1.0).min_w(px(0.0)).truncate().font_weight(FontWeight::MEDIUM))
        .child(ui(sub.clone()).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().muted_foreground))
        .child(row_end(hot, count, actions));
    if !sub.is_empty() {
        v = v.tooltip(tip(format!("{label} · {sub}")));
    }
    if total > 0 {
        v = disclosure_trigger(v, move || open.get()).on_press(move || {
            if !filtering {
                c.folded.update(|f| {
                    if !f.remove(&file) {
                        f.insert(file.clone());
                    }
                });
            }
        });
    }
    if let Some(s) = set {
        let s = s.clone();
        v = v.on_context_menu(move |_: &ContextMenuEvent| set_popup(w, &s));
    }
    v
}

/// A Set's menu (its ⋯ and a right click on its row), of the Set as the files hold it now.
fn set_popup(w: Ws, s: &CmdSet) {
    let now = w.cmds.loaded().with_untracked(|l| l.sets.iter().find(|x| x.file == s.file).cloned()).unwrap_or_else(|| s.clone());
    let _ = crate::kit::overlay::native_menu(w.root, set_menu::items(w, &now), None);
}

/// What tells a command's row from another's: its Set and its name.
fn row_key(c: &TermCmd) -> String {
    format!("{:?}/{}", c.from, c.name)
}

/// One command: name args, its Shortcut and pin, which give way to ▷ and ⋯. A click opens it to edit; a double
/// click runs it in its tab. One that cannot run here is faint (a double click says why). No Device is chosen here:
/// its values show as written, and the tooltip says which saved Devices fill one themselves (`devs`,
/// commands-review 11).
fn row(w: Ws, set: Option<CmdSet>, c: TermCmd, devs: &[log_core::device::Device], rf: &crate::kit::row_focus::RowFocus<String>) -> View {
    let why = untracked(|| why_not(w, set.as_ref(), &c));
    let hidden = w.cmds.loaded().with_untracked(|l| l.hidden_by(&c));
    let usable = why.is_none();
    let what = if c.about.is_empty() { format!("/{}", c.name) } else { c.about.clone() };
    let filled: String = engine::filled_by(&c.args, devs).into_iter().map(|(v, by)| format!("\n{v} filled by {}{}", by.join(", "), if by.len() < devs.len() { "; asked elsewhere" } else { "" })).collect();
    let tip_text = match &why {
        Some(y) => format!("{y}{filled}\nClick: edit · Double-click: run"),
        // On the row, not on ▷: the Shortcut runs it in the Terminal, ▷ in its tab. The key at the row's end gives way
        // to the buttons under the pointer.
        None => format!("{}{filled}\nClick: edit · Double-click: run", crate::kit::with_key(&what, &if c.key.is_empty() { String::new() } else { crate::kit::key_label(&c.key) })),
    };
    let args = match &hidden {
        Some(by) => format!("hidden by the {by}'s"),
        None => c.args.clone(),
    };
    // The one whose tab shows: of two commands of one name, the one the tab edits.
    let is_hidden = hidden.is_some();
    let (name, file) = (c.name.clone(), c.from.file().map(Path::to_path_buf));
    let on = computed(move || {
        let shown = w.page.with(|p| matches!(p, Some(Page::Command(n)) if *n == name));
        shown && w.cmds.drafts.with(|m| m.get(&name).map_or(!is_hidden, |d| d.file == file))
    });
    // The row holds the command without its steps: a press asks for them then.
    let (run_c, menu_c, edit_c) = (c.clone(), c.clone(), c.clone());
    let pressed = w.cmds.pressed_on;
    let key = row_key(&c);
    let (hover, focus) = (signal(false), signal(false));

    let mut rest = view().flex_row().items_center().gap_1p5().px_1p5();
    if usable && !c.key.is_empty() {
        rest = rest.child(mono(crate::kit::key_label(&c.key)).text_xs().text_color(theme().muted_foreground));
    }
    let pin_name = c.name.clone();
    rest = rest.child(dynamic(move || {
        if pinned(w, &pin_name) {
            view().label("Pinned to the Terminal").test_id(&format!("cmds-pin-{pin_name}")).child(icon(Lucide::Pin, size::ICON_SM).text_color(theme().muted_foreground))
        } else {
            view()
        }
    }));
    let (play_c, more_c) = (c.clone(), c.clone());
    let actions = view()
        .flex_row()
        .child(ibtn(Lucide::Play, format!("Run /{}", c.name), format!("cmds-run-{}", c.name)).size(BtnSize::Xs).icon_color(theme().muted_foreground).in_row().on_press(move || run_in_tab(w, &whole(w, &play_c), shown_device(w))))
        .child(more_btn("More", format!("cmds-more-{}", c.name)).size(BtnSize::Xs).icon_color(theme().muted_foreground).in_row().on_press(move || cmd_popup(w, &whole(w, &more_c))));

    let at = rf.item(&key);
    at.on_focus_in(move || focus.set(true));
    at.on_focus_out(move || focus.set(false));
    list_row(format!("cmds-row-{}", c.name))
        .appearance(RowAppearance::Sidebar)
        .indent(CMD_INDENT)
        .selected(move || on.get())
        .dimmed(!usable)
        .face()
        .tooltip(tip(tip_text))
        .element_ref(&at)
        .on_focus(rf.on_focus(&key))
        .on_blur(rf.on_blur(&key))
        .on_mouse_enter(move |_: &MouseEvent| hover.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hover.set(false))
        .on_press(move |e: &PressEvent| {
            if e.clicks >= 2 {
                run_in_tab(w, &run_c, pressed.get_untracked())
            } else {
                pressed.set(shown_device(w));
                look_at(w, &whole(w, &edit_c))
            }
        })
        .on_context_menu(move |_: &ContextMenuEvent| cmd_popup(w, &whole(w, &menu_c)))
        .child(mono(format!("/{}", c.name)).flex_shrink(1.0).min_w(px(0.0)).truncate().text_xs().text_color(move || {
            if is_hidden {
                theme().muted_foreground
            } else if on.get() {
                theme().primary
            } else {
                theme().foreground
            }
        }))
        .child(mono(args).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().muted_foreground))
        .child(row_end(move || hover.get() || focus.get(), rest, actions))
}

/// A command's menu (its ⋯ and a right click on its row): Run…, then the list of its tab's ⋯.
fn cmd_popup(w: Ws, c: &TermCmd) {
    let _ = crate::kit::overlay::native_menu(w.root, menu_items(w, c), None);
}

/// The items of that menu, which the Command's tab has too.
pub(super) fn menu_items(w: Ws, c: &TermCmd) -> Vec<MenuItem> {
    let run = c.clone();
    let mut items = vec![MenuItem::new("Run…").on_select(move || run_in_tab(w, &run, shown_device(w))), MenuItem::separator()];
    items.extend(cmd_menu::items(w, c));
    items
}
