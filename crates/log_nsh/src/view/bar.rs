//! The view bar: Search, which takes all the room Go to time leaves, then Go to time.

use nsh_base::{theme, toolbar, ToolbarElement};
use nsh_icon_lucide::Lucide;
use crate::files::reading::{fmt_clock, GoTo};
use crate::kit::*;
use crate::ws::*;
use nsh_core::element::{input, ComponentBuilder};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::search::{Bad, Compiled};
use std::rc::Rc;
use std::sync::Arc;

/// Go to time's width: room for `2026-12-08 10:42:07`.
const GO_TO_W: f32 = 186.0;
/// The least Go to time gets: it gives way, before the Scope chip's "Drop them now" goes under the right dock.
const GO_TO_MIN_W: f32 = 120.0;
/// The least Search gets, before Go to time gives way.
const SEARCH_MIN_W: f32 = 350.0;
/// The Search History list's width.
const HISTORY_W: f32 = 420.0;

/// A field's box: `FIELD_INSET` on both ends, so the leading icon's slot and
/// the last button sit the same distance from the border.
fn field() -> View {
    view()
        .relative()
        .h(px(size::FIELD_H))
        .flex_row()
        .items_center()
        .gap_1()
        .px(px(size::FIELD_INSET))
        .rounded_lg()
        .border_1()
        .bg(theme().background)
}

/// The leading icon of a field, in a `BTN_SM` slot like the buttons at its
/// other end. The icon sits `ICON_BEARING` left of the slot's middle, so its
/// stroke (not its box) is as far from the border as the last button's glyph
/// or the key cap is at the other end.
fn lead_slot(icon: nsh_core::element::Svg) -> View {
    view()
        .w(px(size::BTN_SM))
        .h(px(size::BTN_SM))
        .flex_none()
        .flex_row()
        .items_center()
        .pl(px((size::BTN_SM - size::ICON) / 2.0 - size::ICON_BEARING))
        .child(icon)
}

/// A button inside a field.
/// Shift+Enter as the running platform writes it: `⇧↩` on macOS,
/// `Shift+Enter` on Windows and Linux.
fn shift_enter() -> String {
    crate::kit::shortcut_label("shift+enter", crate::files::paths::Platform::current())
}

fn field_btn() -> View {
    view()
        .w(px(size::BTN_SM))
        .h(px(size::BTN_SM))
        .flex_none()
        .rounded_md()
        .items_center()
        .justify_center()
        .cursor_pointer()
}

/// Go to time, right of Search: jumps to the first line at or after a moment, never narrows.
pub fn go_to_field(w: Ws) -> View {
    let Ws { gt_q, gt_field, .. } = w;
    // Enter, or ↵: Go to Time's Command with what was typed (one way to go there).
    let go_to_time = move || {
        let cx = crate::palette::ctx::Ctx::shown(w).with_args(serde_json::json!({ "time": gt_q.get_untracked() }));
        let _ = super::nav::go_to_time(&cx);
    };
    let gt_read = move || w.gt_read();
    let gt_target = move || w.gt_target();
    // Red while the text is no time, or a time outside the file; blue while it is one.
    let wrong = move || {
        let (g, span) = gt_read();
        match g {
            GoTo::Bad => true,
            GoTo::At(t) => span.is_some_and(|(a, b)| t < a || t > b),
            GoTo::Empty => false,
        }
    };
    let has = move || !gt_q.get().trim().is_empty();
    let tip = move || {
        let (g, span) = gt_read();
        let spans = span
            .map(|(a, b)| format!("{} – {}", fmt_clock(a), fmt_clock(b)))
            .unwrap_or_else(|| "no times".to_string());
        SharedString::from(match g {
            GoTo::Empty => format!("Go to time  {} — the first line at or after it. 10:42, 10:42:07, 2026-12-08 10:42, -15m", crate::palette::key_label("ctrl+g")),
            GoTo::Bad => "Not a time: try 10:42, 10:42:07, 2026-12-08 10:42 or -15m".to_string(),
            GoTo::At(t) if gt_target().is_some() => format!("Enter goes to the first line at or after {}", fmt_clock(t)),
            GoTo::At(_) => format!("Outside this view: it spans {spans}"),
        })
    };
    // For the "↵" button below, as memos: the button is not made again on each keystroke
    // (`has` flips once) nor on each Live batch (`gt_target` reads the counts).
    let typed = computed(has);
    let ok = computed(move || gt_target().is_some());
    field()
        .w(px(GO_TO_W))
        .flex_shrink(1.0)
        .min_w(px(GO_TO_MIN_W))
        .border_color(move || {
            if wrong() {
                theme().error_edge()
            } else if has() {
                theme().ring
            } else {
                theme().border
            }
        })
        .test_id("go-to-time")
        .tooltip(crate::kit::overlay::tip_live(tip))
        .child(lead_slot(icon(Lucide::Clock, size::ICON).text_color(
            move || {
                if wrong() {
                    theme().destructive
                } else if has() {
                    theme().primary
                } else {
                    theme().muted_foreground
                }
            },
        )))
        .child(
            input()
                .flex_1()
                .min_w(px(0.0))
                .font_family(crate::kit::mono_family())
                .text_xs()
                .placeholder("Go to time")
                .label("Go to time")
                .value(gt_q)
                .on_change(move |s: &str| gt_q.set(s.to_string()))
                .on_submit(move |_: &str| go_to_time())
                .element_ref(&gt_field)
                .test_id("go-to-time-input"),
        )
        .child(dynamic(move || {
            if typed.get() {
                let ok = ok.get();
                field_btn()
                    .hover_bg()
                    .opacity(if ok { 1.0 } else { 0.6 })
                    .label("Go to time")
                    .test_id("go-to-time-go")
                    .on_press(move || go_to_time())
                    .child(ui("↵").text_xs().text_color(if ok {
                        theme().primary
                    } else {
                        theme().destructive
                    }))
            } else {
                // A `BTN_SM`-high slot, the key cap in its middle: its edge as far
                // from the border as the clock's stroke at the other end.
                view()
                    .h(px(size::BTN_SM))
                    .flex_none()
                    .flex_row()
                    .items_center()
                    .px(px((size::BTN_SM - size::ICON) / 2.0))
                    .child(
                        view()
                            .px_1()
                            .rounded_sm()
                            .border_1()
                            .border_color(theme().border)
                            .child(
                                mono(crate::palette::key_label("ctrl+g"))
                                    .text_xs()
                                    .text_color(theme().faint()),
                            ),
                    )
            }
        }))
}

