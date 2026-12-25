//! The title bar (the system's is hidden; its window controls sit inside
//! it, the traffic lights on the left on macOS, the caption buttons on the
//! right on Windows).

use nsh_base::{theme, title_bar, TitleBarElement};
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;

/// The Project's name: the folder that holds `.logviewer/` at or above the
/// shown Log Space's first file, or, with no file, at or above `cwd` (the app
/// was started from a terminal inside a Project). Anything else shows the
/// app's name: a file's own folder or a launcher's working folder
/// (`C:\Windows\System32`, the install folder, `$HOME`, `/`) names no
/// Project (ticket nsh-platform-hardcodes 07).
pub fn project_name(first_file: Option<&std::path::Path>, cwd: Option<&std::path::Path>) -> String {
    use std::path::Path;
    let project_root = |d: &Path| d.ancestors().find(|a| a.join(".logviewer").is_dir()).and_then(|r| r.file_name()).map(|n| n.to_string_lossy().into_owned());
    let start = match first_file {
        Some(f) => f.parent(),
        None => cwd,
    };
    start.filter(|d| d.is_absolute()).and_then(project_root).unwrap_or_else(|| crate::APP_NAME.to_string())
}

/// The widest a breadcrumb part (the Project's or the Log Space's name) gets
/// before it is cut with an ellipsis, so a long name never runs under ⌘K
/// (ticket 16, row 7). One of a kind: no other part names a Project.
const CRUMB_MAX_W: f32 = 240.0;

pub fn title(w: Ws) -> TitleBarElement {
    let space_name = move || crate::spaces::show::space_name(w);
    let project = computed(move || {
        // The build, not the file: the first file is the same while a Live batch adds rows
        // (`project_name` asks the disk).
        w.build.get();
        let first = w.file.with_untracked(|f| f.as_ref().and_then(|f| f.space.files.first().map(|x| x.path.clone())));
        let cwd = if first.is_none() { std::env::current_dir().ok() } else { None };
        project_name(first.as_deref(), cwd.as_deref())
    });
    // `nsh_base::TitleBar` owns the room for the system's window controls (macOS traffic lights, also
    // when they come into full screen; Windows caption buttons; GNOME buttons), the minimum height of the
    // system's title bar area and the window drag. The look (height, ground, line) is ours; our own
    // padding sits on the inner row and adds to the controls' room.
    let width = BarWidth::new(computed(|| false));
    title_bar()
        .h(px(size::TITLE_BAR_H))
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
            .child(view().min_w(px(0.0)).px_2().py_1().rounded_md().hover_bg().label("Project").test_id("project").child(ui(move || SharedString::from(project.get())).min_w(px(0.0)).max_w(px(CRUMB_MAX_W)).truncate().text_sm().font_weight(FontWeight::SEMIBOLD)))
            // The shown Log Space, once there is one: the start page has none to name.
            .child(when(move || w.file.with(|f| f.is_some()), move || view().min_w(px(0.0)).flex_row().items_center().gap_1().child(ui("/").text_color(theme().ghost())).child(
                view()
                    .min_w(px(0.0))
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .hover_bg()
                    .child(ui(move || SharedString::from(space_name())).min_w(px(0.0)).max_w(px(CRUMB_MAX_W)).truncate().text_sm().text_color(theme().fg_2()).test_id("space"))
                    .child(ui(move || SharedString::from(if crate::live::shown(w).is_some() { "live" } else { "static" })).text_xs().text_color(theme().muted_foreground)),
            )))
            .child(spacer())
            .child(super::title_transfers::item(w, width))
            .child(
                btn(Some(w.palette.shortcut(log_core::keymap::Command::CommandPalette)).filter(|s| !s.is_empty()).unwrap_or_else(|| "Commands".into()), "palette-button")
                    .appearance(crate::kit::Appearance::Subtle)
                    .size(BtnSize::Medium)
                    .name("Command Palette")
                    .on_press(move || crate::palette::open(w)),
            )
            .child(
                ibtn(Lucide::Settings, "Settings", "settings")
                    .size(BtnSize::Medium)
                    .checked(move || w.page.with(|p| p == &Some(Page::Settings)))
                    .no_tip()
                    .on_press(move || crate::ws::show_page(w, Page::Settings)),
            )
        )
}

#[cfg(test)]
mod tests {
    use super::project_name;
    use crate::APP_NAME;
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
        assert_eq!(project_name(Some(&r.join("proj/logs/deep/app.log")), None), "proj");
        // The cwd does not matter once there is a file.
        assert_eq!(project_name(Some(&r.join("proj/logs/app.log")), Some(&r.join("System32"))), "proj");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn a_file_with_no_logviewer_shows_the_app_name() {
        let r = tree("loose");
        assert_eq!(project_name(Some(&r.join("loose/logs/app.log")), None), APP_NAME);
        // Not the launch folder, even when that one is a Project.
        assert_eq!(project_name(Some(&r.join("loose/logs/app.log")), Some(&r.join("proj"))), APP_NAME);
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn no_file_and_a_cwd_in_a_project_names_that_project() {
        let r = tree("cwd_in");
        assert_eq!(project_name(None, Some(&r.join("proj"))), "proj");
        assert_eq!(project_name(None, Some(&r.join("proj/logs/deep"))), "proj");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn no_file_and_a_launcher_cwd_shows_the_app_name() {
        let r = tree("cwd_out");
        // Started from the Start menu / Explorer / a .desktop launcher.
        assert_eq!(project_name(None, Some(&r.join("System32"))), APP_NAME);
        assert_eq!(project_name(None, Some(&r.join("loose/logs"))), APP_NAME);
        // Started from Finder / Dock: the cwd is the root.
        assert_eq!(project_name(None, Some(Path::new("/"))), APP_NAME);
        assert_eq!(project_name(None, None), APP_NAME);
        let _ = std::fs::remove_dir_all(&r);
    }
}
