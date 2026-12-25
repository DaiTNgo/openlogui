//! The view bar: Search, Go to time and the Live buttons. As the bar narrows they give way in the
//! tiers of `kit/bar_tier.rs`, by the bar's own width (ADR-0050): Copy as file and Terminal become icons, ⋯ drops its count (under Full),
//! Go to time an icon that opens its field (under Medium), the gaps narrow (under Narrow). Search
//! shrinks last: a short field drops its icon, History and Regex, and keeps ↑ ↓ and the count.

use log_core::keymap::{Command, Keymap};
use nsh_base::{theme, toolbar, ToolbarElement};
use nsh_icon_lucide::Lucide;
use crate::files::reading::{fmt_clock, GoTo};
use crate::kit::*;
use crate::kit::Appearance;
use crate::ws::*;
use nsh_core::element::ComponentBuilder;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::search::{Bad, Compiled};
use std::rc::Rc;
use std::sync::Arc;

/// Go to time's width: room for `2026-12-08 10:42:07`.
const GO_TO_W: f32 = 186.0;
/// The least Go to time gets: it gives way, before the live buttons go under the right dock.
const GO_TO_MIN_W: f32 = 120.0;
/// The least Search gets above the last tier: what stands beside it still fits at each tier's least width.
const SEARCH_MIN_W: f32 = 240.0;
/// A Search field narrower than this drops its icon, History and Regex, for room to type.
const SEARCH_SPARE_W: f32 = 230.0;
/// The Search History list's width.
const HISTORY_W: f32 = 420.0;