/// What a Search-like field binds to: Search's signals or Focus Find's. The
/// look is one (`query_field`); only what it reads and what its buttons do
/// differ.
pub(crate) struct QueryField {
    /// The field's text, its Regex switch, and why the text is no valid search.
    pub text: Signal<String>,
    pub regex: Signal<bool>,
    pub error: Signal<Option<Bad>>,
    /// The search in use, read tracked: it colors the Phrases while it was
    /// compiled from the very text in the field.
    pub compiled: Rc<dyn Fn() -> Option<Arc<Compiled>>>,
    /// The tooltip: the error's message while the text is wrong.
    pub tip: Rc<dyn Fn() -> SharedString>,
    /// What the arrows do (`true`: the next one).
    pub step: Rc<dyn Fn(bool)>,
    pub prev_label: String,
    pub next_label: String,
    pub prev_id: &'static str,
    pub next_id: &'static str,
    pub regex_label: &'static str,
    pub regex_id: &'static str,
    /// Optional determinate loading progress (`Some(0..=100)`) drawn as a bottom bar.
    pub loading: Signal<Option<u8>>,
    pub loading_id: &'static str,
}

/// Kept beside `kit::small_icon_btn`: a text glyph in the field's `BTN_SM` box with the plain HOVER (not the stronger in-row one).
/// A button of a field that steps to the previous or the next one.
fn arrow_btn(glyph: &'static str, label: String, id: &'static str, step: Rc<dyn Fn(bool)>, forward: bool) -> View {
    field_btn()
        .hover_bg()
        .label(label)
        .test_id(id)
        .on_press(move || step(forward))
        .child(ui(glyph).text_color(theme().muted_foreground))
}

/// Kept: a toggle whose ground and text both follow `regex`, in the field box `field_btn` (like `kit::icon_btn`, but mono text).
/// The `.*` button of a field: the whole text is one regex while it is on.
fn regex_btn(regex: Signal<bool>, label: &'static str, id: &'static str) -> View {
    field_btn()
        .bg(move || {
            if regex.get() {
                theme().primary_soft()
            } else {
                theme().primary_soft().opacity(0.0)
            }
        })
        .label(label)
        .test_id(id)
        .on_press(move || regex.set(!regex.get()))
        .child(mono(".*").font_weight(FontWeight::SEMIBOLD).text_color(move || {
            if regex.get() {
                theme().primary
            } else {
                theme().muted_foreground
            }
        }))
}

