//! The Commands dock: every Terminal Command usable in this Project, grouped
//! by Command Set. As a Device's row: a click opens one in its Commands tab
//! to edit it, a double click runs it there, on a Device chosen for it
//! ([`super::run`]); right-click or ⋯ gives Pin, Move to another Set…,
//! Delete. A click on a Set's name
//! opens its menu: where it is used, the Devices it runs on, Export, Delete.
//! A `.toml` dropped on the list becomes a Set used here. The head ("New
//! Command…" and its ▾) is `shell/left_dock.rs`'s; the ▾'s menu is [`add_menu`].

use nsh_icon_lucide::Lucide;
use crate::commands::copy_set;
use crate::commands::delete;
use crate::commands::delete_set;
use crate::commands::edit;
use crate::commands::engine;
use crate::commands::export_set;
use crate::commands::flip_device;
use crate::commands::flip_project;
use crate::commands::import;
use crate::commands::import_dialog;
use crate::commands::model;
use crate::commands::move_into;
use crate::commands::pinned;
use crate::commands::remove_here;
use crate::commands::sets;
use crate::commands::toggle_pin;
use crate::commands::why_not;
use crate::commands::set_dialog;
use crate::commands::set_menu;
use crate::ws::Ws;
use std::path::{Path, PathBuf};
use super::model::CmdSet;
use super::model::SetKind;
use super::model::Source;
use super::model::TermCmd;
use super::run::run_in_tab;
use super::run::shown_device;
use nsh_core::prelude::*;

use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::kit::Appearance;
use crate::kit::Shape;
use nsh_base::theme;
use nsh_core::prelude::AdaptiveColor;
use crate::kit::overlay::tip;
use nsh_core::element::FileDropEvent;
use nsh_core::element::desktop::{MenuItem, popup_menu, popup_menu_at};

/// A row's ▸: smaller than the other glyphs, it leads the name. One of a kind.
const PLAY_ICON: f32 = 9.0;
pub fn panel(w: Ws) -> View {
    view()
        .flex_1()
        .min_h(px(0.0))
        .test_id("commands-dock")
        .child(dock_filter("cmds-filter", "Filter: name or description", w.cmds.q))
        .child(list(w))
}

/// The ▾ of the dock's head, at `at`: more ways to add commands.
pub fn add_menu(w: Ws, at: Point<Points>) {
    let others = set_menu::other_sets(w);
    let none = others.is_empty();
    let items = vec![
        MenuItem::new("New Set…").on_select(move || set_dialog::open_new(w, None)),
        MenuItem::submenu("Use a Set from another Project…", others).disabled(none),
        MenuItem::new("Import Set from file…").subtitle(".toml").on_select(move || import_dialog(w)),
    ];
    let _ = popup_menu_at(items, at);
}

