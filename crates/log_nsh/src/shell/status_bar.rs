//! The status bar under the left dock and the center.

use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::kit::Appearance;
use crate::kit::key_label;
use crate::ws::*;
use crate::view::delta::{SCAN_NOW, selection_span, selection_span_quick};
use log_core::duration_fmt::Span;
use nsh_core::element::ComponentBuilder;
use nsh_core::{LiveRegion, prelude::*};
use crate::kit::tokens::AppTheme;

/// The status bar of the tab shown: Settings and a Log Format have only the dock
/// icons and what the app says; the start page (no tab open) has them and says so, nothing more.
pub fn status_bar(w: Ws) -> View {
    let only_docks = computed(move || w.page.with(|p| matches!(p, Some(Page::Settings | Page::LogFormat(_) | Page::Command(_) | Page::Compare(_)))));
    let start = computed(move || w.page.with(|p| p.is_none()) && w.tabs.with(|v| v.is_empty()));
    view().flex_none().child(dynamic(move || {
        if only_docks.get() {
            // What the app says shows here too (Copy connection config on Settings › Agents).
            docks_bar(w).child(spacer()).child(toast_view(w)).into_element()
        } else if start.get() {
            docks_bar(w)
                .child(vsep())
                .child(view().flex_row().items_center().gap_1p5().ml_1p5().child(dot(theme().ghost(), size::DOT)).child(ui("No Log Space").text_xs().text_color(theme().muted_foreground)))
                // What the app says shows here too (a Log Space removed, with Undo; a file that could not open).
                .child(spacer())
                .child(toast_view(w))
                .into_element()
        } else {
            log_status_bar(w).into_element()
        }
    }))
}

/// The status bar's own box: a `kit::small_bar` with a top line, on CHROME.
fn bar() -> nsh_base::ToolbarElement {
    small_toolbar(true).gap_1().bg(theme().muted).accessibility_label("Status Bar").test_id("statusbar")
}

fn docks_bar(w: Ws) -> nsh_base::ToolbarElement {
    let Ws { left, .. } = w;
    let dock = |p: LeftPanel, path: nsh_icon::Icon, label: &'static str, id: &'static str| {
        ibtn(path, label, id)
            .size(BtnSize::Medium)
            .appearance(Appearance::Transparent)
            .checked(move || left.get() == Some(p))
            .no_tip()
            .on_press(move || left.set(if left.get() == Some(p) { None } else { Some(p) }))
    };
    bar()
        .child(dock(LeftPanel::Spaces, Lucide::Layers, "Log Spaces", "dock-spaces"))
        .child(dock(LeftPanel::Devices, Lucide::Server, "Devices", "dock-devices"))
        .child(dock(LeftPanel::Commands, Lucide::ListVideo, "Commands", "dock-commands"))
}