/// The look of Search, for Search and for Focus Find alike: the field's box
/// (red edge while the text is wrong, the accent ring while Regex is on), the
/// search icon, `input` with each Phrase on its color under it and the wrong
/// part underlined, the error as the tooltip, then `count` (if any), ↑ ↓,
/// `history` (the clock) and Regex. The caller sizes the field, names it
/// (`element_ref`, `test_id`) and adds its History list.
pub(crate) fn query_field(q: QueryField, input: impl IntoElement, count: Option<Text>, history: View) -> View {
    let QueryField { text: query, regex, error, compiled, tip, step, prev_label, next_label, prev_id, next_id, regex_label, regex_id, loading, loading_id } = q;
    let bad = move || error.with(|e| e.is_some());
    // The text again, under the input: each Phrase on its color, the wrong part underlined.
    let backdrop = dynamic(move || {
        let q = query.get();
        // The search compiled from this text (the install of the field sets
        // it in the same effect run): reused, never compiled again here.
        let compiled = compiled();
        let segs = crate::search::field_segments(&crate::kit::tokens::Palette::now(), &q, regex.get(), error.get().as_ref(), compiled.as_deref());
        let mut t = mono("").text_sm().text_color(rgba(0));
        for (r, bg, ud) in segs {
            let mut s = text(SharedString::from(q[r].to_string()));
            if let Some(c) = bg {
                s = s.bg(rgb(c)).rounded_xs();
            }
            if ud {
                s = s
                    .underline()
                    .text_decoration_wavy()
                    .text_decoration_color(theme().destructive)
                    .test_id("search-wrong");
            }
            t = t.child(s);
        }
        view()
            .absolute()
            .top(px(0.0))
            .bottom(px(0.0))
            .left(px(0.0))
            .right(px(0.0))
            .justify_center()
            .pointer_events(PointerEvents::None)
            .child(t)
    });
    let mut f = field()
        .border_color(move || {
            if bad() {
                theme().error_edge()
            } else if regex.get() {
                theme().ring
            } else {
                theme().border
            }
        })
        .tooltip(crate::kit::overlay::tip_live(move || tip()))
        .child(lead_slot(icon(Lucide::Search, size::ICON).text_color(
            move || {
                if bad() {
                    theme().destructive
                } else {
                    theme().muted_foreground
                }
            },
        )))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .relative()
                .justify_center()
                .child(backdrop)
                .child(input),
        );
    if let Some(count) = count {
        f = f.child(count);
    }
    // The buttons at the end, close together as one group.
    f.child(
        view()
            .flex_none()
            .flex_row()
            .items_center()
            .gap_0p5()
            .child(arrow_btn("↑", prev_label, prev_id, step.clone(), false))
            .child(arrow_btn("↓", next_label, next_id, step, true))
            .child(history)
            .child(regex_btn(regex, regex_label, regex_id)),
    )
    .child(dynamic(move || {
        let Some(pct) = loading.get() else {
            return view().absolute().pointer_events(PointerEvents::None);
        };
        crate::kit::loading_bar(loading_id, pct, 8, true, "Loading")
    }))
}

/// Search, left of Go to time: a Search Expression (or one regex with `.*`), each
/// Phrase on its color; red with a wavy underline while it is wrong, the
/// Matches of the last valid Search staying. ↑↓, Enter and ⇧Enter move between
/// the Matches. The clock before `.*` opens its Search History.
pub fn search_field(w: Ws) -> View {
    use crate::search::history::{self, Which};
    let Ws {
        regex,
        query,
        search,
        ..
    } = w;
    let me = element_ref();
    let bad = move || search.error.with(|e| e.is_some());
    let step: Rc<dyn Fn(bool)> = Rc::new(move |forward: bool| {
        let _ = crate::search::step(&crate::palette::ctx::Ctx::shown(w), forward);
    });
    let tip = move || {
        let shift_enter = shift_enter();
        SharedString::from(match search.error.get() {
            Some(b) => b.message,
            None if regex.get() => format!("Search — one regex over the whole line. ↑↓ or Enter / {shift_enter} for the next / previous match"),
            None => format!("Search — && and || combine, ( ) group, \"quotes\" keep a phrase. ↑↓ or Enter / {shift_enter} for the next / previous match"),
        })
    };
    let on_enter = step.clone();
    let field_input = input()
        .font_family(crate::kit::mono_family())
        .text_sm()
        .placeholder(move || {
            if regex.get() {
                "Regex — e.g. timeout|refused".to_string()
            } else {
                "Search — use && and || to combine".to_string()
            }
        })
        .label("Search")
        .value(query)
        .on_change(move |s: &str| query.set(s.to_string()))
        // Enter goes to the next Match and the field keeps the focus, for the next Enter.
        .submit_behavior(nsh_core::SubmitBehavior::Submit)
        // Enter (and the focus leaving) writes the Search History entry.
        .on_submit(move |_: &str| {
            on_enter(true);
            history::note(w, Which::Search);
        })
        .on_focus(move || search.focused.set(true))
        .on_blur(move || {
            search.focused.set(false);
            history::note(w, Which::Search);
        })
        .element_ref(&search.field)
        .test_id("search");
    let count = mono(move || SharedString::from(crate::search::position(w).unwrap_or_default()))
        .text_xs()
        .text_color(move || {
            if bad() {
                theme().ghost()
            } else {
                theme().muted_foreground
            }
        })
        .test_id("search-count");
    let q = QueryField {
        text: query,
        regex,
        error: search.error,
        compiled: Rc::new(move || search.found.with(|m| m.compiled.clone())),
        tip: Rc::new(tip),
        step,
        prev_label: format!("Previous match  {}", shift_enter()),
        next_label: "Next match  Enter".to_string(),
        prev_id: "search-prev",
        next_id: "search-next",
        regex_label: "Regex",
        regex_id: "regex",
        loading: search.progress,
        loading_id: "search-loading",
    };
    query_field(q, field_input, Some(count), history::button(w, Which::Search))
        .flex_1()
        .min_w(px(SEARCH_MIN_W))
        .element_ref(&me)
        .test_id("search-field")
        .child(history::list(w, Which::Search, me, HISTORY_W))
}