/// Not `kit::field`: the box also holds the paint under the text and buttons.
/// A field's box: `FIELD_INSET` on both ends, so the leading icon's slot and
/// the last button sit the same distance from the border.
fn field_frame() -> View {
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

/// Shift+Enter as the running platform writes it: `⇧↩` on macOS,
/// `Shift+Enter` on Windows and Linux.
fn shift_enter() -> String {
    crate::kit::shortcut_label("shift+enter", crate::files::paths::Platform::current())
}

/// A button inside a field whose mark is a key name (`↑ ↓ ↵`): text, not an Icon.
/// `face()`: a Tab stop of its own, not one of the View Bar's toolbar items.
fn field_btn(glyph: &'static str, id: &'static str, name: &'static str, keys: (ReadSignal<Keymap>, Command), press: impl Fn() + 'static) -> View {
    btn(glyph, id).appearance(Appearance::Subtle).tone(BtnTone::Neutral).box_size(size::BTN_SM).name(name).command(keys.0, keys.1).face().on_press(press)
}

/// Go to time, right of Search: jumps to the first line at or after a moment. While `compact`, an icon that
/// opens the field over what stands beside it, so nothing is pushed. The field is one element in every form, so
/// its text and the keyboard focus stay through a tier change, and `focus()` on it (⌃G) opens it.
/// `bar_w`: the view bar's width, to keep the open field inside it.
fn go_to_field(w: Ws, compact: Memo<bool>, bar_w: Signal<f32>) -> View {
    let (gt_q, gt_field) = (w.vw.gt_q, w.gt_field);
    let focused = signal(false);
    // Where the slot starts in the bar.
    let slot_x = signal(0.0_f32);
    let open = computed(move || compact.get() && focused.get());
    let closed = computed(move || compact.get() && !focused.get());
    // Whether what was typed was sent, and not edited since.
    let sent = signal(false);
    // Why Enter went nowhere: under the field until the text changes.
    let refused = signal(None::<String>);
    let frame_ref = element_ref();
    // Enter, or ↵: Go to Time's Command with what was typed (one way to go there).
    let go_to_time = move || {
        let cx = crate::command::ctx::Ctx::shown(w).with_args(serde_json::json!({ "time": gt_q.get_untracked() }));
        sent.set(true);
        match super::nav::go_to_time(&cx) {
            Err(why) if !gt_q.with_untracked(|q| q.trim().is_empty()) => {
                refused.set(Some(why));
                gt_field.focus();
            }
            _ => gt_field.blur(),
        }
    };
    // A jump empties the field, later: the compact one then closes.
    effect(move || {
        if gt_q.with(String::is_empty) && sent.get_untracked() {
            sent.set(false);
            if compact.get_untracked() {
                gt_field.blur();
            }
        }
    });
    let gt_read = move || crate::view::actions::gt_read(w);
    let gt_target = move || crate::view::actions::gt_target(w);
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
            GoTo::Empty => format!("{} — the first line at or after it. 10:42, 10:42:07, 2026-12-08 10:42, -15m", w.palette.named("Go to time", log_core::keymap::Command::GoToTime)),
            GoTo::Bad => "Not a time: try 10:42, 10:42:07, 2026-12-08 10:42 or -15m".to_string(),
            GoTo::At(t) if gt_target().is_some() => format!("Enter goes to the first line at or after {}", fmt_clock(t)),
            GoTo::At(_) => format!("Outside this view: it spans {spans}"),
        })
    };
    // For the "↵" button below, as memos: the button is not made again on each keystroke
    // (`has` flips once) nor on each Live batch (`gt_target` reads the counts).
    let typed = computed(has);
    let ok = computed(move || gt_target().is_some());
    let field = field_frame()
        .absolute()
        .top(px(0.0))
        // Opened, it starts at its slot, or further left where that would pass the bar's end.
        .left(move || Length::from(px(if open.get() { (bar_w.get() - sp::LG - GO_TO_W - slot_x.get()).min(0.0) } else { 0.0 })))
        .w(move || match (compact.get(), open.get()) {
            (false, _) => Length::from(relative(1.0)),
            (true, true) => Length::from(px(GO_TO_W)),
            (true, false) => Length::from(px(size::BTN)),
        })
        .overflow_hidden()
        .opacity(move || if closed.get() { 0.0 } else { 1.0_f32 })
        .pointer_events(move || if closed.get() { PointerEvents::None } else { PointerEvents::Auto })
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
        .element_ref(&frame_ref)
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
            bare_field()
                .font_family(crate::kit::mono_family())
                .placeholder("Go to time")
                .label("Go to time")
                .value(gt_q)
                .on_change(move |s: &str| {
                    sent.set(false);
                    refused.set(None);
                    gt_q.set(s.to_string());
                })
                .on_submit(move |_: &str| go_to_time())
                // Refused, the focus stays; gone there, `go_to_time` lets it go.
                .submit_behavior(nsh_core::SubmitBehavior::Submit)
                .on_focus(move || focused.set(true))
                .on_blur(move || focused.set(false))
                .element_ref(&gt_field)
                // Closed, the frame is no wider than the icon, which left the input no width: nsh
                // gives a view with no area no keyboard focus, so `focus()` would not open it.
                .min_w(px(1.0))
                .test_id("go-to-time-input"),
        )
        .child(dynamic(move || {
            if typed.get() {
                let ok = ok.get();
                let tone = if ok { BtnTone::Accent } else { BtnTone::Danger };
                // Compact, a press must not take the focus: the field would close under it.
                let go = btn("↵", "go-to-time-go").appearance(Appearance::Subtle).tone(tone).box_size(size::BTN_SM).name("Go to time");
                let go = if compact.get() { go.no_focus() } else { go };
                go.face().on_press(go_to_time).opacity(if ok { 1.0 } else { alpha::INACTIVE })
            } else {
                // A `BTN_SM`-high slot, the key cap in its middle: its edge as far
                // from the border as the clock's stroke at the other end.
                let slot = view()
                    .h(px(size::BTN_SM))
                    .flex_none()
                    .flex_row()
                    .items_center()
                    .px(px((size::BTN_SM - size::ICON) / 2.0));
                let key = w.palette.shortcut(log_core::keymap::Command::GoToTime);
                if key.is_empty() { slot } else { slot.child(key_cap(key)) }
            }
        }))
        // Escape closes the opened field.
        .child(when(move || open.get(), move || {
            let keys = KeyOptions { when: When::Always, over_focused: nsh_core::keymap::OverFocused::Always, ..KeyOptions::default() };
            on_key_with("escape", keys, move |_| gt_field.blur());
            view()
        }));
    // The icon of the compact form, in the accent while a typed time waits in the field.
    let icon_btn = dynamic(move || {
        if !closed.get() {
            return view();
        }
        let name = w.palette.named("Go to time", log_core::keymap::Command::GoToTime);
        ibtn(Lucide::Clock, name, "go-to-time-open")
            .size(BtnSize::Medium)
            .icon_color(if typed.get() { theme().primary } else { theme().muted_foreground })
            // The field is the Tab stop: it opens when it gets the focus.
            .no_focus()
            .on_press(move || gt_field.focus())
    });
    view()
        .relative()
        .flex_row()
        .items_center()
        .h(px(size::FIELD_H))
        .w(move || Length::from(px(if compact.get() { size::BTN } else { GO_TO_W })))
        .min_w(move || Length::from(px(if compact.get() { size::BTN } else { GO_TO_MIN_W })))
        .flex_shrink(1.0)
        .z_index(move || i32::from(open.get()))
        .on_layout(move |b: &Bounds<Points>| slot_x.set(b.origin.x.0))
        .test_id("go-to-time-slot")
        .child(icon_btn)
        .child(when(move || focused.get() && refused.with(|r| r.is_some()), move || {
            crate::kit::overlay::hint_at(&frame_ref, "go-to-time-refused", refused.get_untracked().unwrap_or_default(), move || refused.set(None))
        }))
        .child(field)
}

