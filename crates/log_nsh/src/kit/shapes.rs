//! Small shapes: icons, separators, dots, bars, list rows, key caps, the loading bar, title rows.

use nsh_base::{progress as base_progress, theme};
use nsh_core::element::{ComponentBuilder, ImageSrc, svg};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use crate::kit::focus_ring;
use crate::kit::mono;
use crate::kit::no_ground;
use crate::kit::pressable;
use crate::kit::sp;
use crate::kit::ui;
use crate::kit::{shortcut_label, stroke_keys};
use crate::size;

/// A stroked Lucide icon (24×24 box, stroke 2), in the element's text color.
/// `src` is an `ic` constant, or a closure or signal giving one.
pub(crate) fn icon(src: impl IntoReactive<ImageSrc>, size: f32) -> nsh_core::element::Svg {
    nsh_icon::icon(src).w(px(size)).h(px(size)).flex_none()
}

/// The app's logo, the OLUI mark (`docs/brand/olui-final`, cut to its drawing), `width` wide: its own colors in
/// every Theme.
pub(crate) fn brand_mark(width: f32) -> nsh_core::element::Svg {
    svg(ImageSrc::svg_markup(include_str!("../../assets/brand/olui.svg"))).w(px(width)).h(px(width * 38.0 / 56.0)).flex_none()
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

/// A thin line across a list, between two groups of its rows.
pub(crate) fn hsep() -> View {
    view().h(px(1.0)).w_full().flex_none().bg(theme().cell_line())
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
    small_bar_style(nsh_base::toolbar(), top_border)
}

/// A 28 pt small bar (status bar, dock header or footer, target or break strip),
/// with a 1 pt top (`top_border == true`) or bottom (`false`) line in `LINE`. A foot, with its line on top, is on
/// the muted ground; a head is on the dock's.
pub(crate) fn small_bar(top_border: bool) -> View {
    small_bar_style(view(), top_border)
}

/// The look of [`small_bar`], for any element that is one.
fn small_bar_style<E: Styled>(v: E, top_border: bool) -> E {
    let v = v.h(px(size::text_h(size::SMALL_BAR_H))).flex_none().flex_row().items_center().px_2();
    let v = if top_border { v.gap_1().bg(theme().muted).border_t(px(1.0)) } else { v.gap_1p5().bg(theme().sidebar).border_b(px(1.0)) };
    v.border_color(theme().border)
}

/// `part` (a group of controls) with a line in the error color around it while `on`. The line lies
/// outside the part and takes no room, so nothing moves when it shows.
pub(crate) fn error_outline(part: View, on: impl Fn() -> bool + 'static) -> View {
    part.rounded_md().outline(px(1.0)).outline_offset(px(sp::XXS)).outline_color(move || if on() { theme().error_edge() } else { no_ground() })
}

/// A keyboard shortcut (`mod+shift+p`, as nsh writes strokes) with one cap per key, as VS Code draws it.
/// Its accessible name is the whole Shortcut (`⇧⌘P`). Menus and tooltips name keys in plain text.
pub(crate) fn key_caps(stroke: &str) -> View {
    let platform = log_core::files::picker::Platform::current();
    let caps = stroke_keys(stroke, platform).into_iter().fold(view().flex_none().flex_row().items_center().gap_0p5(), |v, key| {
        v.child(
            view()
                .h(px(size::text_h(size::KEY_CAP)))
                .min_w(px(size::KEY_CAP))
                .flex_row()
                .items_center()
                .justify_center()
                .px_1()
                .rounded_sm()
                .border_1()
                .border_color(theme().border)
                .bg(theme().sidebar)
                .child(ui(key).text_color(theme().foreground)),
        )
    });
    let name = SharedString::from(shortcut_label(stroke, platform));
    caps.label(name)
}

/// The key of a row, written plain and faint beside its label, so a list of rows stays quiet.
pub(crate) fn key_hint(keys: impl IntoReactive<SharedString>) -> View {
    view().flex_none().child(mono(keys).text_xs().text_color(theme().faint()))
}

/// A thin loading bar along the bottom edge of its parent (which must be positioned), on an nsh-base `Progress`
/// (progressbar role, value 0–100). `pct` is held to `min..=100` so a started load always shows a sliver;
/// `inset` is the search field's look (a little off both sides, rounded track), otherwise the tab bar's (edge to edge).
/// `id` is the track's test id. nsh's `Progress` has no test id for the indicator, so the old `loading-bar-fill` id is gone.
pub(crate) fn loading_bar(id: &str, pct: u8, min: u8, inset: bool, label: impl Into<SharedString>) -> View {
    live_loading_bar(id, move || pct, min, inset, label.into())
}

/// [`loading_bar`] whose value and label change in place: the bar is not made again as the work goes on.
pub(crate) fn live_loading_bar(id: &str, pct: impl Fn() -> u8 + 'static, min: u8, inset: bool, label: impl IntoReactive<SharedString>) -> View {
    use nsh_core::element::StyleRefinement;
    let track = StyleRefinement::default().size_full().bg(theme().line_soft());
    let track = if inset { track.rounded_xs() } else { track };
    let indicator = StyleRefinement::default().h_full().rounded_xs().bg(theme().primary);
    let bar = ComponentBuilder::accessibility_label(
        base_progress()
            .value(move || f32::from(pct().clamp(min, 100)))
            .absolute()
            .bottom(px(0.0))
            .h_0p5()
            .pointer_events(PointerEvents::None)
            .track_style(move |_| track)
            .indicator_style(move |_| indicator),
        label,
    )
    .test_id(id);
    let bar = if inset { bar.left_1().right_1() } else { bar.left(px(0.0)).right(px(0.0)) };
    // An absolute wrapper over the parent: takes no room in its flex row, and the bar sits on its bottom edge.
    view().absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).bottom(px(0.0)).pointer_events(PointerEvents::None).child(bar)
}

