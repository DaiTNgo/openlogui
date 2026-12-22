//! Device Files: the toolbar, bug report strip and Install APK.

use crate::devices::files::is_adb;
use crate::devices::files::is_ssh;
use crate::devices::files::short;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use std::path::PathBuf;
use super::super::Rt;
use super::super::picked;
use super::tool;
use super::tool_text;

/// The icon-only toolbar: Upload, Download, New folder, New file, Delete;
/// then Open in Shell, Follow the Shell's folder, Refresh.
pub(super) fn toolbar(w: Ws, name: &str, files: Memo<Rt>) -> impl IntoElement {
    let devs = w.dev;
    let n = name.to_string();
    dynamic(move || {
        let rt = files.get();
        let picks = picked(&rt);
        let names: Vec<String> = picks.iter().map(|p| short(p)).collect();
        let (a, b, c, d, e) = (n.clone(), n.clone(), n.clone(), n.clone(), n.clone());
        let dir = rt.dir.clone();
        let (picks2, dir2) = (picks.clone(), dir.clone());
        let ssh = is_ssh(devs, &n);
        let adb = is_adb(devs, &n);
        let nin = n.clone();
        view()
            .h(px(size::TITLE_BAR_H))
            .flex_none()
            .flex_row()
            .items_center()
            .gap_0p5()
            .px_2()
            .border_b(px(1.0))
            .border_color(theme().cell_line())
            .child(tool_text(Lucide::Upload, "Upload", format!("Upload files or folders from this computer to {dir} — or drop them on the list"), "dev-upload", true, move || {
                let n = a.clone();
                w.root.run(|| {
                    spawn(async move {
                        let dialog = nsh_core::file_dialog::OpenDialog::files_and_folders().multiple(true).title("Upload to the Device").button_label("Upload");
                        if let Ok(Some(paths)) = nsh_core::element::pick_paths(dialog).await {
                            crate::devices::upload(w, &n, paths);
                        }
                    })
                });
            }))
            .child(tool_text(
                Lucide::Download,
                "Download",
                if names.is_empty() { "Select files or folders to download them".to_string() } else { format!("Download {} to the Download folder", names.join(", ")) },
                "dev-download",
                !picks.is_empty(),
                move || crate::devices::download(w, &b, picks.clone()),
            ))
            .child(tool(Lucide::FolderPlus, "New folder".to_string(), "dev-mkdir", true, false, {
                let n = n.clone();
                move || crate::devices::start_new(w, &n, true)
            }))
            // `adb` has no way to make an empty file (Files makes folders, as it deletes).
            .child(if adb {
                view()
            } else {
                tool(Lucide::FilePlus, "New file".to_string(), "dev-newfile", true, false, {
                    let n = n.clone();
                    move || crate::devices::start_new(w, &n, false)
                })
            })
            .child(tool(
                Lucide::Trash,
                if names.is_empty() { "Select files or folders to delete them".to_string() } else { format!("Delete {} selected — asks first", names.len()) },
                "dev-delete",
                !picks2.is_empty(),
                false,
                move || crate::devices::ask_delete(w, &e, picks2.clone()),
            ))
            // Install APK…: an ADB Device's, and no other Connection Type's.
            .child(if adb {
                tool(Lucide::Package, format!("Install APK… on {nin}: pick one or more .apk files; each is a Transfer"), "dev-install", true, false, move || install_apks(w, &nin))
            } else {
                view()
            })
            // Take bug report: an ADB Device's, with its percentage and Cancel while the phone makes it.
            .child(if adb { bug_report_tool(w, &n, rt.bug.clone()) } else { view() })
            // Switch to Wi-Fi: only while the phone is connected over USB (it is also in Settings).
            .child(if adb && crate::devices::settings::connected_over_usb(w, &n) {
                let nw = n.clone();
                tool_text(Lucide::Wifi, "Switch to Wi-Fi", "Switch to Wi-Fi: puts the phone on TCP port 5555 and moves this Device to its Wi-Fi address, so you can unplug it. The channel is not encrypted; Pair with code or QR code (Settings) is the encrypted way on Android 11 and newer".to_string(), "dev-wifi", true, move || switch_to_wifi(w, &nw))
            } else {
                view()
            })
            .child(spacer())
            .child(if ssh {
                tool(Lucide::FolderInput, format!("Open in Shell: types cd {dir2} into the Shell, as if you typed it"), "dev-cd-here", true, false, {
                    let n = n.clone();
                    move || crate::devices::cd_shell(w, &n, &dir2)
                })
            } else {
                view()
            })
            // Over ADB Files does not follow the Shell's folder (the shell's folder is not asked of the phone).
            .child(if adb {
                view()
            } else {
                tool(
                    Lucide::FolderSync,
                    if rt.follow_cwd { "Files follows the Shell’s folder — click to stop".to_string() } else { "Make Files follow the Shell’s folder".to_string() },
                    "dev-follow-cwd",
                    true,
                    rt.follow_cwd,
                    move || {
                        devs.update(&c, |rt| rt.follow_cwd = !rt.follow_cwd);
                        crate::devices::sync_cwd(w, &c, true);
                    },
                )
            })
            .child({
                let shown = devs.fview.get().hidden;
                tool(
                    Lucide::FileMinus,
                    if shown { "Hidden files show — click to hide them".to_string() } else { "Show hidden files (names starting with a dot)".to_string() },
                    "dev-hidden",
                    true,
                    shown,
                    move || {
                        let mut v = devs.fview.get_untracked();
                        v.hidden = !v.hidden;
                        devs.fview.set(v);
                        v.save();
                    },
                )
            })
            .child(tool(Lucide::RefreshCw, format!("Refresh  {}", crate::kit::key_label(if apple_keys() { "mod+r" } else { "f5" })), "dev-refresh", true, false, move || crate::devices::refresh(w, &d)))
    })
}