/// What a Search-like field binds to: Search's signals or Focus Find's. The
/// look is one (`query_field`); only what it reads and what its buttons do
/// differ.
pub(crate) struct QueryField {
    /// The field's text, its Regex switch, and why the text is no valid search.
    pub text: Signal<String>,
    pub regex: Signal<bool>,
    pub error: ReadSignal<Option<Bad>>,
    /// The search in use, read tracked: it colors the Phrases while it was
    /// compiled from the very text in the field.
    pub compiled: Rc<dyn Fn() -> Option<Arc<Compiled>>>,
    /// The colors' name in tests.
    pub paint_id: &'static str,
    /// The tooltip: the error's message while the text is wrong.
    pub tip: Rc<dyn Fn() -> SharedString>,
    /// What the arrows do (`true`: the next one).
    pub step: Rc<dyn Fn(bool)>,
    /// For the Shortcuts the buttons say.
    pub keymap: ReadSignal<Keymap>,
    pub prev_label: &'static str,
    pub next_label: &'static str,
    pub prev_id: &'static str,
    pub next_id: &'static str,
    pub regex_label: &'static str,
    /// The Command of the Regex switch; Focus Find's has none.
    pub regex_command: Option<Command>,
    pub regex_id: &'static str,
    /// Optional determinate loading progress (`Some(0..=100)`) drawn as a bottom bar.
    pub loading: ReadSignal<Option<u8>>,
    pub loading_id: &'static str,
}

/// Room the input keeps at its end for the caret: a text within this of the box's width already scrolls.
const CARET_ROOM: f32 = 4.0;

/// A button of a field that steps to the previous or the next one.
fn arrow_btn(glyph: &'static str, label: &'static str, id: &'static str, keymap: ReadSignal<Keymap>, step: Rc<dyn Fn(bool)>, forward: bool) -> View {
    let command = if forward { log_core::keymap::Command::NextMatch } else { log_core::keymap::Command::PrevMatch };
    field_btn(glyph, id, label, (keymap, command), move || step(forward))
}

/// The look of Search, for Search and for Focus Find alike: the field's box
/// (red edge while the text is wrong, the accent ring while Regex is on), the
/// search icon, `input` with each Phrase in its color written over it and the wrong
/// part underlined (neither once the text is wider than the field), the error as the tooltip, then `count` (if any), ↑ ↓,
/// `history` (the clock) and Regex. The caller sizes the field, names it
/// (`element_ref`, `test_id`) and adds its History list.
pub(crate) fn query_field(q: QueryField, input: impl IntoElement, count: Option<Text>, history: View, arrows: Memo<bool>) -> View {
    query_field_sized(q, input, count, history, computed(|| false), arrows)
}

