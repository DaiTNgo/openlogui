//! The title bar (the system's is hidden; its window controls sit inside
//! it, the traffic lights on the left on macOS, the caption buttons on the
//! right on Windows). It names what the tab shows: the Project and the Log
//! Space, or the page. The Log Space's name (in a File View the file's) opens
//! the menu of its row in the Log Spaces dock.

use crate::spaces::actions::Target;
use crate::spaces::ask::{self, Place};
use super::space_menu::ASKS;
use crate::spaces::entry::{SourceSpec, SpaceEntry, SpaceKind};
use nsh_base::{theme, title_bar, TitleBarElement};
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::kit::overlay::tip_wrapped;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;

/// The Project's name: the folder that holds `.logviewer/` at or above the
/// shown Log Space's first file, or, with no file, at or above `cwd` (given
/// only when no tab is shown: the app was started from a terminal inside a
/// Project). Anything else has none: a
/// file's own folder or a launcher's working folder
/// (`C:\Windows\System32`, the install folder, `$HOME`, `/`) names no
/// Project (ticket nsh-platform-hardcodes 07).
pub fn project_name(first_file: Option<&std::path::Path>, cwd: Option<&std::path::Path>) -> Option<String> {
    use std::path::Path;
    let project_root = |d: &Path| d.ancestors().find(|a| a.join(".logviewer").is_dir()).and_then(|r| r.file_name()).map(|n| n.to_string_lossy().into_owned());
    let start = match first_file {
        Some(f) => f.parent(),
        None => cwd,
    };
    start.filter(|d| d.is_absolute()).and_then(project_root)
}

/// The widest a breadcrumb part (the Project's, the Log Space's or a file's
/// name) gets before it is cut with an ellipsis, so a long name never runs
/// under ⌘K (ticket 16, row 7). One of a kind: only the title has crumbs.
const CRUMB_MAX_W: f32 = 240.0;

/// What the title names.
#[derive(Clone, PartialEq)]
enum Shown {
    Nothing,
    Page(Page),
    /// The tab of a Log Space, or of one of its files (File View).
    Log(u64, Option<usize>),
}

/// The texts of the title, and what its button needs.
#[derive(Clone, Copy)]
struct Crumbs {
    project: Memo<Option<String>>,
    space: Memo<String>,
    /// The file of a File View (else empty).
    file: Memo<String>,
    /// Where what is named comes from, for the tooltip.
    path: Memo<String>,
    /// The name's menu is up.
    open: Signal<bool>,
    button: ElementRef,
    /// The keyboard focus of the button.
    focus: ElementRef,
}

/// Where the lines of `e` (or of its file `part`) come from: the path of one
/// file (`device:path` for one on a Device), else "3 files in ~/logs/payments".
/// `live`: the labels of a Live Log Space's files.
fn source_path(e: &SpaceEntry, live: Option<Vec<String>>, part: Option<usize>) -> String {
    let labels: Vec<String> = match (live.filter(|l| !l.is_empty()), &e.loaded) {
        (Some(l), _) => l,
        // A Static one's sources are its files, in order (a Remote Copy is named by its Device, not by its copy).
        (None, Some(sp)) if e.kind == SpaceKind::Static && e.sources.len() == sp.files.len() => e.sources.iter().map(|s| s.label()).collect(),
        (None, Some(sp)) => sp.files.iter().map(|f| f.path.display().to_string()).collect(),
        (None, None) => e.sources.iter().map(|s| s.label()).collect(),
    };
    let labels: Vec<String> = labels.iter().map(|l| crate::kit::os_words::shown_source_here(l)).collect();
    match (part, labels.as_slice()) {
        (Some(p), all) => all.get(p).cloned().unwrap_or_default(),
        (None, [one]) => one.clone(),
        (None, []) => String::new(),
        (None, all) => format!("{} files in {}", all.len(), super::left_dock::common_dir(all.iter().map(std::path::Path::new))),
    }
}

