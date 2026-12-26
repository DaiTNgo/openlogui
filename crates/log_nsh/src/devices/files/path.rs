//! Device Files: the path field, its suggestions and its Path History.

use crate::devices::files::filter_field;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device;
use nsh_base::theme;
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
use super::SUGGEST_ROWS;
use super::SUGGEST_W;
use super::SUGGEST_WAIT_MS;
use super::super::files_view;
use super::super::nav::open_typed;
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

/// One line under the path field.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Suggestion {
    /// A whole path of the Path History.
    Recent(String),
    /// A folder the typed path can go on with.
    Folder(String),
}

/// What the path field offers, one list for the pointer and the keys.
///
/// An empty field, or one just focused (`fresh`), lists the Path History, and the
/// folders only when there is none. A path being typed lists the history paths
/// that start with it, then the folders of its folder whose name starts with what
/// follows the last `/`. Both ignore case. A hidden folder is suggested when
/// hidden files show, or once a dot is typed.
pub(super) fn suggestions(typed: &str, fresh: bool, history: &[String], folders: &[String], show_hidden: bool) -> Vec<Suggestion> {
    let all = fresh || typed.is_empty();
    if all && !history.is_empty() {
        return history.iter().cloned().map(Suggestion::Recent).collect();
    }
    let lower = typed.to_lowercase();
    let recent = history.iter().filter(|p| p.as_str() != typed && p.to_lowercase().starts_with(&lower)).cloned().map(Suggestion::Recent);
    let dir = device::dir_of(typed);
    let part = typed[dir.len().min(typed.len())..].to_lowercase();
    let hidden_ok = show_hidden || part.starts_with('.');
    let folders = folders.iter().filter(|f| (hidden_ok || !files_view::is_hidden(f)) && f.to_lowercase().starts_with(&part) && f.to_lowercase() != part).take(SUGGEST_MAX).cloned().map(Suggestion::Folder);
    recent.chain(folders).collect()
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
    // The Device's Path History, read as an edit begins.
    let recent: Signal<Vec<String>> = signal(Vec::new());
    // The suggestion ↑↓ picked, and the one under the pointer (both show a history path's ×).
    let at: Signal<Option<usize>> = signal(None);
    let hover: Signal<Option<usize>> = signal(None);
    let scroller = element_ref();
    let (n3, n5) = (n.clone(), n.clone());
    let nav = computed(move || devs.rt_with(&n5, |rt| (rt.dir.clone(), !rt.back.is_empty(), !rt.fwd.is_empty())));
    let nh = n.clone();
    let typed = {
        let n = n.clone();
        move |s: &str| {
            at.set(None);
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
                            if let Ok(Ok(v)) = blocking(move || device::remote().need_files(&d)?.list(&d, &d2)).await {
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
    // How many characters fit: a memo, so a window drag's frames (the box's width moves) wake
    // `display` only when a character more or less fits.
    let cap = computed(move || {
        let room = box_w.get() - 2.0 * PATH_PAD - 2.0;
        if room > 0.0 { (room / font::mono_char_w()).floor() as usize } else { 0 }
    });
    let display = computed(move || {
        let full = path_sig.get();
        if editing.get() { full } else { files_view::tail_fit(&full, cap.get().saturating_sub(1)) }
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
            let fresh = s == before.get();
            recent.with(|h| suggestions(&s, fresh, h, &folders, devs.fview.get().hidden))
        }
    });
    // A press on a suggestion took the focus: the field has it back, the caret at the end, to go on typing.
    let refocus = {
        let anchor = anchor.clone();
        move || {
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
    let complete = {
        let typed = typed.clone();
        let refocus = refocus.clone();
        move |pick: &str| {
            let s = path_sig.get_untracked();
            typed(&format!("{}{pick}/", device::dir_of(&s)));
            refocus();
        }
    };
    // A history path taken: it is a whole path, so it is opened at once.
    let go = {
        let (n, anchor) = (n.clone(), anchor.clone());
        move |path: &str| {
            picking.set(false);
            path_sig.set(path.to_string());
            editing.set(false);
            anchor.blur();
            open_typed(w, &n, path);
        }
    };
    let forget = {
        let (n, refocus) = (n.clone(), refocus.clone());
        move |path: &str| {
            // A failure is in the log; the path stays in the list.
            let _ = device::Store::load().forget_path(&n, path);
            recent.set(device::Store::load().path_history(&n));
            let left = shown.get_untracked().len();
            at.set(at.get_untracked().filter(|_| left > 0).map(|i| i.min(left - 1)));
            hover.set(None);
            refocus();
        }
    };
    effect(move || {
        if !editing.get() {
            at.set(None);
            hover.set(None);
        }
    });
    // An edit begins (a click, ⌘L, Tab onto the field): the path is remembered, the field focused, the whole path selected.
    effect({
        let n = n.clone();
        let anchor = anchor.clone();
        move || {
            if editing.get() {
                // Untracked: the path typed after this must not be taken for the one before.
                before.set(untracked(|| devs.rt_with(&n, |rt| rt.path.clone())));
                picking.set(false);
                recent.set(device::Store::load().path_history(&n));
                let anchor = anchor.clone();
                // The field is there: this waits for the press that began the edit to be over, which moves the caret,
                // and for the whole path to be in the field.
                set_timeout(std::time::Duration::from_millis(PATH_FOCUS_WAIT_MS), move || {
                    anchor.focus();
                    // The focus selected the end that was shown of a long path; the whole of it came after.
                    // Not what was typed in the meantime.
                    let path = path_sig.get_untracked();
                    if path == before.get_untracked() {
                        anchor.set_selection(0, path.encode_utf16().count() as u32);
                    }
                });
            }
        }
    });
    let field = {
        let (na, nb, nc, nd, ne) = (n.clone(), n.clone(), n.clone(), n.clone(), n.clone());
        let typed2 = typed.clone();
        let (anchor2, anchor3) = (anchor.clone(), anchor.clone());
        field()
            .element_ref(&anchor)
            .w_full()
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
            .on_submit({
                let (complete, go) = (complete.clone(), go.clone());
                move |s: &str| {
                    // Enter takes the suggestion ↑↓ picked, else what is typed.
                    match at.get_untracked().and_then(|i| shown.get_untracked().get(i).cloned()) {
                        Some(Suggestion::Folder(f)) => complete(&f),
                        Some(Suggestion::Recent(p)) => go(&p),
                        None => {
                            editing.set(false);
                            anchor3.blur();
                            open_typed(w, &ne, s);
                        }
                    }
                }
            })
            .test_id("dev-path")
    };
    let np = n.clone();
    let path_box = view()
        .flex_1()
        .min_w(px(0.0))
        .h(px(size::text_h(size::ROW_H)))
        .relative()
        .on_layout(move |b: &Bounds<Points>| box_w.set(b.size.width.0))
        // Tab puts the picked suggestion (else the first) in the field, while the path is edited.
        .child(when(move || editing.get(), {
            let (typed, complete, refocus) = (typed.clone(), complete.clone(), refocus.clone());
            let scroller = scroller.clone();
            move || {
                let (typed, complete, refocus) = (typed.clone(), complete.clone(), refocus.clone());
                on_key_with("tab", KeyOptions { when: When::Always, ..KeyOptions::default() }, move |_| {
                    match shown.get_untracked().get(at.get_untracked().unwrap_or(0)).cloned() {
                        Some(Suggestion::Folder(f)) => complete(&f),
                        Some(Suggestion::Recent(p)) => {
                            typed(&p);
                            refocus();
                        }
                        None => {}
                    }
                });
                let scroller = scroller.clone();
                // ↑↓ move through the list, taking the keys from the field while there is one.
                view().child(when(move || !shown.get().is_empty(), move || {
                    let keys = KeyOptions { when: When::Always, over_focused: nsh_core::keymap::OverFocused::Always, repeat: true, ..KeyOptions::default() };
                    for (key, down) in [("down", true), ("up", false)] {
                        let scroller = scroller.clone();
                        on_key_with(key, keys, move |_| {
                            let len = shown.get_untracked().len();
                            if len == 0 {
                                return;
                            }
                            let i = match at.get_untracked() {
                                Some(i) if down => (i + 1) % len,
                                Some(i) => (i + len - 1) % len,
                                None if down => 0,
                                None => len - 1,
                            };
                            at.set(Some(i));
                            let above = (i + 1).saturating_sub(SUGGEST_ROWS) as f32 * size::text_h(size::ROW_H);
                            scroller.scroll_to(nsh_core::geometry::point(Points(0.0), Points(above)), false);
                        });
                    }
                    view()
                }))
            }
        }))
        // Shift+Delete takes the picked history path out.
        .child(when(move || editing.get() && at.get().is_some_and(|i| matches!(shown.get().get(i), Some(Suggestion::Recent(_)))), {
            let forget = forget.clone();
            move || {
                let forget = forget.clone();
                let keys = KeyOptions { when: When::Always, over_focused: nsh_core::keymap::OverFocused::Always, ..KeyOptions::default() };
                on_key_with("shift+delete", keys, move |_| {
                    if let Some(Suggestion::Recent(p)) = at.get_untracked().and_then(|i| shown.get_untracked().get(i).cloned()) {
                        forget(&p);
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
            let (complete, go, forget) = (complete.clone(), go.clone(), forget.clone());
            let np = np.clone();
            let width = box_w.get_untracked().max(SUGGEST_W);
            // The letters of a history path that fit beside its icon, × and Tab hint: its end tells paths apart.
            let letters = ((width - size::ICON_SM - size::BTN_XS - size::ROW_H - 5.0 * sp::MD) / font::mono_char_w()).max(1.0) as usize;
            // A press on a suggestion takes the focus: the field stays until the press is done.
            let hold = move || {
                picking.set(true);
                // A press let go elsewhere picks nothing: the field is then left.
                let np = np.clone();
                set_timeout(std::time::Duration::from_millis(PICK_ABORT_MS), move || {
                    if picking.get_untracked() && !crate::devices::path_focus(&np) {
                        picking.set(false);
                        editing.set(false);
                    }
                });
            };
            let long = v.len() > SUGGEST_ROWS;
            let rows = v.into_iter().enumerate().map(move |(i, s)| {
                let (hold, hold_x) = (hold.clone(), hold.clone());
                let picked = move || at.get() == Some(i);
                let row = |id: String| {
                    list_row(id)
                        .selected(picked)
                        .face()
                        .focusable(false)
                        .on_press_down(move || hold())
                        .on_mouse_enter(move |_: &MouseEvent| hover.set(Some(i)))
                        .on_mouse_leave(move |_: &MouseEvent| {
                            if hover.get_untracked() == Some(i) {
                                hover.set(None);
                            }
                        })
                };
                let name = |text: String| mono(text).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(theme().foreground);
                let hint = mono(move || SharedString::from(if at.get().unwrap_or(0) == i { "Tab" } else { "" })).text_xs().text_color(theme().faint());
                match s {
                    Suggestion::Folder(f) => {
                        let complete = complete.clone();
                        let f2 = f.clone();
                        row(format!("dev-suggest-{f}"))
                            .on_press(move || complete(&f2))
                            .child(icon(Lucide::Folder, size::ICON_SM).text_color(theme().muted_foreground))
                            .child(name(format!("{f}/")))
                            .child(hint)
                    }
                    Suggestion::Recent(p) => {
                        let (go, forget) = (go.clone(), forget.clone());
                        let (p2, p3) = (p.clone(), p.clone());
                        row(format!("dev-recent-{}", i + 1))
                            .label(format!("Recent path, {p}"))
                            .on_press(move || go(&p2))
                            .child(icon(Lucide::RotateCcwClock, size::ICON_SM).text_color(theme().muted_foreground))
                            .child(name(files_view::tail_fit(&p, letters)))
                            .child(hint)
                            .child(dynamic(move || {
                                if hover.get() != Some(i) && at.get() != Some(i) {
                                    return view().w(px(size::BTN_XS)).h(px(size::BTN_XS));
                                }
                                let (forget, p, hold) = (forget.clone(), p3.clone(), hold_x.clone());
                                remove_btn("Remove from history", format!("dev-recent-remove-{}", i + 1))
                                    .icon_color(theme().muted_foreground)
                                    .in_row()
                                    .no_focus()
                                    .on_press(move || forget(&p))
                                    .on_press_down(move || hold())
                            }))
                    }
                }
            });
            let list = if long {
                view().child(scroll().h(px(SUGGEST_ROWS as f32 * size::text_h(size::ROW_H))).element_ref(&scroller).child(view().children(rows)))
            } else {
                view().children(rows)
            };
            view().child(overlay().anchor(&anchor).placement(Placement::Bottom).align(Align::Start).offset(Points(sp::XXS)).child(popover_card(width).test_id("dev-path-suggest").child(list)))
        }));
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
                // Kept at `/`, disabled: the path field does not move (ticket 23, row 8).
                .child(dynamic(move || {
                    let n = n3.clone();
                    let up = nav.get().0 != "/";
                    tool(Lucide::CornerLeftUp, if up { crate::kit::with_key("Up one folder", &crate::kit::key_label(if apple_keys() { "mod+up" } else { "alt+up" })) } else { "At the top folder".to_string() }, "dev-up", up, false, move || crate::devices::go_up(w, &n))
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
            view().flex_none().h(px(size::text_h(size::NOTE_LINE_H))).flex_row().items_center().child(dynamic(move || {
                let (deleting, waiting) = status.get();
                if let Some((done, of)) = deleting {
                    let n = nn.clone();
                    return view()
                        .flex_1()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .test_id("dev-deleting")
                        .child(note_line(format!("Deleting… {done}/{of}"), NoteTone::Error).flex_1().min_w(px(0.0)))
                        .child(link_btn("Stop", "dev-delete-stop").on_press(move || xfer::stop_delete(&n)));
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
                        .child(note_line(format!("Waiting for *.log in {dir}…{more}"), NoteTone::Muted).flex_1().min_w(px(0.0)))
                        .child(link_btn("Cancel", "dev-waiting-cancel").on_press(move || crate::devices::stop_waiting_logs(w, &n, &dir)));
                }
                let (said, id) = if device::is_glob(&path_sig.get()) {
                    ("A glob: every file of the folder it matches is picked.", "dev-glob-hint")
                } else if editing.get() {
                    ("Enter goes there; Tab completes a folder; Esc goes back.", "dev-path-hint")
                } else {
                    ("A folder lists it, a file selects it, a glob picks what it matches.", "dev-path-hint")
                };
                view().flex_1().min_w(px(0.0)).test_id(id).child(note_line(said, NoteTone::Hint))
            }))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recent(p: &str) -> Suggestion {
        Suggestion::Recent(p.to_string())
    }

    fn folder(f: &str) -> Suggestion {
        Suggestion::Folder(f.to_string())
    }

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn an_empty_or_just_focused_field_lists_the_history() {
        let history = strings(&["/srv/api/", "/var/log/api/"]);
        let folders = strings(&["old"]);
        let all = [recent("/srv/api/"), recent("/var/log/api/")];
        assert_eq!(suggestions("", false, &history, &folders, false), all);
        assert_eq!(suggestions("/var/log/api/", true, &history, &folders, false), all);
        // With no history yet, the folders as before.
        assert_eq!(suggestions("/var/log/api/", true, &[], &folders, false), [folder("old")]);
    }

    #[test]
    fn typing_lists_matching_history_before_folders() {
        let history = strings(&["/srv/api/", "/var/log/Api/old/", "/var/log/a", "/var/log/audit.log"]);
        let folders = strings(&["apache", "api", "nginx", ".a"]);
        assert_eq!(
            suggestions("/var/log/a", false, &history, &folders, false),
            [recent("/var/log/Api/old/"), recent("/var/log/audit.log"), folder("apache"), folder("api")],
            "history first, any case, without the path as typed"
        );
        assert!(suggestions("/opt/x", false, &history, &folders, false).is_empty());
    }
}