/// [`query_field`] that, while `short`, drops its icon and its Regex button (kept while Regex is on, to switch
/// it off). ↑ ↓ show only while `arrows`.
fn query_field_sized(q: QueryField, input: impl IntoElement, count: Option<Text>, history: View, short: Memo<bool>, arrows: Memo<bool>) -> View {
    let QueryField { text: query, regex, error, compiled, paint_id, tip, step, prev_label, next_label, prev_id, next_id, regex_label, regex_id, loading, loading_id, keymap, regex_command } = q;
    let bad = move || error.with(|e| e.is_some());
    // The input scrolls a text wider than its box by itself and says nothing of how far: no colors then.
    let (box_w, text_w) = (signal(0.0f32), signal(0.0f32));
    let fits = computed(move || text_w.get() <= box_w.get() - CARET_ROOM);
    // The text again, over the input: each Phrase in its color, the wrong part underlined.
    let paint = dynamic(move || {
        let q = query.get();
        // The search compiled from this text (the install of the field sets
        // it in the same effect run): reused, never compiled again here.
        let compiled = compiled();
        let fits = fits.get();
        let segs = crate::search::field_segments(&crate::kit::tokens::Palette::now(), &q, regex.get(), error.get().as_ref(), compiled.as_deref());
        let mut t = mono("").text_sm().text_color(rgba(0)).whitespace_nowrap();
        for (r, color, ud) in segs {
            let mut s = text(SharedString::from(q[r].to_string()));
            if let Some(c) = color.filter(|_| fits) {
                s = s.text_color(rgb(c));
            }
            if ud && fits {
                s = s
                    .underline()
                    .text_decoration_wavy()
                    .text_decoration_color(theme().destructive)
                    .test_id("search-wrong");
            }
            t = t.child(s);
        }
        view().flex_row().child(view().flex_none().child(t).on_layout(move |b: &Bounds<Points>| text_w.set(b.size.width.0)).test_id(paint_id))
    });
    let paint = view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(paint);
    let mut f = field_frame()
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
        .child(dynamic(move || {
            if short.get() {
                return view();
            }
            lead_slot(icon(Lucide::Search, size::ICON).text_color(move || if bad() { theme().destructive } else { theme().muted_foreground }))
        }))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .relative()
                .justify_center()
                // A long word with no space runs past the box: clip it so it does not paint over the count.
                .overflow_hidden()
                .on_layout(move |b: &Bounds<Points>| box_w.set(b.size.width.0))
                .child(input)
                .child(paint),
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
            .child(dynamic(move || {
                if !arrows.get() {
                    return view();
                }
                view()
                    .flex_row()
                    .items_center()
                    .gap_0p5()
                    .child(arrow_btn("↑", prev_label, prev_id, keymap, step.clone(), false))
                    .child(arrow_btn("↓", next_label, next_id, keymap, step.clone(), true))
            }))
            .child(history)
            .child(dynamic(move || {
                if short.get() && !regex.get() {
                    return view();
                }
                let b = btn(".*", regex_id)
                    .mono()
                    .appearance(Appearance::Subtle)
                    .box_size(size::BTN_SM)
                    .name(regex_label)
                    .tip(regex_label)
                    .checked(move || regex.get());
                match regex_command {
                    Some(c) => b.command(keymap, c),
                    None => b,
                }
                .on_press(move || regex.set(!regex.get_untracked()))
            })),
    )
    .child(dynamic(move || {
        let Some(pct) = loading.get() else {
            return view().absolute().pointer_events(PointerEvents::None);
        };
        crate::kit::loading_bar(loading_id, pct, 8, true, "Loading")
    }))
}

