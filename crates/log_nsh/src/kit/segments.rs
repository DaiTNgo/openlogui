//! The segmented choice on nsh-base `RadioGroup`: exactly one of the segments is on.

use nsh_base::{radio, radio_group, theme};
use nsh_core::element::{ComponentBuilder, IntoProp};
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;
use std::rc::Rc;
use crate::kit::alpha;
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
    value: T,
    label: SharedString,
    id: String,
    why_off: Option<SharedString>,
}

/// The choice `value`, shown as `label`.
pub(crate) fn segment<T>(value: T, label: impl Into<SharedString>, id: impl AsRef<str>) -> Segment<T> {
    Segment { value, label: label.into(), id: id.as_ref().to_string(), why_off: None }
}
impl<T> Segment<T> {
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
}

/// A segmented choice; `name` is what screen readers call the set. Medium until told otherwise.
/// Tab enters at the chosen segment and Left/Right move the choice (a disabled one is skipped).
pub(crate) fn segments<T: Clone + PartialEq + 'static>(name: impl IntoReactive<SharedString>, items: Vec<Segment<T>>) -> Segments<T> {
    Segments { name: name.into_reactive(), items, value: None, size: SegSize::Medium }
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

    pub(crate) fn on_change(self, on_change: impl Fn(T) + 'static) -> View {
        let Segments { name, items, value: chosen, size } = self;
        let on_change = Rc::new(on_change);
        let cells = items.into_iter().map(|item| {
            let Segment { value, label, id, why_off } = item;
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
            cell(size, label, id, on, pick, said, why_off)
        });
        track(name, cells.collect())
    }
}

/// One radio of the track: `BG` ground and `FG` text when on, [`no_ground`] and `MUTED` when off,
/// one font weight in both states so neighbours never shift (ticket 25). Without `pick` it is disabled.
fn cell(
    seg: SegSize,
    label: SharedString,
    id: String,
    on: Rc<dyn Fn() -> bool>,
    pick: Option<Rc<dyn Fn()>>,
    said: SharedString,
    why_off: Option<SharedString>,
) -> View {
    let (height, pad_x) = match seg {
        SegSize::Small => (size::BTN_SM, sp::LG),
        SegSize::Medium => (size::BTN, sp::XL),
    };
    let (on_bg, on_fg, on_checked) = (on.clone(), on.clone(), on);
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
            .focus_visible(|s| s.bg(theme().accent))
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
    }
    let mut cell = view().h(px(height)).flex_none().flex_row().child(r);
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
