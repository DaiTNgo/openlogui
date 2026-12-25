//! The segmented choice on nsh-base `RadioGroup`: exactly one of the segments is on. A track, or pills that wrap.

use nsh_base::{radio, radio_group, theme};
use nsh_core::element::{ComponentBuilder, IntoProp};
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;
use std::rc::Rc;
use crate::kit::Shape;
use crate::kit::alpha;
use crate::kit::buttons::pill_paint;
use crate::kit::colors;
use crate::kit::focus_ring;
use crate::kit::no_ground;
use crate::kit::sp;
use crate::kit::ui;
use crate::size;

/// How big the segments are: `Small` (`BTN_SM`, pickers, Settings, paste mode)
/// or `Medium` (`BTN`, Device Settings).
#[derive(Clone, Copy)]
pub(crate) enum SegSize {
    Small,
    Medium,
}

/// One choice of [`segments`].
pub(crate) struct Segment<T> {
    pub(super) value: T,
    pub(super) label: SharedString,
    pub(super) id: String,
    pub(super) why_off: Option<SharedString>,
    pub(super) help: Option<SharedString>,
}

/// The choice `value`, shown as `label`.
pub(crate) fn segment<T>(value: T, label: impl Into<SharedString>, id: impl AsRef<str>) -> Segment<T> {
    Segment { value, label: label.into(), id: id.as_ref().to_string(), why_off: None, help: None }
}
impl<T> Segment<T> {
    /// What the choice means: in its tooltip and the description screen readers say.
    pub(crate) fn help(mut self, help: impl Into<SharedString>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Seen but not pickable: dimmed, `why` in its tooltip and said by screen readers.
    pub(crate) fn disabled_because(mut self, why: impl Into<SharedString>) -> Self {
        self.why_off = Some(why.into());
        self
    }
}

/// A segmented choice not yet built: see [`segments`].
pub(crate) struct Segments<T> {
    name: Reactive<SharedString>,
    items: Vec<Segment<T>>,
    value: Option<Reactive<T>>,
    size: SegSize,
    shape: Shape,
}

/// A segmented choice; `name` is what screen readers call the set. Medium until told otherwise.
/// Tab enters at the chosen segment and Left/Right move the choice (a disabled one is skipped).
pub(crate) fn segments<T: Clone + PartialEq + 'static>(name: impl IntoReactive<SharedString>, items: Vec<Segment<T>>) -> Segments<T> {
    Segments { name: name.into_reactive(), items, value: None, size: SegSize::Medium, shape: Shape::Rounded }
}
impl<T: Clone + PartialEq + 'static> Segments<T> {
    /// The chosen one: a value, a signal or a closure.
    pub(crate) fn value<M>(mut self, value: impl IntoProp<T, M>) -> Self {
        self.value = Some(value.into_prop());
        self
    }

    pub(crate) fn size(mut self, size: SegSize) -> Self {
        self.size = size;
        self
    }

    /// `Circular`: no track, each choice a pill of its own, over as many lines as they need. For a list that
    /// grows; `size` does not change a pill.
    pub(crate) fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    pub(crate) fn on_change(self, on_change: impl Fn(T) + 'static) -> View {
        let Segments { name, items, value: chosen, size, shape } = self;
        let on_change = Rc::new(on_change);
        let cells = items.into_iter().map(|item| {
            let Segment { value, label, id, why_off, help } = item;
            let (chosen, mine) = (chosen.clone(), value.clone());
            let on: Rc<dyn Fn() -> bool> = Rc::new(move || chosen.as_ref().is_some_and(|c| c.get() == mine));
            let pick = why_off.is_none().then(|| {
                let on_change = on_change.clone();
                Rc::new(move || on_change(value.clone())) as Rc<dyn Fn()>
            });
            let said = match &why_off {
                Some(why) => SharedString::from(format!("{label}, {why}")),
                None => label.clone(),
            };
            match shape {
                Shape::Rounded => cell(size, label, id, on, pick, said, why_off, help),
                Shape::Circular => pill(label, id, on, pick, said, why_off, help),
            }
        });
        match shape {
            Shape::Rounded => track(name, cells.collect()),
            Shape::Circular => pills(name, cells.collect()),
        }
    }
}

