//! Device Files: the path field and its suggestions.

use crate::devices::files::HINT_H;
use crate::devices::files::filter_field;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device;
use nsh_base::theme;
use nsh_core::element::input;
use nsh_core::element::overlay;
use nsh_core::keymap::When;
use nsh_core::overlay::Align;
use nsh_core::overlay::Placement;
use nsh_icon_lucide::Lucide;
use super::PATH_BLUR_WAIT_MS;
use super::PATH_FOCUS_WAIT_MS;
use super::PATH_PAD;
use super::PICK_ABORT_MS;
use super::SUGGEST_MAX;
use super::SUGGEST_W;
use super::SUGGEST_WAIT_MS;
use super::super::files_view;
use super::super::xfer;
use super::tool;

/// The last part of a path (`app.log`, `old/`).
pub(super) fn short(p: &str) -> String {
    let name = p.trim_end_matches('/').rsplit('/').next().unwrap_or(p);
    if p.ends_with('/') { format!("{name}/") } else { name.to_string() }
}

thread_local! {
    /// Whether each Device's path is being edited: ⌘L sets it.
    pub(super) static PATH_EDIT: std::cell::RefCell<std::collections::HashMap<String, Signal<bool>>> = Default::default();
}

/// ⌘L: the path becomes a field, the whole path selected.
pub(super) fn edit_path(name: &str) {
    if let Some(s) = PATH_EDIT.with(|m| m.borrow().get(name).copied()) {
        s.set(true);
    }
}

/// The folders a path being typed can go on with: those of its folder whose
/// name starts with what follows the last `/`, any case. A hidden folder is
/// suggested when hidden files show, or once a dot is typed.
pub(super) fn suggestions(typed: &str, folders: &[String], show_hidden: bool) -> Vec<String> {
    let dir = device::dir_of(typed);
    let part = typed[dir.len().min(typed.len())..].to_lowercase();
    let hidden_ok = show_hidden || part.starts_with('.');
    folders.iter().filter(|f| (hidden_ok || !files_view::is_hidden(f)) && f.to_lowercase().starts_with(&part) && f.to_lowercase() != part).take(SUGGEST_MAX).cloned().collect()
}

