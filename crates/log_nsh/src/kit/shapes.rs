//! Small shapes: icons, separators, dots, bars, list rows, field boxes, chips, key caps, the loading bar, title rows.

use nsh_base::{progress as base_progress, theme};
use nsh_core::element::{ComponentBuilder, ImageSrc, svg};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::rc::Rc;
use crate::kit::colors;
use crate::kit::mono;
use crate::kit::pressable;
use crate::kit::soft_ground;
use crate::kit::ui;
use crate::size;

/// A stroked Lucide icon (24×24 box, stroke 2), in the element's text color.
/// `src` is an `ic` constant, or a closure or signal giving one.
pub(crate) fn icon(src: impl IntoReactive<ImageSrc>, size: f32) -> nsh_core::element::Svg {
    nsh_icon::icon(src).w(px(size)).h(px(size)).flex_none()
}

/// The "more" mark (⋯): three filled dots, `size` points square, larger and
/// clearer than a stroked path would draw them.
pub(crate) fn more_dots(size: f32) -> nsh_core::element::Svg {
    const MARKUP: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><g fill="currentColor"><circle cx="3" cy="8" r="1.5"/><circle cx="8" cy="8" r="1.5"/><circle cx="13" cy="8" r="1.5"/></g></svg>"#;
    svg(ImageSrc::svg_markup(MARKUP)).w(px(size)).h(px(size)).flex_none()
}

/// A 1 px vertical separator of the bars.
pub(crate) fn vsep() -> View {
    view().w(px(1.0)).h(px(size::SEP_H)).mx_1p5().bg(theme().sep())
}

pub(crate) fn spacer() -> View {
    view().flex_1()
}

pub(crate) fn dot(color: impl Into<AdaptiveColor>, size: f32) -> View {
    view().w(px(size)).h(px(size)).rounded_full().bg(color.into()).flex_none()
}