/// The box of one name in the breadcrumb: it gives way when room is short, and is never wider than [`CRUMB_MAX_W`].
fn name_box() -> View {
    view().flex_shrink(1.0).min_w(px(0.0)).max_w(px(CRUMB_MAX_W))
}

/// A part of the breadcrumb that is plain text: cut when room is short, the whole of it in the tooltip.
fn crumb(text: Text, tip: impl Fn() -> String + 'static, id: &str) -> View {
    name_box()
        .px_1p5()
        .test_id(id)
        .tooltip(tip_wrapped(move || SharedString::from(tip())))
        .child(text.min_w(px(0.0)).truncate().text_sm())
}

/// The text of a page's name, or of the Log Space's before a file's.
fn quiet(name: impl Fn() -> String + 'static) -> Text {
    ui(move || SharedString::from(name())).text_color(theme().fg_2())
}

fn slash() -> View {
    view().flex_none().child(ui("/").text_color(theme().ghost()))
}

/// The Project, as plain text: a press does nothing.
fn project_crumb(project: Memo<Option<String>>) -> View {
    let name = move || project.get().unwrap_or_default();
    crumb(ui(move || SharedString::from(name())).font_weight(FontWeight::SEMIBOLD), name, "project").label("Project")
}

/// Opens the menu of `t` under the name (not at the pointer: the keyboard has none).
fn open_menu(w: Ws, t: Target, c: Crumbs) {
    w.root.run(|| {
        spawn(async move {
            let Some(m) = c.button.measure().await else { return };
            c.open.set(true);
            crate::shell::space_menu::popup_actions_at(w, t, point(m.page.x, m.page.y + m.frame.size.height)).await;
            c.open.set(false);
        })
    });
}

/// The name as a button with ▾: a press or a right click opens the menu of `t`.
/// The name gives way when room is short; the ▾ is never cut.
fn name_button(w: Ws, t: Target, name: Memo<String>, c: Crumbs) -> View {
    let Crumbs { path, open, button, focus, .. } = c;
    let tip = move || match path.get() {
        p if p.is_empty() => name.get(),
        p => format!("{}\n{p}", name.get()),
    };
    btn(move || SharedString::from(name.get()), "title-space")
        .appearance(crate::kit::Appearance::Subtle)
        .size(BtnSize::Medium)
        .icon(Lucide::ChevronDown)
        .icon_position(IconPosition::After)
        .icon_size(size::ICON_SM)
        .cut()
        .min_w(size::BTN * 2.0)
        .popup(move || open.get())
        .focus_ref(&focus)
        .name(move || SharedString::from(format!("{}, Log Space actions", name.get())))
        .on_press(move || open_menu(w, t, c))
        .element_ref(&button)
        .on_context_menu(move |_: &ContextMenuEvent| open_menu(w, t, c))
        .tooltip(tip_wrapped(move || SharedString::from(tip())))
}

/// `name`, or while `t` is renamed from here the field of its new name in its place, as wide as a name gets.
/// The button takes the keyboard focus back after.
fn or_field(w: Ws, t: Target, focus: ElementRef, name: impl Fn() -> View + 'static) -> impl IntoElement {
    let renamed = computed(move || ask::renamed_here(w, t, Place::Title));
    ask::focus_after_rename(w, t, Place::Title, focus);
    dynamic(move || {
        if !renamed.get() {
            return name();
        }
        let me = element_ref();
        // Text is selected with the pointer here: no window drag.
        name_box().w(px(CRUMB_MAX_W)).window_drag(false).element_ref(&me).child(ask::rename_field(w, ASKS, t, Place::Title, me))
    })
}