fn log_status_bar(w: Ws) -> nsh_base::ToolbarElement {
        let Ws { file, selected, left, side, focus_open, .. } = w;
    let line_count = move || crate::view::actions::line_count(w);
    let sel = selection_delta(w);
    // Whether the tab is live, as a memo: the state text below is made again when that
    // changes, not on every change of what `shown` carries (a Live batch's Info).
    let live = computed(move || crate::live::shown(w).is_some());
    let dock = |p: LeftPanel, path: nsh_icon::Icon, label: &'static str, id: &'static str| {
        ibtn(path, label, id)
            .size(BtnSize::Medium)
            .appearance(Appearance::Transparent)
            .checked(move || left.get() == Some(p))
            .no_tip()
            .on_press(move || left.set(if left.get() == Some(p) { None } else { Some(p) }))
    };
    let counts = move |error: bool| {
        row_btn()
            .gap_1p5()
            .px_1p5()
            .py_0p5()
            .rounded_md()
            .label(if error { "Errors — go to the next one" } else { "Warnings — go to the next one" })
            .on_press(move || {
                let _ = crate::view::nav::jump_marked(&crate::command::ctx::Ctx::shown(w), if error { crate::files::reading::ERROR_MARK } else { crate::files::reading::WARN_MARK }, true);
            })
            .test_id(if error { "errors" } else { "warnings" })
            .child({
                // An error is a square-cornered mark, a warning a round dot.
                let dot = view().w(px(size::DOT)).h(px(size::DOT)).bg(if error { theme().destructive } else { theme().warn_dot() });
                if error { dot.rounded_xs() } else { dot.rounded_full() }
            })
            .child(
                ui(move || SharedString::from(crate::view::grid::level_totals(w).map_or("–".to_string(), |c| fmt_count(if error { c[0] } else { c[1] }))))
                    .text_xs()
                    .text_color(theme().fg_2()),
            )
    };
    bar()
        .child(dock(LeftPanel::Spaces, Lucide::Layers, "Log Spaces", "dock-spaces"))
        .child(dock(LeftPanel::Devices, Lucide::Server, "Devices", "dock-devices"))
        .child(dock(LeftPanel::Commands, Lucide::ListVideo, "Commands", "dock-commands"))
        .child(vsep())
        .child(counts(true))
        .child(counts(false))
        .child(vsep())
        // The Filter chip before the state text: "Reconnecting … in 4 s" ticks
        // and must not push it (ticket 14, row 3).
        .child(crate::filter::panel::filter_chip(w))
        // A Live Log Space says how it reads (Live · prod-2, Paused, Reconnecting).
        .child(dynamic(move || if live.get() { crate::live::ui::status_chips(w) } else { view().flex_row().items_center().gap_1p5().ml_1p5().child(dot(theme().ghost(), size::DOT)).child(
            ui(move || {
                SharedString::from(file.with(|f| match f {
                    Some(f) => format!("Static · {}", plural(f.space.files.len(), "file")),
                    None => "No Log Space".to_string(),
                }))
            })
            .text_xs()
            .text_color(theme().fg_2()),
        ) }))
        .child(spacer())
        .child(toast_view(w))
        // Where the selection is among the Matches of Search.
        .child(when(move || crate::search::position(w).is_some(), move || {
            mono(move || SharedString::from(crate::search::position(w).unwrap_or_default())).mr_3().text_xs().text_color(theme().primary).test_id("match-pos")
        }))
        // The line info is right-aligned in a box of at least `INFO_MIN_W`, so
        // what is left of it (the match position, the toast) stays put as the
        // numbers grow or the mode changes (ticket 14, row 4).
        .child(view().min_w(px(INFO_MIN_W)).flex_none().flex_row().justify_end().test_id("info-slot").child(
            mono(move || {
                // A Line Selection of two lines or more: how many, and the Δt between them.
                SharedString::from(match (sel.get(), selected.get()) {
                    (Some((count, Some(span))), _) => format!("{} lines · Δt {}", grouped(count), span.text()),
                    (Some((count, None)), _) => format!("{} lines", grouped(count)),
                    (None, Some(n)) => format!("{} of {}", grouped(n + 1), grouped(line_count())),
                    (None, None) => format!("{} lines", grouped(line_count())),
                })
            })
            .text_xs()
            .text_color(theme().muted_foreground)
            .test_id("info"),
        ))
        // The Log Format of the shown space, like a language picker: opens a menu of formats, with Log Format settings… at its end.
        .child(
            pressable()
                .ml_3()
                .px_2()
                .py_0p5()
                .rounded_md()
                .label("The Log Format this Log Space reads with")
                .says_popup()
                .test_id("log-format")
                .on_press(move || crate::live::format_apply::choose_shown_format(w))
                .child(ui(move || SharedString::from(crate::live::format_apply::space_format(w).unwrap_or_else(|| "Auto-detect".to_string()))).text_xs().text_color(theme().fg_2())),
        )
        // Follow on a Live Log Space, after the Log Format, in a slot of its
        // own that is there on every tab (empty on a Static one or while
        // paused): "Following", "Follow ↓ 1,204 new" or nothing move nothing
        // else (ticket 14, row 1).
        .child(view().min_w(px(FOLLOW_SLOT_W)).h(px(size::BTN_SM)).flex_none().flex_row().items_center().test_id("follow-slot").child(crate::live::ui::follow_chip(w)))
        .child(vsep())
        // The Bottom View (⌘J), highlighted while it shows.
        .child(
            ibtn(Lucide::PanelBottom, format!("Bottom View  {} — Focus, Bookmarks, Terminal, Inspector", key_label("mod+j")), "bottom-view")
                .size(BtnSize::Medium)
                .appearance(Appearance::Transparent)
                .checked(move || focus_open.get())
                .no_tip()
                .on_press(move || crate::bottom::toggle(w)),
        )
        // Only while the right dock is hidden: when it shows, its footer's hide button sits in this corner.
        .child(when(move || !side.get(), move || {
            ibtn(Lucide::PanelRight, format!("Show the right dock: Filter, Highlights, Columns  {}", key_label("mod+alt+b")), "dock-right")
                .size(BtnSize::Medium)
                .appearance(Appearance::Transparent)
                .checked(false)
                .no_tip()
                .on_press(move || side.set(true))
        }))
}