fn list(w: Ws) -> View {
    let c = w.cmds;
    // What the rows show, without the commands' steps: a keystroke in a Script
    // is saved and read back at once and changes only those, so the rows are
    // not made again. What a press needs of a command
    // beyond this, its steps, is asked for then ([`whole`]). The helpers below
    // read `loaded` untracked: this memo is what makes the list run again.
    let snap = computed(move || w.cmds.loaded().with(|l| l.without_steps()));
    // Focus goes to a neighbor row when the focused command is deleted or removed from the Project (the rows' own order).
    let rf = crate::kit::row_focus::RowFocus::new(move || {
        let l = snap.get();
        let q = c.q.get().to_lowercase();
        let built = model::builtins().into_iter().filter(|b| matches(b, &q)).map(|b| row_key(&b));
        let sets = l.sets.iter().filter(|s| s.here).flat_map(|s| s.cmds.iter().filter(|x| matches(x, &q)).map(row_key).collect::<Vec<_>>());
        built.chain(sets).collect()
    });
    let body = dynamic(move || {
        let l = snap.get();
        let q = c.q.get().to_lowercase();
        // The saved Devices: a row says which of them fill a value (Device Variables).
        let devs = w.dev.list().get();
        let mut v = view().pt_0p5().pb_2();
        let empty = !q.is_empty() && !model::builtins().iter().any(|b| matches(b, &q)) && !l.sets.iter().any(|s| s.here && s.cmds.iter().any(|x| matches(x, &q)));
        if empty {
            v = v.child(empty_state(format!("No command matches “{}”", c.q.get_untracked().trim()), NoteTone::Muted, "cmds-none", Vec::new()));
        }
        // The built-ins first: they are in every Project.
        let built: Vec<TermCmd> = model::builtins().into_iter().filter(|b| matches(b, &q)).collect();
        if !built.is_empty() {
            v = v.child(group_head(w, None, "Built in".to_string(), "every Project".to_string()));
            for b in built {
                v = v.child(row(w, None, b, &devs, &rf));
            }
        }
        for s in l.sets.iter().filter(|s| s.here) {
            let sub = set_sub(s, l.root.as_ref());
            let shown: Vec<TermCmd> = s.cmds.iter().filter(|x| matches(x, &q)).cloned().collect();
            if !q.is_empty() && shown.is_empty() {
                continue;
            }
            v = v.child(group_head(w, Some(s.clone()), s.label(), sub));
            if c.set_menu.with(|m| m.as_ref() == Some(&s.file)) {
                v = v.child(set_menu(w, s));
            }
            if s.cmds.is_empty() {
                v = v.child(note("Empty. Open a command and choose this Set.", NoteTone::Hint).mx_3().mt_0p5().mb_1p5());
            }
            for x in shown {
                v = v.child(row(w, Some(s.clone()), x, &devs, &rf));
            }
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

/// Opens a file in the app the system gives it; says so when it could not.
fn open_file(w: Ws, p: PathBuf) {
    w.root.run(|| {
        spawn(async move {
            if let Err(e) = nsh_core::element::open_path(p.clone()).await {
                w.say(format!("Could not open {}: {e}", p.display()));
            }
        })
    });
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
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

/// `every Project`, `also in payments · on #prod`.
fn set_sub(s: &CmdSet, root: Option<&PathBuf>) -> String {
    match s.kind {
        SetKind::Mine => "every Project".to_string(),
        SetKind::Project => ".logviewer/commands.toml".to_string(),
        SetKind::Named => {
            let others: Vec<String> = s.projects.iter().filter(|p| Some(*p) != root).map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).collect();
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

fn group_head(w: Ws, s: Option<CmdSet>, name: String, sub: String) -> View {
    let c = w.cmds;
    let id = format!("cmds-set-{}", s.as_ref().map_or("built".to_string(), |s| s.name.clone()));
    let mut v = view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .pt_2p5()
        .pb_1()
        .pl_3()
        .pr_2()
        .test_id(&id)
        .child(cap(name.to_uppercase()).text_color(if s.as_ref().is_some_and(|s| s.kind == SetKind::Project) { theme().ok_text() } else { theme().muted_foreground })) // style-ok: only the Project's own Set is told by the ok color
        .child(ui(sub).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().ghost()));
    if let Some(s) = s {
        let file = s.file.clone();
        v = v
            .cursor_pointer()
            .hover_bg()
            .tooltip(tip(format!("Where {} is used, and the Devices it runs on", s.label())))
            .on_press(move || c.set_menu.set(if c.set_menu.get_untracked().as_ref() == Some(&file) { None } else { Some(file.clone()) }))
            .child(more_dots(size::ICON).text_color(theme().faint()));
    }
    v
}

/// The Set's menu, under its name: where it is used, the Devices it runs on, what can be done with it.
fn set_menu(w: Ws, s: &CmdSet) -> View {
    let project = untracked(|| crate::commands::project_name(w));
    let said = match s.kind {
        SetKind::Mine => "In every Project. New commands land here.".to_string(),
        SetKind::Project => format!("In {project} only: kept in its .logviewer/commands.toml, shared with whoever has the folder."),
        SetKind::Named => "In the Projects ticked below. To use it in another Project, open that Project and choose it from ▾.".to_string(),
    };
    let mut m = view().p_1().child(note(said, NoteTone::Hint).mx_2().my_1());
    // Runs on: one chip per Device; none ticked is every Device.
    let devs = w.dev.list().get();
    let ticked = s.devices.len();
    let prev = if ticked == 0 { "none ticked: every Device".to_string() } else { format!("{ticked} of {} Devices", devs.len()) };
    let mut chips = view().flex_row().flex_wrap().gap_1();
    for d in devs.iter() {
        let set = s.clone();
        let name = d.name.clone();
        let on = s.devices.contains(&d.name);
        chips = chips.child(btn(d.name.clone(), format!("cmds-set-dev-{}", d.name)).shape(Shape::Circular).size(BtnSize::Small).checked(on).on_press(move || flip_device(w, &set, &name)).tooltip(tip(format!("{:?}", d.kind).to_uppercase())));
    }
    if devs.is_empty() {
        chips = chips.child(note("No Devices yet", NoteTone::Hint));
    }
    m = m.child(view().px_2().pt_1().pb_1p5().gap_1p5().child(ui(format!("Runs on · {prev}")).text_xs().text_color(theme().muted_foreground)).child(chips));
    // Used in: the Projects it lists, and this one.
    if s.kind == SetKind::Named {
        let root = w.cmds.loaded().with_untracked(|l| l.root.clone());
        let mut all = s.projects.clone();
        if let Some(r) = &root {
            if !all.contains(r) {
                all.insert(0, r.clone());
            }
        }
        m = m.child(ui("Used in").px_2().pt_1().pb_0p5().text_xs().text_color(theme().faint()));
        for p in all {
            let on = s.projects.contains(&p);
            let this = root.as_ref() == Some(&p);
            let (set, p2) = (s.clone(), p.clone());
            let shown = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let content = view()
                .flex_1()
                .flex_row()
                .items_center()
                .gap_2()
                .child(ui(shown.clone()).flex_1().font_weight(if this { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }))
                .child(ui(if this { "this Project" } else { "" }).text_color(theme().faint()));
            m = m.child(
                checkbox(shown, format!("cmds-set-project-{}", p.display()))
                    .checked(on)
                    .label(content)
                    .row(RowSize::Medium)
                    .on_change(move |_| flip_project(w, &set, &p2))
                    .tooltip(tip(p.display().to_string())),
            );
        }
    }
    m = m.child(view().h(px(1.0)).mx_0p5().my_1().bg(theme().line_soft()));
    let act = |label: String, hint: &'static str, color: AdaptiveColor, id: &'static str, f: Box<dyn Fn()>| {
        list_row(id)
            .rounded()
            .on_press(move || f())
            .child(ui(label).flex_1().text_color(color))
            .child(ui(hint).text_xs().text_color(theme().faint()))
    };
    // A Set whose file is not made yet has nothing to open.
    if s.file.exists() {
        let file = s.file.clone();
        m = m.child(act(format!("Open {}", file_name(&s.file)), "", theme().foreground, "cmds-set-open", Box::new(move || open_file(w, file.clone()))));
    }
    let (a, b) = (s.clone(), s.clone());
    m = m.child(act("Export file…".into(), ".toml", theme().foreground, "cmds-set-export", Box::new(move || export_set(w, &a))));
    m = m.child(act("Copy as text".into(), "", theme().foreground, "cmds-set-copy", Box::new(move || copy_set(w, &b))));
    if s.kind == SetKind::Named {
        let (a, b) = (s.clone(), s.clone());
        m = m.child(view().h(px(1.0)).mx_0p5().my_1().bg(theme().line_soft()));
        m = m.child(act("Remove from this Project".into(), "", theme().foreground, "cmds-set-remove", Box::new(move || remove_here(w, &a))));
        m = m.child(act("Delete Set".into(), "", theme().destructive, "cmds-set-delete", Box::new(move || delete_set(w, &b))));
    }
    compact_card().mx_2().mb_1().test_id("cmds-set-menu").child(m)
}

/// One command: ▸ name args key ⋯. A click opens it to edit; a double
/// click runs it in its tab. One that cannot run here is faint (a double
/// click says why). No Device is chosen here: its values show as written,
/// and the tooltip says which saved Devices fill one themselves (`devs`,
/// commands-review 11).
/// What tells a command's row from another's: its Set and its name.
fn row_key(c: &TermCmd) -> String {
    format!("{:?}/{}", c.from, c.name)
}

fn row(w: Ws, set: Option<CmdSet>, c: TermCmd, devs: &[log_core::device::Device], rf: &crate::kit::row_focus::RowFocus<String>) -> View {
    let why = untracked(|| why_not(w, set.as_ref(), &c));
    let hidden = w.cmds.loaded().with_untracked(|l| l.hidden_by(&c));
    let usable = why.is_none();
    let what = if c.about.is_empty() { format!("/{}", c.name) } else { c.about.clone() };
    let filled: String = engine::filled_by(&c.args, devs).into_iter().map(|(v, by)| format!("\n{v} filled by {}{}", by.join(", "), if by.len() < devs.len() { "; asked elsewhere" } else { "" })).collect();
    let tip_text = match &why {
        Some(y) => format!("{y}{filled}\nClick: edit · Double-click: run"),
        None => format!("{what}{filled}\nClick: edit · Double-click: run"),
    };
    let args = match &hidden {
        Some(by) => format!("hidden by the {by}'s"),
        None => c.args.clone(),
    };
    // The row holds the command without its steps: a press asks for them then.
    let (run_c, menu_c, edit_c, pin_c) = (c.clone(), c.clone(), c.clone(), c.clone());
    let pressed = w.cmds.pressed_on;
    let pin_on = pinned(w, &c.name);
    let mut r = list_row(format!("cmds-row-{}", c.name))
        .appearance(RowAppearance::Sidebar)
        .dimmed(!usable)
        .face()
        .tooltip(tip(tip_text))
        .element_ref(&rf.item(&row_key(&c)))
        .on_focus(rf.on_focus(&row_key(&c)))
        .on_blur(rf.on_blur(&row_key(&c)))
        .on_press(move |e: &PressEvent| {
            if e.clicks >= 2 {
                run_in_tab(w, &run_c, pressed.get_untracked())
            } else {
                pressed.set(shown_device(w));
                edit(w, &whole(w, &edit_c))
            }
        })
        .on_context_menu(move |_: &ContextMenuEvent| row_menu(w, &whole(w, &menu_c)))
        .child(icon(Lucide::Play, PLAY_ICON).text_color(if usable { theme().ok_text() } else { theme().ghost() }))
        .child(mono(format!("/{}", c.name)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(if hidden.is_some() { theme().ghost() } else { theme().primary }))
        .child(mono(args).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().ghost()));
    if usable && !c.key.is_empty() {
        r = r.child(mono(crate::kit::key_label(&c.key)).text_xs().text_color(theme().muted_foreground));
    }
    // The pin's room is kept while unpinned, so the shortcut label does not
    // move on Pin / Unpin and lines up between rows (ticket 16, row 5).
    r = if pin_on {
        r.child(ibtn(Lucide::Pin, "Unpin from the Terminal", format!("cmds-pin-{}", c.name)).size(BtnSize::Xs).icon_color(theme().primary).in_row().on_press(move || toggle_pin(w, &pin_c.name)))
    } else {
        r.child(view().w(px(size::BTN_XS)).h(px(size::BTN_XS)).flex_none())
    };
    r.child(more_btn("More", format!("cmds-more-{}", c.name)).size(BtnSize::Xs).icon_color(theme().faint()).in_row().on_press(move || row_menu(w, &whole(w, &c))))
}

/// `c` as the files hold it now, with its steps (the rows are made without them).
fn whole(w: Ws, c: &TermCmd) -> TermCmd {
    w.cmds.loaded().with_untracked(|l| l.sets.iter().flat_map(|s| &s.cmds).find(|x| x.name == c.name && x.from == c.from).cloned()).unwrap_or_else(|| c.clone())
}

/// A command's menu: Pin / Unpin, Move to another Set…, Delete (a click edits it).
pub fn row_menu(w: Ws, c: &TermCmd) {
    let mut items = Vec::new();
    let (a, d) = (c.clone(), c.clone());
    items.push(MenuItem::new(if pinned(w, &c.name) { "Unpin from the Terminal" } else { "Pin to the Terminal" }).on_select(move || toggle_pin(w, &a.name)));
    if c.from != Source::Built {
        let mut to = Vec::new();
        for s in sets(w).into_iter().filter(|s| s.here && Some(s.file.as_path()) != c.from.file()) {
            let (x, f) = (c.clone(), s.file.clone());
            to.push(MenuItem::new(s.label()).on_select(move || move_into(w, &x, &f)));
        }
        let x = c.clone();
        to.push(MenuItem::separator());
        to.push(MenuItem::new("New Set…").on_select(move || set_dialog::open_new(w, Some(x.name.clone()))));
        items.push(MenuItem::submenu("Move to another Set…", to));
        items.push(MenuItem::separator());
        items.push(MenuItem::new("Delete").on_select(move || delete(w, &d)));
    }
    let _ = popup_menu(items);
}