/// The breadcrumb of what `shown` names. Made again only when another tab shows.
fn crumbs(w: Ws, shown: Shown, c: Crumbs) -> View {
    let Crumbs { project, space, file, .. } = c;
    let row = view().flex_shrink(1.0).min_w(px(0.0)).flex_row().items_center().gap_1();
    let has_project = move || project.with(|p| p.is_some());
    match shown {
        // A page is named alone.
        Shown::Page(p) => {
            let name = move || super::tab_bar::page_name(w, &p);
            row.child(crumb(quiet(name.clone()), name, "title-page"))
        }
        Shown::Nothing => row.child(when(has_project, move || project_crumb(project))),
        Shown::Log(id, part) => {
            let row = row.child(when(has_project, move || view().flex_shrink(1.0).min_w(px(0.0)).flex_row().items_center().gap_1().child(project_crumb(project)).child(slash())));
            let name = move || space.get();
            // Wraps the name's part, which a test finds as `space`.
            let slot = || name_box().flex_row().test_id("space");
            match part {
                None => row.child(
                    slot()
                        .child(or_field(w, Target::Space(id), c.focus, move || name_button(w, Target::Space(id), space, c)))
                        .child(ask::every_file_at(w, ASKS, id, Place::Title, c.button)),
                ),
                Some(i) => row
                    // A Log Space of one file: its menu renames the Log Space.
                    .child(or_field(w, Target::Space(id), c.focus, move || crumb(quiet(name), name, "space")))
                    .child(slash())
                    .child(name_box().flex_row().test_id("title-file").child(or_field(w, Target::File(id, i), c.focus, move || name_button(w, Target::File(id, i), file, c)))),
            }
        }
    }
}

pub fn title(w: Ws) -> TitleBarElement {
    let shown = computed(move || {
        if let Some(p) = w.page.get() {
            return Shown::Page(p);
        }
        // The tab, not the file: an Agent Tab's Log Space is named before it is read.
        let at = crate::spaces::show::shown_tab_tracked(w);
        at.and_then(|i| w.tabs.with(|v| v.get(i).map(|t| Shown::Log(t.space, t.part)))).unwrap_or(Shown::Nothing)
    });
    let project = computed(move || {
        // The build, not the file: the first file is the same while a Live batch adds rows
        // (`project_name` asks the disk).
        w.build.get();
        // The tab too: between two Log Spaces not read, the build stays empty.
        let at = shown.get();
        let read = w.file.with_untracked(|f| f.as_ref().and_then(|f| f.space.files.first().map(|x| x.path.clone())));
        // Not read yet: its first source, when that is a file on this computer.
        let first = read.or_else(|| match at {
            Shown::Log(id, part) => w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).and_then(|e| e.sources.get(part.unwrap_or(0)).and_then(SourceSpec::local_path))),
            _ => None,
        });
        let cwd = if at == Shown::Nothing { std::env::current_dir().ok() } else { None };
        project_name(first.as_deref(), cwd.as_deref())
    });
    // Names from the Log Spaces, so a rename shows at once.
    let space = computed(move || match shown.get() {
        Shown::Log(id, _) => w.spaces.with(|v| v.iter().find(|e| e.id == id).map(|e| e.name.clone()).unwrap_or_default()),
        _ => String::new(),
    });
    let file = computed(move || match shown.get() {
        Shown::Log(id, Some(i)) => w.spaces.with(|v| v.iter().find(|e| e.id == id).map(|e| super::tab_bar::file_name(e, i)).unwrap_or_default()),
        _ => String::new(),
    });
    let path = computed(move || {
        // Not on every Live batch: the files are the same while only rows are added.
        w.build.get();
        let Shown::Log(id, part) = shown.get() else { return String::new() };
        let live = w.live.info().with_untracked(|m| m.get(&id).map(|i| i.files.iter().map(|f| f.label.clone()).collect::<Vec<_>>()));
        w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| source_path(e, live, part)).unwrap_or_default())
    });
    // Kept here, not with the crumbs: a menu item can change the tab while its menu is up.
    let c = Crumbs { project, space, file, path, open: signal(false), button: element_ref(), focus: element_ref() };
    // `nsh_base::TitleBar` owns the room for the system's window controls (macOS traffic lights, also
    // when they come into full screen; Windows caption buttons; GNOME buttons), the minimum height of the
    // system's title bar area and the window drag. The look (height, ground, line) is ours; our own
    // padding sits on the inner row and adds to the controls' room.
    let width = BarWidth::new(computed(|| false));
    title_bar()
        .h(px(size::text_h(size::TITLE_BAR_H)))
        .bg(theme().muted)
        .border_b(px(1.0))
        .border_color(theme().border)
        .test_id("titlebar")
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .flex_row()
                .items_center()
                .gap_1()
                .pl(px(sp::XL))
                .pr(px(sp::MD))
                // Empty parts of the row drag the window too (the bar's own drag sits under this row).
                .window_drag(true)
                .on_layout(move |b: &Bounds<Points>| width.measured(b.size.width.0))
            .child(dynamic(move || crumbs(w, shown.get(), c)))
            .child(spacer())
            .child(crate::devices::title_item(w, width))
            .child(
                btn(Some(w.palette.shortcut(log_core::keymap::Command::CommandPalette)).filter(|s| !s.is_empty()).unwrap_or_else(|| "Commands".into()), "palette-button")
                    .appearance(crate::kit::Appearance::Subtle)
                    .size(BtnSize::Medium)
                    .icon(Lucide::TextSearch)
                    .name("Command Palette")
                    .tip("Command Palette")
                    .on_press(move || crate::palette::open(w)),
            )
            .child(
                ibtn(Lucide::Settings, "Settings", "settings")
                    .size(BtnSize::Medium)
                    .checked(move || w.page.with(|p| p == &Some(Page::Settings)))
                    .command(w.palette.keymap(), log_core::keymap::Command::OpenSettings)
                    .on_press(move || crate::ws::show_page(w, Page::Settings)),
            )
        )
}