/// No `gap` between the parts: each brings its own `sp::LG` on its left. The
/// live buttons' holder keeps its room on a tab that is not live (empty), so
/// Search and Go to time do not move on a tab switch (ticket 15).
pub fn view_bar(w: Ws) -> ToolbarElement {
    // An nsh-base `Toolbar` (WAI-ARIA toolbar pattern, ticket reuse-review/10): one Tab stop for the
    // buttons inside it, arrows and Home/End between them. The Search and Go to time fields keep their
    // own Tab stops and text keys; the chips made of `pressable()` views are not items of it (they stay
    // stops of their own).
    toolbar()
        .accessibility_label("View Bar")
        .h(px(size::BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .px_2p5()
        .border_b(px(1.0))
        .border_color(theme().line_soft())
        .bg(theme().background)
        .test_id("viewbar")
        .child(search_field(w))
        .child(go_to_field(w).ml_2p5())
        .child(scope_chip(w))
        .child(crate::live::ui::top_buttons(w))
}

/// How many times the chip's View was built (a test reads it: a Live batch that changes nothing the chip says builds none).
static SCOPE_CHIP_BUILDS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[doc(hidden)]
pub fn scope_chip_builds() -> usize {
    SCOPE_CHIP_BUILDS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The Scope's chip: while the Log Space shown has a Scope with a condition,
/// "Scope · 3 hidden · 18,204 lines dropped" (and "· N held outside" with a
/// "Drop them now" beside it), or "Scope off". Pressing it opens the Scope
/// section of the right dock; nothing shows without conditions.
fn scope_chip(w: Ws) -> View {
    // It gives way to Search and Sources when the bar is short: its text is cut with "…", "Drop them now" stays whole.
    // What the chip says, not the file: every Live batch sets `w.file`, so the counts are read again with it,
    // but a batch that changes neither the text nor the Scope leaves this equal and the builder below does not run.
    let state: Memo<Option<(u64, crate::filter::scope::Chip)>> = computed(move || {
        let _ = w.file.get();
        let _ = w.spaces.get();
        let (id, _) = w.view_key()?;
        Some((id, crate::filter::scope::chip(w, id)?))
    });
    view().flex_row().items_center().flex_shrink(1.0).min_w(px(0.0)).child(dynamic(move || {
        let Some((id, chip)) = state.get() else { return view() };
        SCOPE_CHIP_BUILDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let off = chip.text == "Scope off";
        let main = pressable()
            .h(px(size::BTN_SM))
            .flex_shrink(1.0)
            .min_w(px(0.0))
            .px_2()
            .rounded_md()
            .items_center()
            .bg(if off { theme().background } else { theme().primary_soft() })
            .label("Which lines are kept: open the Scope")
            .test_id("scope-chip")
            .on_press(move || {
                w.panel.set(Panel::Scope);
                w.side.set(true);
            })
            .child(ui(chip.text.clone()).truncate().min_w(px(0.0)).text_xs().text_color(if off { theme().muted_foreground } else { theme().primary }));
        let mut row = view().flex_row().items_center().flex_shrink(1.0).min_w(px(0.0)).ml_2p5().gap_1().child(main);
        if let Some(n) = chip.drop {
            row = row.child(
                pressable()
                    .h(px(size::BTN_SM))
                    .flex_shrink_0()
                    .px_2()
                    .rounded_md()
                    .items_center()
                    .label(format!("Drop the {} lines held outside the Scope", crate::kit::grouped(n)))
                    .test_id("scope-chip-drop")
                    .on_press(move || {
                        crate::filter::scope::drop_outside(w, id);
                    })
                    .child(ui("Drop them now").text_xs().text_color(theme().primary)),
            );
        }
        row
    }))
}
