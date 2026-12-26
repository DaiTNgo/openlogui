//! The status bar under the left dock and the center.

use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use crate::kit::*;
use crate::kit::Appearance;
use crate::kit::key_label;
use crate::ws::*;
use crate::view::delta::{SCAN_NOW, selection_span, selection_span_quick};
use log_core::duration_fmt::Span;
use nsh_core::{LiveRegion, prelude::*};
use crate::kit::tokens::AppTheme;

/// The status bar of the tab shown: Settings and a Log Format have only the dock
/// icons and what the app says; the start page (no tab open) has them and says so, nothing more.
pub fn status_bar(w: Ws) -> View {
    let only_docks = computed(move || w.page.with(|p| matches!(p, Some(Page::Settings | Page::LogFormat(_) | Page::Command(_) | Page::Compare(_)))));
    let start = computed(move || w.page.with(|p| p.is_none()) && w.tabs.with(|v| v.is_empty()));
    // One for all the forms of this bar, so a change of tab starts at the width already measured.
    let width = BarWidth::new(w.toast_has_button(None));
    view().flex_none().child(dynamic(move || {
        if only_docks.get() {
            // What the app says shows here too (Copy connection config on Settings › Agents).
            bar(w, width, None, None).into_element()
        } else if start.get() {
            // What the app says shows here too (a Log Space removed, with Undo; a file that could not open).
            let none = view().child(view().flex_row().items_center().gap_1p5().ml_1p5().child(dot(theme().ghost(), size::DOT)).child(ui("No Log Space").text_xs().text_color(theme().muted_foreground)));
            bar(w, width, Some(none), None).into_element()
        } else {
            log_status_bar(w, width).into_element()
        }
    }))
}

/// The shared frame (`kit::status_frame`) with the app's left dock and what the app says.
fn bar(w: Ws, width: BarWidth, left: Option<View>, right: Option<View>) -> nsh_base::ToolbarElement {
    status_frame("statusbar", w.left, Some([LeftPanel::Spaces, LeftPanel::Devices, LeftPanel::Commands]), move || w.dock_hidden.get().0, w.palette.keymap(), width, left, toast_view(w, None), right)
}