#[cfg(test)]
mod tests {
    use super::project_name;
    use std::path::{Path, PathBuf};

    /// A fresh folder in the temp dir: `<tag>/proj/.logviewer`, `<tag>/proj/logs`,
    /// `<tag>/loose/logs` and `<tag>/System32`.
    fn tree(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("log_nsh_title_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["proj/.logviewer", "proj/logs/deep", "loose/logs", "System32"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        root
    }

    #[test]
    fn a_file_under_logviewer_names_its_project() {
        let r = tree("under");
        assert_eq!(project_name(Some(&r.join("proj/logs/deep/app.log")), None), Some("proj".into()));
        // The cwd does not matter once there is a file.
        assert_eq!(project_name(Some(&r.join("proj/logs/app.log")), Some(&r.join("System32"))), Some("proj".into()));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn a_file_with_no_logviewer_has_no_project() {
        let r = tree("loose");
        assert_eq!(project_name(Some(&r.join("loose/logs/app.log")), None), None);
        // Not the launch folder, even when that one is a Project.
        assert_eq!(project_name(Some(&r.join("loose/logs/app.log")), Some(&r.join("proj"))), None);
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn no_file_and_a_cwd_in_a_project_names_that_project() {
        let r = tree("cwd_in");
        assert_eq!(project_name(None, Some(&r.join("proj"))), Some("proj".into()));
        assert_eq!(project_name(None, Some(&r.join("proj/logs/deep"))), Some("proj".into()));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn no_file_and_a_launcher_cwd_has_no_project() {
        let r = tree("cwd_out");
        // Started from the Start menu / Explorer / a .desktop launcher.
        assert_eq!(project_name(None, Some(&r.join("System32"))), None);
        assert_eq!(project_name(None, Some(&r.join("loose/logs"))), None);
        // Started from Finder / Dock: the cwd is the root.
        assert_eq!(project_name(None, Some(Path::new("/"))), None);
        assert_eq!(project_name(None, None), None);
        let _ = std::fs::remove_dir_all(&r);
    }
}