/// One radio of the track: `BG` ground and `FG` text when on, [`no_ground`] and `MUTED` when off,
/// one font weight in both states so neighbours never shift (ticket 25). Without `pick` it is disabled.
#[allow(clippy::too_many_arguments)]
fn cell(
    seg: SegSize,
    label: SharedString,
    id: String,
    on: Rc<dyn Fn() -> bool>,
    pick: Option<Rc<dyn Fn()>>,
    said: SharedString,
    why_off: Option<SharedString>,
    help: Option<SharedString>,
) -> View {
    let (height, pad_x) = match seg {
        SegSize::Small => (size::BTN_SM, sp::LG),
        SegSize::Medium => (size::BTN, sp::XL),
    };
    let (on_bg, on_fg, on_press, on_checked) = (on.clone(), on.clone(), on.clone(), on);
    let off = pick.is_none();
    let mut r = ComponentBuilder::accessibility_label(
        radio()
            .checked(move || on_checked())
            .disabled(off)
            .h_full()
            .flex_row()
            .items_center()
            .justify_center()
            .px(px(pad_x))
            .rounded_sm()
            .cursor_pointer()
            .focus_visible(focus_ring)
            .bg(move || if on_bg() { theme().background } else { no_ground() })
            .test_id(&id)
            .on_change(move |_: &bool| {
                if let Some(p) = &pick {
                    p()
                }
            })
            .child(
                ui(label)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || if on_fg() { theme().foreground } else { theme().muted_foreground }),
            ),
        said,
    );
    if off {
        r = r.opacity(alpha::DISABLED);
    } else {
        r = r.active(move |s| s.bg(move || if on_press() { colors::pressed(theme().background) } else { colors::fg_over(alpha::PRESSED_OVERLAY) }));
    }
    if let Some(help) = help {
        r = ComponentBuilder::accessibility_description(r, help.clone());
        // Off, the tooltip says why it is off.
        if why_off.is_none() {
            r = ComponentBuilder::tooltip(r, crate::kit::overlay::tip_wrapped(help));
        }
    }
    let mut cell = view().h(px(size::text_h(height))).flex_none().flex_row().child(r);
    if let Some(why) = why_off {
        cell = cell.tooltip(crate::kit::overlay::tip(why));
    }
    cell
}

/// The `CHROME` track around the cells, with `sp::XXS` padding and gap.
fn track(name: Reactive<SharedString>, cells: Vec<View>) -> View {
    let mut group = ComponentBuilder::accessibility_label(
        radio_group().axis(Axis::Horizontal).flex_row().p_0p5().gap_0p5().rounded_md().bg(theme().muted),
        name,
    );
    for cell in cells {
        group = group.child(cell);
    }
    view().flex_row().child(group)
}

/// One radio drawn as a `Small`, `Circular`, checkable button: the box keeps the ground and edge, the radio
/// the hover and pressed grounds and the ring of the focus, as `Btn` does. A label wider than the room is cut with …
fn pill(label: SharedString, id: String, on: Rc<dyn Fn() -> bool>, pick: Option<Rc<dyn Fn()>>, said: SharedString, why_off: Option<SharedString>, help: Option<SharedString>) -> View {
    let paint = pill_paint();
    let (bg, on_bg, fg, on_fg, on_edge) = (paint.bg, paint.on_bg, paint.fg, paint.on_fg, paint.on_edge);
    let edge = paint.edge.unwrap_or(AdaptiveColor::TRANSPARENT);
    let (on_box, on_line, on_text, on_checked) = (on.clone(), on.clone(), on.clone(), on);
    let off = pick.is_none();
    let mut r = ComponentBuilder::accessibility_label(
        radio()
            .checked(move || on_checked())
            .disabled(off)
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .min_w(px(0.0))
            .flex_row()
            .items_center()
            .justify_center()
            .px_2()
            .rounded_full()
            // The box around has a 1 pt edge: the ring is around that.
            .focus_visible(|s| focus_ring(s).outline_offset(px(sp::XXS)))
            .test_id(&id)
            .on_change(move |_: &bool| {
                if let Some(p) = &pick {
                    p()
                }
            })
            .child(ui(label).flex_shrink(1.0).min_w(px(0.0)).truncate().text_color(move || if on_text() { on_fg } else { fg })),
        said,
    );
    if !off {
        r = r.cursor_pointer().hover(|s| s.bg(colors::fg_over(alpha::HOVER_OVERLAY))).active(|s| s.bg(colors::fg_over(alpha::PRESSED_OVERLAY)));
    }
    if let Some(help) = help {
        r = ComponentBuilder::accessibility_description(r, help.clone());
        if why_off.is_none() {
            r = ComponentBuilder::tooltip(r, crate::kit::overlay::tip_wrapped(help));
        }
    }
    let mut pill = view()
        .h(px(size::text_h(size::BTN_SM)))
        .flex_row()
        .flex_shrink(1.0)
        .min_w(px(0.0))
        .max_w(relative(1.0))
        .rounded_full()
        .border_1()
        .border_color(move || if on_line() { on_edge } else { edge })
        .bg(move || if on_box() { on_bg } else { bg })
        .child(r);
    if off {
        pill = pill.opacity(alpha::DISABLED);
    }
    if let Some(why) = why_off {
        pill = pill.tooltip(crate::kit::overlay::tip(why));
    }
    pill
}

/// The pills, wrapping. No `axis`: they stand in lines, so Up and Down move the choice as Left and Right do.
fn pills(name: Reactive<SharedString>, pills: Vec<View>) -> View {
    let mut group = ComponentBuilder::accessibility_label(
        radio_group().flex_row().flex_wrap().gap(px(sp::XS)).flex_shrink(1.0).min_w(px(0.0)),
        name,
    );
    for pill in pills {
        group = group.child(pill);
    }
    view().flex_row().flex_shrink(1.0).min_w(px(0.0)).child(group)
}