/// [`small_bar`] as an nsh-base `Toolbar`: the same look, and its buttons are one Tab stop with arrow keys
/// between them (the status bar's docks and toggles).
pub(crate) fn small_toolbar(top_border: bool) -> nsh_base::ToolbarElement {
    let v = nsh_base::toolbar()
        .h(px(size::SMALL_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .px_2()
        .bg(theme().sidebar);
    let v = if top_border { v.border_t(px(1.0)) } else { v.border_b(px(1.0)) };
    v.border_color(theme().border)
}

/// A 28 pt small bar (status bar, dock header or footer, target or break strip),
/// with a 1 pt top (`top_border == true`) or bottom (`false`) line in `LINE`.
pub(crate) fn small_bar(top_border: bool) -> View {
    let v = view()
        .h(px(size::SMALL_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .px_2()
        .bg(theme().sidebar);
    let v = if top_border { v.border_t(px(1.0)) } else { v.border_b(px(1.0)) };
    v.border_color(theme().border)
}

/// A 26 pt list row across docks, menus and rule lists driven by a signal/closure `selected`: `ACCENT_SOFT`
/// ground when selected, and a hover ground that preserves the selection tint.
pub(crate) fn list_row_on(selected: impl Fn() -> bool + 'static) -> View {
    let selected = Rc::new(selected);
    let (sel_bg, sel_hover) = (selected.clone(), selected);
    view()
        .h(px(size::ROW_H))
        .flex_none()
        .flex_row()
        .items_center()
        .px_2()
        .gap_1p5()
        .cursor_pointer()
        .bg(move || soft_ground(sel_bg()))
        .hover(move |s| {
            s.bg(if sel_hover() {
                colors::hovered(theme().primary_soft())
            } else {
                theme().accent
            })
        })
}

/// A 30 pt text field container matching `view_bar.rs`: `rounded_lg`, 1 pt
/// border (`ACCENT_RING` when `focused`, `LINE` when idle) on `BG`.
pub(crate) fn field_box(focused: bool) -> View {
    view()
        .h(px(size::FIELD_H))
        .flex_row()
        .items_center()
        .gap_1()
        .px_2()
        .rounded_lg()
        .border_1()
        .border_color(if focused { theme().ring } else { theme().border })
        .bg(theme().background)
}

/// Reactive variant of [`field_box`], updating border color without rebuilding child inputs.
pub(crate) fn field_box_on(focused: impl Fn() -> bool + 'static) -> View {
    view()
        .h(px(size::FIELD_H))
        .flex_row()
        .items_center()
        .gap_1()
        .px_2()
        .rounded_lg()
        .border_1()
        .border_color(move || if focused() { theme().ring } else { theme().border })
        .bg(theme().background)
}

/// A compact status or tag chip (`rounded_md`, `px_1p5()`, `text_xs()`) in `fg` on `bg`.
pub(crate) fn chip(text_: impl IntoReactive<SharedString>, fg: impl Into<AdaptiveColor>, bg: impl Into<AdaptiveColor>) -> View {
    view()
        .h(px(size::BADGE_H))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_center()
        .px_1p5()
        .rounded_md()
        .bg(bg.into())
        .child(ui(text_).text_xs().text_color(fg.into()))
}

/// A keyboard shortcut cap (`⌃G`, `⌘⌥1`): `text_xs()` monospace in a 1 pt
/// `LINE` bordered `rounded_sm` box on `DOCK`.
pub(crate) fn key_cap(keys: impl IntoReactive<SharedString>) -> View {
    view()
        .flex_none()
        .flex_row()
        .items_center()
        .px_1()
        .py(px(1.0))
        .rounded_sm()
        .border_1()
        .border_color(theme().border)
        .bg(theme().sidebar)
        .child(mono(keys).text_xs().text_color(theme().muted_foreground))
}

/// A thin loading bar along the bottom edge of its parent (which must be positioned), on an nsh-base `Progress`
/// (progressbar role, value 0–100). `pct` is held to `min..=100` so a started load always shows a sliver;
/// `inset` is the search field's look (a little off both sides, rounded track), otherwise the tab bar's (edge to edge).
/// `id` is the track's test id. nsh's `Progress` has no test id for the indicator, so the old `loading-bar-fill` id is gone.
pub(crate) fn loading_bar(id: &str, pct: u8, min: u8, inset: bool, label: impl Into<SharedString>) -> View {
    use nsh_core::element::StyleRefinement;
    let track = StyleRefinement::default().size_full().bg(theme().line_soft());
    let track = if inset { track.rounded_xs() } else { track };
    let indicator = StyleRefinement::default().h_full().rounded_xs().bg(theme().primary);
    let bar = ComponentBuilder::accessibility_label(
        base_progress()
            .value(f32::from(pct.clamp(min, 100)))
            .absolute()
            .bottom(px(0.0))
            .h_0p5()
            .pointer_events(PointerEvents::None)
            .track_style(move |_| track)
            .indicator_style(move |_| indicator),
        label.into(),
    )
    .test_id(id);
    let bar = if inset { bar.left_1().right_1() } else { bar.left(px(0.0)).right(px(0.0)) };
    // An absolute wrapper over the parent: takes no room in its flex row, and the bar sits on its bottom edge.
    view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).bottom(px(0.0)).pointer_events(PointerEvents::None).child(bar)
}

/// The row of column titles over a list (Patterns Tab, Otel Tab): one row high,
/// a soft line under it. Put `sort_title`s in it.
pub(crate) fn titles_row() -> View {
    view().h(px(size::ROW_H)).flex_none().flex_row().items_center().gap_1p5().px_2().border_b(px(1.0)).border_color(theme().line_soft())
}

/// A column title over a list. With `by` it sorts the list by that column (a
/// press sets `sort`, the title in use is primary); without, it is only a
/// label. `width` fixes the column; `None` lets it take what is left.
pub(crate) fn sort_title<S: Copy + PartialEq + 'static>(sort: Signal<S>, label: &'static str, by: Option<S>, width: Option<f32>, id: &'static str) -> View {
    let v = match by {
        Some(by) => pressable()
            .label("Sort by this column")
            .test_id(id)
            .on_press(move || sort.set(by))
            .child(ui(label).text_xs().text_color(move || if sort.get() == by { theme().primary } else { theme().muted_foreground })),
        None => view().child(ui(label).text_xs().text_color(theme().muted_foreground)),
    };
    match width {
        Some(wd) => v.w(px(wd)).flex_none(),
        None => v.flex_1().min_w(px(0.0)),
    }
}

/// A panel's head line: its name, a summary, and an action on the right.
pub(crate) fn panel_head(name: &'static str, sum: impl IntoReactive<SharedString>, action: Option<View>) -> View {
    let mut h = view()
        .h(px(size::TAB_BAR_H))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .pl_3()
        .pr_2()
        .border_b(px(1.0))
        .border_color(theme().cell_line())
        .test_id("panel-head")
        .child(ui(name).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground))
        .child(ui(sum).flex_1().truncate().text_xs().text_color(theme().faint()).test_id("panel-sum"));
    if let Some(a) = action {
        h = h.child(a);
    }
    h
}