fn log_status_bar(w: Ws, width: BarWidth) -> nsh_base::ToolbarElement {
        let Ws { file, selected, side, focus_open, .. } = w;
    let line_count = move || crate::view::actions::line_count(w);
    let sel = selection_delta(w);
    // Whether the tab is live, as a memo: the state text below is made again when that
    // changes, not on every change of what `shown` carries (a Live batch's Info).
    let live = computed(move || crate::live::shown(w).is_some());
    // What gives way, first to last (ADR-0050): below Full the Δt chip goes and Follow is an icon; below Medium
    // the Log Format goes and the state is a dot; below Narrow "lines" goes.
    // While the note has a button, the state is a dot at every tier.
    let short_follow = width.below(BarTier::Full);
    let no_delta = width.below(BarTier::Full);
    let no_format = width.below(BarTier::Medium);
    let dot_state = width.yields(BarTier::Medium);
    let short_info = width.below(BarTier::Narrow);
    // The line info in full ("12 lines", "3 of 40"), or without "lines"; None with nothing selected: the total
    // is not drawn, only said (the item's label).
    let chosen = move |short: bool| {
        let lines = |n: usize| if short { grouped(n) } else { format!("{} lines", grouped(n)) };
        match (sel.get(), selected.get()) {
            // A Line Selection of two lines or more: how many.
            (Some((count, _)), _) => Some(lines(count)),
            (None, Some(n)) => Some(format!("{} of {}", grouped(n + 1), grouped(line_count()))),
            (None, None) => None,
        }
    };
    let said = move || SharedString::from(chosen(false).unwrap_or_else(|| format!("{} lines", grouped(line_count()))));
    let delta = move || sel.get().and_then(|(_, span)| span);
    let counts = move |error: bool| {
        // Monospace, so its digits are tabular and it is as wide as the digits shown.
        let id = if error { "errors" } else { "warnings" };
        btn(move || SharedString::from(crate::view::grid::level_totals(w).map_or("–".to_string(), |c| fmt_count(if error { c[0] } else { c[1] }))), id)
            .appearance(Appearance::Subtle)
            .size(BtnSize::Xs)
            .mono()
            .name(if error { "Errors — go to the next one" } else { "Warnings — go to the next one" })
            .command(w.palette.keymap(), if error { log_core::keymap::Command::GoNextError } else { log_core::keymap::Command::GoNextWarning })
            .media(move || {
                // An error is a square-cornered mark, a warning a round dot.
                let mark = view().w(px(size::DOT)).h(px(size::DOT)).bg(if error { theme().destructive } else { theme().warn_dot() });
                if error { mark.rounded_xs() } else { mark.rounded_full() }
            })
            .on_press(move || {
                let _ = crate::view::nav::jump_marked(&crate::command::ctx::Ctx::shown(w), if error { crate::files::reading::ERROR_MARK } else { crate::files::reading::WARN_MARK }, true);
            })
    };
    let left = view()
        .child(counts(true))
        .child(counts(false))
        .child(vsep())
        // A Live Log Space says how it reads (Live · prod-2, Paused, Reconnecting).
        .child(view().flex_row().items_center().min_w(px(0.0)).flex_shrink(1.0).child(dynamic(move || {
            if live.get() {
                return crate::live::ui::status_chips(w, dot_state);
            }
            let text_ = move || {
                SharedString::from(file.with(|f| match f {
                    Some(f) => format!("Static · {}", plural(f.space.files.len(), "file")),
                    None => "No Log Space".to_string(),
                }))
            };
            view().flex_row().items_center().ml_1p5().min_w(px(0.0)).flex_shrink(1.0).child(bar_state(dot_state, text_, theme().ghost(), "static-state"))
        })));
    let right = view()
        // Where the selection is among the Matches of Search.
        .child(when(move || crate::search::position(w).is_some(), move || {
            mono(move || SharedString::from(crate::search::position(w).unwrap_or_default())).mr_3().text_xs().text_color(theme().primary).test_id("match-pos")
        }))
        // The selected line or lines. It and the Δt grow leftwards, into the gap, so nothing after them moves.
        .child(view().flex_none().min_w(px(1.0)).h(px(size::text_h(size::BTN_SM))).flex_row().items_center().label(said).test_id("info").child(when(move || chosen(false).is_some(), move || {
            mono(move || SharedString::from(chosen(short_info.get()).unwrap_or_default())).text_xs().text_color(theme().muted_foreground).test_id("info-text")
        })))
        // The Δt between the lines of a Line Selection: its own item, the first to go.
        .child(when(move || !no_delta.get() && delta().is_some(), move || {
            mono(move || SharedString::from(delta().map(|d| format!("Δt {}", d.text())).unwrap_or_default())).ml_1p5().text_xs().text_color(theme().muted_foreground).test_id("delta")
        }))
        // Follow on a Live Log Space, as wide as what it says: "Following" ↔ "Follow ↓ 1,204 new" grows
        // into the gap, and the Log Format after it stays where it is.
        .child(when(move || live.get(), move || view().flex_none().flex_row().items_center().ml_3().child(crate::live::ui::follow_chip(w, short_follow))))
        // The Log Format of the shown space, like a language picker: opens a menu of formats, with Log Format settings… at its end.
        .child(when(move || !no_format.get(), move || {
            let me = element_ref();
            btn(move || SharedString::from(crate::live::format_apply::space_format(w).unwrap_or_else(|| "Auto-detect".to_string())), "log-format")
                .appearance(Appearance::Subtle)
                .size(BtnSize::Xs)
                .name("The Log Format this Log Space reads with")
                .on_press(move || crate::live::format_apply::choose_shown_format_from(w, me))
                .says_popup()
                .element_ref(&me)
                .ml_3()
        }))
        .child(vsep())
        // The Bottom View (⌘J), highlighted while it shows.
        .child(
            dock_btn(Lucide::PanelBottom, "Bottom View — Focus, Bookmarks, Terminal, Inspector", "bottom-view", move || focus_open.get())
                .command(w.palette.keymap(), log_core::keymap::Command::ToggleFocusPane)
                .on_press(move || crate::bottom::toggle(w)),
        )
        // Only while the right dock is not on screen: when it shows, its footer's hide button sits in this corner.
        .child(when(move || !side.get() || w.dock_hidden.get().1, move || {
            dock_btn(Lucide::PanelRight, "Show the right dock: Filter, Highlights, Columns", "dock-right", false)
                .command(w.palette.keymap(), log_core::keymap::Command::ToggleContextSidebar)
                .on_press(move || side.set(true))
        }));
    bar(w, width, Some(left), Some(right))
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

/// The least width the note's text keeps when the bar is tight (cut with "…"). The buttons never shrink: one that
/// is cut off cannot be seen or pressed, and the line info beside it is never cut, so the text gives way. The whole
/// text stays in the note's announcement for screen readers.
const TOAST_TEXT_MIN_W: f32 = 32.0; // token-ok: the note's own minimum

/// The note the app says (with Undo, or another button), at the right of the status bar of the window `here`
/// (`Ws::windows`; None: the main one): it shows in the one the user is in.
///
/// Reads aloud as a polite live region (role `status`: said without moving the focus). Hover and focus
/// hold the timeout ([`Ws::toast_hold`]; WCAG 2.2.1, 2.2.2); six seconds more after both have left.
/// Gap (ADR-0047 point 3): nsh-base `ToastStack` is a floating stack drawn over the window and our note
/// lives in the status bar, one at a time, so only the rules are reused: its `Toast` root's `status` role
/// and polite announcement, and the manager's pause-while-hovered timeout. Not `ToastManager` itself: it
/// needs an interval and keeps a list; the note is one signal. Ask nsh for a stack-less `Toast` host if a
/// second note at a time is ever wanted.
pub(crate) fn toast_view(w: Ws, here: Option<u32>) -> impl IntoElement {
    let Ws { toast, .. } = w;
    let undo = move || w.undo();
    let button = move || toast.with(|t| t.as_ref().and_then(|t| t.button.clone()));
    let focus = move |on: bool| w.toast_hold(ToastHold::Focus, on);
    // As wide as the buttons drawn: the note keeps that much, so none is cut.
    let buttons_w = signal(0.0f32);
    when(move || toast.with(|t| t.is_some()) && w.windows.front() == here, move || {
    cleanup(move || w.toast_unheld());
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .mr_3()
        // The note gives way first when the bar is tight, so what follows it
        // (line info, Follow) never pushes the buttons at the
        // right end under the right dock's footer.
        // With a button it stops at the text's minimum and the buttons; text alone goes on to nothing.
        .min_w(move || px(if button().is_some() { TOAST_TEXT_MIN_W + TOAST_GAP + buttons_w.get() } else { 0.0 }))
        // Before the left region gives anything (the state's "…"): flex shrinks each
        // by its weight, so the note's is far the larger.
        .flex_shrink(TOAST_SHRINK)
        .overflow_hidden()
        .role(AccessibilityRole::Status)
        .accessibility_live_region(|| LiveRegion::Polite)
        .on_mouse_enter(move |_: &MouseEvent| w.toast_hold(ToastHold::Pointer, true))
        .on_mouse_leave(move |_: &MouseEvent| w.toast_hold(ToastHold::Pointer, false))
        .test_id("toast")
        .child(ui(move || SharedString::from(toast.with(|t| t.as_ref().map(|t| t.text.clone()).unwrap_or_default()))).truncate().min_w(px(TOAST_TEXT_MIN_W)).flex_shrink(1.0).text_xs().text_color(theme().fg_2()))
        .child(when(move || button().is_some(), move || {
            view()
                .flex_none()
                .flex_row()
                .items_center()
                .gap_2()
                .on_layout(move |b: &Bounds<Points>| buttons_w.set(b.size.width.0))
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
                .child(when(move || toast.with(|t| t.as_ref().is_some_and(|t| t.stays)), move || {
                    ibtn(Lucide::X, "Close this note", "toast-close").size(BtnSize::Xs).icon_color(theme().hint()).no_tip().on_press(move || w.toast_close())
                }))
        }))
})
}