/// The Line Selection while it has two lines or more: how many, and the
/// span between its earliest and latest timestamps (None without any, or
/// while a big selection is read in the background).
fn selection_delta(w: Ws) -> Signal<Option<(usize, Option<Span>)>> {
    let sel = signal(None);
    let seq = signal(0u64);
    effect(move || {
        let rows = w.marks.lines().get();
        // The build, not the file: the lines selected stay as they are while a Live batch adds rows at the end.
        w.build.get();
        untracked(|| {
            let sp = w.file.get();
            let g = seq.get() + 1;
            seq.set(g);
            let Some(sp) = sp.filter(|_| rows.len() >= 2) else { return sel.set(None) };
            let count = rows.len();
            if count <= SCAN_NOW {
                return sel.set(Some((count, selection_span(&sp.space, &rows))));
            }
            // A run of lines of one file: its ends are enough; else read it all, in the background.
            if let Some(span) = selection_span_quick(&sp.space, &rows) {
                return sel.set(Some((count, span)));
            }
            sel.set(Some((count, None)));
            spawn(async move {
                let space = sp.space.clone();
                let Ok(span) = blocking(move || selection_span(&space, &rows)).await else { return };
                if seq.try_get() == Some(g) {
                    sel.try_set(Some((count, span)));
                }
            });
        });
    });
    sel
}

/// The advance of one cell of the line info's text (`text_xs()` monospace),
/// `font::MONO_CHAR_W`.
const INFO_CHAR_W: f32 = font::MONO_CHAR_W;
/// The line info's least width: 24 cells, room for "999 999 of 9 999 999"
/// and "12 345 lines · Δt 12.3 s". One of a kind.
const INFO_MIN_W: f32 = 24.0 * INFO_CHAR_W;
/// The Follow slot's least width: its separator and a chip that says
/// "Follow ↓ 99,999 new". One of a kind.
const FOLLOW_SLOT_W: f32 = 140.0;



/// The least width the note's text keeps when the bar is tight (cut with "…"). The buttons never shrink: one that
/// is cut off cannot be seen or pressed, and the line info beside it keeps its box, so the text gives way. The whole
/// text stays in the note's announcement for screen readers.
const TOAST_TEXT_MIN_W: f32 = 32.0; // token-ok: the note's own minimum

/// The note the app says (with Undo, or another button), at the right of the status bar.
///
/// Reads aloud as a polite live region (role `status`: said without moving the focus). Hover and focus
/// hold the timeout ([`Ws::toast_hold`]; WCAG 2.2.1, 2.2.2); six seconds more after both have left.
/// Gap (ADR-0047 point 3): nsh-base `ToastStack` is a floating stack drawn over the window and our note
/// lives in the status bar, one at a time, so only the rules are reused: its `Toast` root's `status` role
/// and polite announcement, and the manager's pause-while-hovered timeout. Not `ToastManager` itself: it
/// needs an interval and keeps a list; the note is one signal. Ask nsh for a stack-less `Toast` host if a
/// second note at a time is ever wanted.
fn toast_view(w: Ws) -> impl IntoElement {
    let Ws { toast, .. } = w;
    let undo = move || w.undo();
    let button = move || toast.with(|t| t.as_ref().and_then(|t| t.button.clone()));
    let focus = move |on: bool| w.toast_hold(ToastHold::Focus, on);
    when(move || toast.with(|t| t.is_some()), move || {
    cleanup(move || w.toast_unheld());
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .mr_3()
        // The note gives way first when the bar is tight, so the reserved
        // slots after it (line info, Follow) never push the buttons at the
        // right end under the right dock's footer.
        .min_w(px(0.0))
        .flex_shrink(1.0)
        .overflow_hidden()
        .role(AccessibilityRole::Status)
        .accessibility_live_region(|| LiveRegion::Polite)
        .on_mouse_enter(move |_: &MouseEvent| w.toast_hold(ToastHold::Pointer, true))
        .on_mouse_leave(move |_: &MouseEvent| w.toast_hold(ToastHold::Pointer, false))
        .test_id("toast")
        .child(ui(move || SharedString::from(toast.with(|t| t.as_ref().map(|t| t.text.clone()).unwrap_or_default()))).truncate().min_w(px(TOAST_TEXT_MIN_W)).flex_shrink(1.0).text_xs().text_color(theme().fg_2()))
        .child(when(move || matches!(button(), Some(ToastButton::Undo | ToastButton::UndoAnd(_))), move || {
            note_btn(
                "undo",
                focus,
                undo,
                view()
                    .flex_row()
                    .gap_1p5()
                    .child(ui("Undo").text_xs().text_color(theme().primary).font_weight(FontWeight::SEMIBOLD))
                    .child(ui(key_label("mod+z")).text_xs().text_color(theme().faint())),
            )
        }))
        .child(when(move || matches!(button(), Some(ToastButton::Act(_) | ToastButton::UndoAnd(_))), move || {
            note_btn(
                "toast-action",
                focus,
                move || w.toast_act(),
                ui(move || SharedString::from(match button() { Some(ToastButton::Act(a) | ToastButton::UndoAnd(a)) => a.label(), _ => "" })).text_xs().text_color(theme().primary).font_weight(FontWeight::SEMIBOLD),
            )
        }))
})
}