/// Take bug report: an icon in the toolbar, greyed with its reason while one runs.
pub(super) fn bug_report_tool(w: Ws, name: &str, bug: Option<crate::devices::bugreport::Bug>) -> View {
    let running = bug.is_some();
    let tip = if running { crate::devices::bugreport::BUSY.to_string() } else { format!("Take bug report on {name}: the phone makes a zip, which comes down as a Transfer and opens as an Archive") };
    let n = name.to_string();
    tool(Lucide::Bug, tip, "dev-bugreport", !running, false, move || crate::devices::bugreport::take(w, &n))
}

/// Under the toolbar while a bug report is taken: "Taking bug report… 42%" and Cancel
/// (once the zip comes down, the Transfer's own Cancel is the one).
pub(super) fn bug_strip(w: Ws, name: &str, files: Memo<Rt>) -> impl IntoElement {
    let n = name.to_string();
    dynamic(move || match files.get().bug {
        None => view(),
        Some(bug) => {
            let n = n.clone();
            let cancel = (!bug.pulling).then(|| {
                row_btn()
                    .h(px(size::BTN_SM))
                    .px_2()
                    .rounded_md()
                    .bg(soft_ground(false))
                    .label("Cancel the bug report: nothing is downloaded")
                    .test_id("dev-bugreport-cancel")
                    .on_press(move || crate::devices::bugreport::cancel(w, &n))
                    .child(ui("Cancel").text_xs().text_color(theme().fg_2()))
            });
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .test_id("dev-bugreport-status")
                .child(ui(crate::devices::bugreport::words(&Some(bug))).flex_1().text_xs().text_color(theme().fg_2()))
                .children(cancel)
        }
    })
}

/// Install APK…: picks one or more `.apk` files on this computer; each is a Transfer "Install <name>".
/// The tab's Switch to Wi-Fi: as Settings' (`settings::run_switch`), and saved at once, since the
/// tab has no form: the Device keeps the serial and is reached at the Wi-Fi address from now on.
pub(super) fn switch_to_wifi(w: Ws, name: &str) {
    // Each step, then the result, as a toast.
    let note = signal(crate::devices::browser::Note::None);
    let n = name.to_string();
    crate::devices::settings::run_switch(w, name, note, true, move |sw| {
        let Some(mut d) = w.dev.get(&n) else { return };
        d.adb_serial = sw.serial;
        d.host = sw.host;
        d.port = sw.port;
        d.adb_any = None;
        if let Err(e) = crate::devices::cmds::save_device(w, &n, &d, false) {
            w.say(format!("Could not save {n} on Wi-Fi: {e}"));
        }
    });
}

pub(super) fn install_apks(w: Ws, name: &str) {
    let n = name.to_string();
    w.root.run(|| {
        spawn(async move {
            // A test answers for the native dialog: `LOG_NSH_APK_PICK` names a file that lists the paths, one a line.
            #[cfg(any(test, feature = "testing"))]
            {
                if let Some(paths) = test_picked_apks() {
                    crate::devices::install(w, &n, paths);
                    return;
                }
            }
            let dialog = nsh_core::file_dialog::OpenDialog::files()
                .multiple(true)
                .title("Install APK")
                .button_label("Install")
                .filter(nsh_core::file_dialog::FileFilter::new("Android apps", ["apk"]));
            if let Ok(Some(paths)) = nsh_core::element::pick_paths(dialog).await {
                crate::devices::install(w, &n, paths);
            }
        })
    });
}

/// What a test picked for Install APK…: the paths listed in the file `LOG_NSH_APK_PICK` names (read when the icon is pressed).
#[cfg(any(test, feature = "testing"))]
pub(super) fn test_picked_apks() -> Option<Vec<PathBuf>> {
    let file = std::env::var_os("LOG_NSH_APK_PICK")?;
    let text = std::fs::read_to_string(file).ok()?;
    let paths: Vec<PathBuf> = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    (!paths.is_empty()).then_some(paths)
}