/// Search, left of Go to time: a Search Expression (or one regex with `.*`); red edge
/// while it is wrong, the Matches of the last valid Search staying. ↑↓, Enter and ⇧Enter move between
/// the Matches. The clock before `.*` opens its Search History.
fn search_field(w: Ws, tight: Memo<bool>) -> View {
    use crate::search::history::{self, Which};
    let search = w.search;
    let (regex, query) = (search.regex_binding(), search.query_binding());
    let me = element_ref();
    let step: Rc<dyn Fn(bool)> = Rc::new(move |forward: bool| {
        let _ = crate::search::step(&crate::command::ctx::Ctx::shown(w), forward);
    });
    let tip = move || {
        let shift_enter = shift_enter();
        SharedString::from(match search.error().get() {
            Some(b) => b.message,
            None => {
                let said = if regex.get() {
                    format!("Search — one regex over the whole line. ↑↓ or Enter / {shift_enter} for the next / previous match")
                } else {
                    format!("Search — && and || combine, ( ) group, \"quotes\" keep a phrase. ↑↓ or Enter / {shift_enter} for the next / previous match")
                };
                crate::kit::keyed(&said, &w.palette.shortcut(log_core::keymap::Command::ToggleSearch))
            }
        })
    };
    let on_enter = step.clone();
    // Not a kit field: its text lies over `query_field`'s paint, so font and size must match it.
    let field_input = crate::kit::text_input()
        .font_family(crate::kit::mono_family())
        .text_sm()
        .placeholder(move || {
            if regex.get() {
                "Regex — timeout|refused".to_string()
            } else {
                "Search — && and ||".to_string()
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
        .on_focus(move || {
            search.set_focused(true);
            w.fp.search_used();
        })
        .on_blur(move || {
            search.set_focused(false);
            history::note(w, Which::Search);
        })
        .element_ref(&search.field())
        .test_id("search");
    let count = mono(move || SharedString::from(crate::search::position(w).unwrap_or_default()))
        .text_xs()
        .text_color(move || theme().muted_foreground)
        .test_id("search-count");
    let q = QueryField {
        text: query,
        regex,
        error: search.error(),
        compiled: Rc::new(move || search.found().with(|m| m.compiled.clone())),
        paint_id: "search-paint",
        tip: Rc::new(tip),
        step,
        keymap: w.palette.keymap(),
        prev_label: "Previous match",
        next_label: "Next match",
        prev_id: "search-prev",
        next_id: "search-next",
        regex_label: "Regex",
        regex_command: Some(log_core::keymap::Command::ToggleRegex),
        regex_id: "regex",
        loading: search.progress(),
        loading_id: "search-loading",
    };
    // Short by the field's own width: its basis is 0 and its least width is set, so what it holds cannot
    // change the width it is read from.
    let width = signal(f32::INFINITY);
    let short = computed(move || width.get() < SEARCH_SPARE_W);
    let history_btn = view().flex_none().child(history::control(w, Which::Search, me, HISTORY_W, move || short.get()));
    // ↑ ↓ only while there is a Search to step through.
    let searching = computed(move || !query.get().is_empty());
    query_field_sized(q, field_input, Some(count), history_btn, short, searching)
        .flex_1()
        .min_w(move || Length::from(px(if tight.get() { 0.0 } else { SEARCH_MIN_W })))
        .on_layout(move |b: &Bounds<Points>| width.set(b.size.width.0))
        .element_ref(&me)
        .test_id("search-field")
}

/// No `gap` between the parts: each brings its own `sp::LG` on its left (`sp::XS` in the last tier). The
/// live buttons' holder keeps its room on a tab that is not live (empty), so
/// Search and Go to time do not move on a tab switch (ticket 15).
pub fn view_bar(w: Ws) -> ToolbarElement {
    // An nsh-base `Toolbar` (WAI-ARIA toolbar pattern, ticket reuse-review/10): one Tab stop for the
    // buttons inside it, arrows and Home/End between them. The Search and Go to time fields keep their
    // own Tab stops and text keys; the chips made of `pressable()` views are not items of it (they stay
    // stops of their own).
    let width = BarWidth::new(computed(|| false));
    let bar_w = signal(f32::INFINITY);
    let icons = width.below(BarTier::Full);
    let no_go_to = width.below(BarTier::Medium);
    let tight = width.below(BarTier::Narrow);
    let gap = move || Length::from(px(if tight.get() { sp::XS } else { sp::LG }));
    let bar = toolbar()
        .accessibility_label("View Bar")
        .h(px(size::BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .min_w(px(0.0))
        .px(gap)
        .border_b(px(1.0))
        .border_color(theme().line_soft())
        .bg(theme().background)
        .test_id("viewbar")
        // The bar's width comes from its parent, never from its items, so a tier cannot change it.
        .on_layout(move |b: &Bounds<Points>| {
            width.measured(b.size.width.0);
            bar_w.set(b.size.width.0);
        })
        .child(search_field(w, tight))
        .child(go_to_field(w, no_go_to, bar_w).ml(gap))
        .child(crate::live::ui::top_buttons(w, icons, tight));
    // For a harness, which resizes the window and reads the tier here; not said in a release build.
    #[cfg(debug_assertions)]
    let bar = bar.accessibility_value(move || Some(nsh_core::AccessibilityValue { text: Some(format!("{:?}", width.tier()).into()), ..Default::default() }));
    bar
}