/// The row of column titles over a list (Patterns Tab, Otel Tab): one row high,
/// a soft line under it. Put `sort_title`s in it.
pub(crate) fn titles_row() -> View {
    view().h(px(size::text_h(size::ROW_H))).flex_none().flex_row().items_center().gap_1p5().px_2().border_b(px(1.0)).border_color(theme().line_soft())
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

/// A dock panel's head: its name, a summary, the [`head_picker`](crate::kit::head_picker) of its saved sets, its action.
/// In a narrow dock the picker gives way first, down to its least width; only then is the summary cut.
pub(crate) fn panel_head(name: &'static str, sum: impl IntoReactive<SharedString>, picker: Option<View>, action: Option<View>) -> View {
    head_row(view().child(head_name(name)), sum, picker, action)
}

/// [`panel_head`] whose name says more about the panel: a tooltip the pointer and the keyboard's focus show,
/// and screen readers read after the name. `<id>` is the name's test id.
pub(crate) fn panel_head_hinted(name: &'static str, hint: &'static str, id: &str, sum: impl IntoReactive<SharedString>, picker: Option<View>, action: Option<View>) -> View {
    let name_box = view()
        .flex_none()
        .rounded_sm()
        .focusable(true)
        .focus_visible(focus_ring)
        .label(name)
        .accessibility_description(hint)
        .tooltip(crate::kit::overlay::tip_wrapped(hint))
        .test_id(id)
        .child(head_name(name));
    head_row(name_box, sum, picker, action)
}

fn head_name(name: &'static str) -> Text {
    ui(name).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground)
}

fn head_row(name: View, sum: impl IntoReactive<SharedString>, picker: Option<View>, action: Option<View>) -> View {
    let mut h = view()
        .h(px(size::text_h(size::TAB_BAR_H)))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .px_2p5()
        .border_b(px(1.0))
        .border_color(theme().cell_line())
        .test_id("panel-head")
        .child(name)
        .child(ui(sum).flex_grow(1.0).flex_shrink(1.0).min_w(px(0.0)).truncate().text_xs().text_color(theme().faint()).test_id("panel-sum"));
    if let Some(p) = picker {
        h = h.child(p);
    }
    if let Some(a) = action {
        h = h.child(a.flex_none());
    }
    h
}

/// What stands under a [`panel_head`]: the blocks of the panel, each [`InDock::in_dock`]. The first one starts the
/// panel's side margin (10 pt) under the head: this room and the block's own.
pub(crate) fn dock_body() -> View {
    view().pt_1().pb_2p5().test_id("panel-body")
}

/// A block of a [`dock_body`]: the side margins and the room over it that every dock panel has. The room is the
/// block's, not a gap of the body, so that a part with nothing to show takes none.
pub(crate) trait InDock: Styled + Sized {
    fn in_dock(self) -> Self {
        self.mx_2p5().mt_1p5()
    }
}

impl<E: Styled> InDock for E {}

/// The color a rule or highlight paints with, beside its text. A state is a [`dot`].
pub(crate) fn color_mark(color: impl Into<AdaptiveColor>) -> View {
    view().w(px(size::ICON_SM)).h(px(size::ICON_SM)).rounded_sm().flex_none().bg(color.into())
}

/// Where a dragged row would land: a line along the top or bottom (`below`) edge of the row, which must be
/// its parent.
pub(crate) fn drop_line(below: bool) -> View {
    let line = view().absolute().left_1().right_1().h_0p5().bg(theme().primary);
    if below { line.bottom(px(0.0)) } else { line.top(px(0.0)) }
}

/// Where a dragged tab would land: a line along the left (`after` false) or right edge of the tab, which must be
/// its parent.
pub(crate) fn drop_edge(after: bool) -> View {
    let line = view().absolute().top(px(0.0)).bottom(px(0.0)).w_0p5().bg(theme().primary);
    if after { line.right(px(0.0)) } else { line.left(px(0.0)) }
}

/// The faded edge of a row that is cut off there (`after`: its right edge), with more behind it: `ground` is what the row
/// stands on. It lies over the row and must be a child of the row's own parent. As narrow as a tab's inset, so
/// it covers no name.
pub(crate) fn edge_fade(after: bool, ground: AdaptiveColor) -> View {
    let v = view().absolute().top(px(0.0)).bottom(px(0.0)).w_2().gradient_from(ground).gradient_to(ground.opacity(0.0));
    if after { v.right(px(0.0)).bg_linear_to_l() } else { v.left(px(0.0)).bg_linear_to_r() }
}

/// What follows the pointer while something is dragged: `content`, and any more children, in a row.
pub(crate) fn drag_card(content: impl IntoElement) -> View {
    view()
        .h(px(size::text_h(size::ROW_H)))
        .flex_row()
        .items_center()
        .gap_1p5()
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(theme().primary)
        .bg(theme().background)
        .child(content)
}