/// The path: a field where a folder goes there on Enter, a file selects it,
/// a glob picks what it matches (at once, in this folder); ⌘L focuses it.
/// Back, Forward, Up and Home before it.
pub(super) fn path_row(w: Ws, name: &str) -> View {
    let devs = w.dev;
    let n = name.to_string();
    let editing = signal(false);
    PATH_EDIT.with(|m| m.borrow_mut().insert(n.clone(), editing));
    let path_sig = signal(devs.rt_with(&n, |rt| rt.path.clone()));
    let n2 = n.clone();
    // Files moves by itself (a folder clicked, the Shell's folder): the field follows.
    let follow_path = computed(move || devs.rt_with(&n2, |rt| rt.path.clone()));
    effect(move || {
        let p = follow_path.get();
        if path_sig.get_untracked() != p && !editing.get_untracked() {
            path_sig.set(p);
        }
    });
    // The folders of another folder being typed, listed once it stops for a moment.
    let other: Signal<Option<(String, Vec<String>)>> = signal(None);
    let seq = signal(0u64);
    // A suggestion is being pressed: the focus left the field for it, and the field stays until the press is done.
    let picking = signal(false);
    let (n3, n5) = (n.clone(), n.clone());
    let nav = computed(move || devs.rt_with(&n5, |rt| (rt.dir.clone(), !rt.back.is_empty(), !rt.fwd.is_empty())));
    let nh = n.clone();
    let typed = {
        let n = n.clone();
        move |s: &str| {
            path_sig.set(s.to_string());
            let cur = devs.rt_with(&n, |rt| rt.dir.clone());
            let dir = device::dir_of(s);
            if dir == cur {
                // In this folder: a glob dims what it does not match at once.
                devs.update(&n, |rt| rt.path = s.to_string());
            } else if other.with_untracked(|o| o.as_ref().map(|o| o.0.as_str()) != Some(dir.as_str())) {
                let g = seq.get_untracked() + 1;
                seq.set(g);
                let n = n.clone();
                set_timeout(std::time::Duration::from_millis(SUGGEST_WAIT_MS), move || {
                    if seq.get_untracked() != g {
                        return;
                    }
                    let Some(d) = devs.get(&n) else { return };
                    w.root.run(|| {
                        spawn(async move {
                            let d2 = dir.clone();
                            if let Ok(Ok(v)) = blocking(move || device::remote().list(&d, &d2)).await {
                                other.set(Some((dir, v.into_iter().filter(|e| e.is_dir).map(|e| e.name).collect())));
                            }
                        })
                    });
                });
            }
        }
    };
    // The path is only an input: it follows where Files is, and nothing moves when it is clicked or left.
    let anchor = element_ref();
    // What the field shows: the path; while it is not edited and too long for the field, its end.
    let box_w = signal(0.0f32);
    let display = signal(String::new());
    effect(move || {
        let full = path_sig.get();
        let shown = if editing.get() {
            full
        } else {
            let char_w = font::MONO_CHAR_W;
            let room = box_w.get() - 2.0 * PATH_PAD - 2.0;
            let cap = if room > 0.0 { (room / char_w).floor() as usize } else { 0 };
            files_view::tail_fit(&full, cap.saturating_sub(1))
        };
        if display.get_untracked() != shown {
            display.set(shown);
        }
    });
    // What the path was when the edit began: Esc puts it back.
    let before = signal(String::new());
    let shown = computed({
        let n = n.clone();
        move || {
            if !editing.get() {
                return Vec::new();
            }
            let s = path_sig.get();
            let dir = device::dir_of(&s);
            let folders: Vec<String> = devs.rt_with(&n, |rt| {
                if rt.dir == dir {
                    match &rt.entries {
                        Some(Ok(v)) => v.iter().filter(|e| e.is_dir).map(|e| e.name.clone()).collect(),
                        _ => Vec::new(),
                    }
                } else {
                    other.with(|o| o.as_ref().filter(|o| o.0 == dir).map(|o| o.1.clone()).unwrap_or_default())
                }
            });
            suggestions(&s, &folders, devs.fview.get().hidden)
        }
    });
    let complete = {
        let typed = typed.clone();
        let anchor = anchor.clone();
        move |pick: &str| {
            let s = path_sig.get_untracked();
            typed(&format!("{}{pick}/", device::dir_of(&s)));
            // A press on a suggestion took the focus: the field has it back, the caret at the end, to go on typing.
            picking.set(false);
            anchor.focus();
            // Once the new text is in the field: a caret set before it would stay where the old text ended, and the
            // field would not scroll to it.
            let anchor = anchor.clone();
            set_timeout(std::time::Duration::from_millis(PATH_FOCUS_WAIT_MS), move || {
                let end = path_sig.get_untracked().encode_utf16().count() as u32;
                anchor.focus();
                anchor.set_selection(end, end);
                anchor.scroll_to_end(false);
            });
        }
    };
    // An edit begins (a click, ⌘L, Tab onto the field): the path is remembered, the field focused, the whole path selected.
    effect({
        let n = n.clone();
        let anchor = anchor.clone();
        move || {
            if editing.get() {
                // Untracked: the path typed after this must not be taken for the one before.
                before.set(untracked(|| devs.rt_with(&n, |rt| rt.path.clone())));
                picking.set(false);
                let anchor = anchor.clone();
                set_timeout(std::time::Duration::from_millis(PATH_FOCUS_WAIT_MS), move || {
                    anchor.focus();
                    anchor.select_all();
                });
            }
        }
    });
    let field = {
        let (na, nb, nc, nd, ne) = (n.clone(), n.clone(), n.clone(), n.clone(), n.clone());
        let typed2 = typed.clone();
        let (anchor2, anchor3) = (anchor.clone(), anchor.clone());
        input()
            .element_ref(&anchor)
            .w_full()
            .h(px(size::ROW_H))
            .px(px(PATH_PAD))
            .rounded_md()
            .border_1()
            .border_color(theme().primary_border())
            .bg(theme().background)
            .font_family(crate::kit::mono_family())
            .text_xs()
            .placeholder("/var/log/…")
            .label("Type a folder and press Enter to go there, a file to select it, or a glob such as /var/log/api/*.log. Tab completes a folder, Esc goes back.")
            .value(display)
            .select_text_on_focus(true)
            .on_focus(move || {
                crate::devices::set_list_focus(devs, &na, false);
                crate::devices::set_path_focus(&na, true);
                editing.set(true);
            })
            .on_blur(move || {
                crate::devices::set_path_focus(&nb, false);
                // Later, and not while a suggestion is pressed: its press would find it gone.
                let nb = nb.clone();
                set_timeout(std::time::Duration::from_millis(PATH_BLUR_WAIT_MS), move || {
                    if !picking.get_untracked() && !crate::devices::path_focus(&nb) && editing.get_untracked() {
                        // Left without Enter: the path goes back to where Files is.
                        let b = before.get_untracked();
                        devs.update(&nb, |rt| rt.path = b.clone());
                        path_sig.set(b);
                        editing.set(false);
                    }
                });
            })
            .on_change(move |s: &str| {
                // Only edits made while the field has focus count: the
                // Terminal's hidden input can report stray edits to it.
                if crate::devices::path_focus(&nc) {
                    typed2(s);
                }
            })
            .on_key_press(move |k: &str| {
                if k.eq_ignore_ascii_case("escape") {
                    let b = before.get_untracked();
                    devs.update(&nd, |rt| rt.path = b.clone());
                    path_sig.set(b);
                    editing.set(false);
                    anchor2.blur();
                }
            })
            .on_submit(move |s: &str| {
                editing.set(false);
                anchor3.blur();
                crate::devices::list(w, &ne, s);
            })
            .test_id("dev-path")
    };
    let np = n.clone();
    let path_box = view()
        .flex_1()
        .min_w(px(0.0))
        .h(px(size::ROW_H))
        .relative()
        .on_layout(move |b: &Bounds<Points>| box_w.set(b.size.width.0))
        // Tab takes the first folder suggested, while the path is edited.
        .child(when(move || editing.get(), {
            let complete = complete.clone();
            move || {
                let complete = complete.clone();
                on_key_with("tab", KeyOptions { when: When::Always, ..KeyOptions::default() }, move |_| {
                    if let Some(first) = shown.get_untracked().first() {
                        complete(first);
                    }
                });
                view()
            }
        }))
        .child(field)
        .child(dynamic(move || {
            let v = shown.get();
            if v.is_empty() {
                return view();
            }
            let complete = complete.clone();
            let np = np.clone();
            view().child(
                overlay().anchor(&anchor).placement(Placement::Bottom).align(Align::Start).offset(Points(sp::XXS)).child(
                    view()
                        .min_w(px(SUGGEST_W))
                        .py_1()
                        .rounded_lg()
                        .border_1()
                        .border_color(theme().border)
                        .bg(theme().background)
                        .test_id("dev-path-suggest")
                        .children(v.into_iter().enumerate().map(move |(i, f)| {
                            let complete = complete.clone();
                            let f2 = f.clone();
                            let np = np.clone();
                            row_btn()
                                .h(px(size::ROW_H))
                                .gap_1p5()
                                .px_2p5()
                                .focusable(false)
                                .test_id(&format!("dev-suggest-{f}"))
                                .on_press_down(move || {
                                    picking.set(true);
                                    // A press let go elsewhere picks nothing: the field is then left.
                                    let np = np.clone();
                                    set_timeout(std::time::Duration::from_millis(PICK_ABORT_MS), move || {
                                        if picking.get_untracked() && !crate::devices::path_focus(&np) {
                                            picking.set(false);
                                            editing.set(false);
                                        }
                                    });
                                })
                                .on_press(move || complete(&f2))
                                .child(icon(Lucide::Folder, size::ICON_SM).text_color(theme().muted_foreground))
                                .child(mono(format!("{f}/")).flex_1().text_xs().text_color(theme().foreground))
                                .child(mono(if i == 0 { "Tab" } else { "" }).text_xs().text_color(theme().faint()))
                        })),
                ),
            )
        }));
    let (nb, nf) = (n.clone(), n.clone());
    view()
        .flex_none()
        .px_2()
        .pt_1p5()
        .pb_1()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(dynamic(move || {
                    let (_, back, fwd) = nav.get();
                    let (nb, nf) = (nb.clone(), nf.clone());
                    let (kb, kf) = if apple_keys() { ("mod+[", "mod+]") } else { ("alt+left", "alt+right") };
                    view()
                        .flex_row()
                        .gap_0p5()
                        .child(tool(Lucide::ArrowLeft, format!("Back  {}", crate::kit::key_label(kb)), "dev-back", back, false, move || crate::devices::go_back(w, &nb)))
                        .child(tool(Lucide::ArrowRight, format!("Forward  {}", crate::kit::key_label(kf)), "dev-forward", fwd, false, move || crate::devices::go_forward(w, &nf)))
                }))
                // Kept at `/`, disabled: the path field does not move (ticket 23, row 8).
                .child(dynamic(move || {
                    let n = n3.clone();
                    let up = nav.get().0 != "/";
                    tool(Lucide::ArrowUp, if up { "Up one folder".to_string() } else { "At the top folder".to_string() }, "dev-up", up, false, move || crate::devices::go_up(w, &n))
                }))
                .child(tool(Lucide::House, "Home folder".to_string(), "dev-home", true, false, move || crate::devices::go_home(w, &nh)))
                .child(path_box)
                // The Filter opens in this row, where its button was (as Explorer's search box
                // beside the path): the list below does not move.
                .child(dynamic({
                    let n = n.clone();
                    let n2 = n.clone();
                    let filtering = computed(move || devs.rt_with(&n2, |rt| rt.filter.is_some()));
                    move || {
                        let n = n.clone();
                        if filtering.get() {
                            return untracked(|| filter_field(w, &n));
                        }
                        tool(Lucide::Search, format!("Filter names  {}", crate::kit::key_label("mod+f")), "dev-files-filter-toggle", true, false, move || {
                            devs.update(&n, |rt| rt.filter = Some(String::new()))
                        })
                    }
                })),
        )
        // One line, always there and always as high: what runs (Deleting…, a
        // folder waited on), else what the field does or what a glob does while
        // one is typed. Nothing comes or goes above the list, so it never moves
        // (ticket 23, row 9).
        .child({
            let nd = n.clone();
            let status = computed(move || devs.rt_with(&nd, |rt| (rt.deleting, rt.waiting_logs.clone())));
            let nn = n.clone();
            view().flex_none().h(px(HINT_H)).flex_row().items_center().child(dynamic(move || {
                let line = |s: String| ui(s).flex_1().min_w(px(0.0)).truncate().text_xs();
                let (deleting, waiting) = status.get();
                if let Some((done, of)) = deleting {
                    let n = nn.clone();
                    return view()
                        .flex_1()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .test_id("dev-deleting")
                        .child(line(format!("Deleting… {done}/{of}")).text_color(theme().destructive))
                        .child(text_btn("Stop", "dev-delete-stop", move || xfer::stop_delete(&n)));
                }
                if let Some(dir) = waiting.first().cloned() {
                    let n = nn.clone();
                    let more = if waiting.len() > 1 { format!(" and {} more", waiting.len() - 1) } else { String::new() };
                    return view()
                        .flex_1()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .test_id("dev-waiting-logs")
                        .label(format!("Follows them once a .log file is in {dir}"))
                        .child(line(format!("Waiting for *.log in {dir}…{more}")).text_color(theme().fg_2()))
                        .child(text_btn("Cancel", "dev-waiting-cancel", move || crate::devices::stop_waiting_logs(w, &n, &dir)));
                }
                let hint = |s: &str, id: &str| view().flex_1().min_w(px(0.0)).test_id(id).child(line(s.to_string()).text_color(theme().hint()));
                if device::is_glob(&path_sig.get()) {
                    hint("A glob: every file of the folder it matches is picked.", "dev-glob-hint")
                } else if editing.get() {
                    hint("Enter goes there; Tab completes a folder; Esc goes back.", "dev-path-hint")
                } else {
                    hint("A folder lists it, a file selects it, a glob picks what it matches.", "dev-path-hint")
                }
            }))
        })
}
