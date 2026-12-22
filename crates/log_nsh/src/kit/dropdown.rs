//! The dropdown: exactly one of many, shown in a `select_trigger`, picked in an nsh-base `Menu`.

use nsh_base::menu;
use nsh_core::element::IntoProp;
use nsh_core::overlay::{Align, Placement};
use nsh_core::prelude::*;
use std::rc::Rc;
use crate::kit::FieldSize;
use crate::kit::Segment;
use crate::kit::overlay::{menu_choice_row, menu_list, menu_popup_style};
use crate::kit::select_trigger;
use crate::kit::size;
use crate::kit::sp;
use crate::kit::ui;

/// A dropdown not yet built: see [`dropdown`].
pub(crate) struct Dropdown<T> {
    name: SharedString,
    id: String,
    items: Vec<Segment<T>>,
    value: Option<Reactive<T>>,
    width: Option<f32>,
}

/// A choice among more than [`crate::kit::segments`] can stand side by side. `name` is what screen readers call
/// it, `id` its trigger's test id; a segment's id is its row's.
pub(crate) fn dropdown<T: Clone + PartialEq + 'static>(name: impl Into<SharedString>, id: impl AsRef<str>, items: Vec<Segment<T>>) -> Dropdown<T> {
    Dropdown { name: name.into(), id: id.as_ref().to_string(), items, value: None, width: None }
}

impl<T: Clone + PartialEq + 'static> Dropdown<T> {
    /// The chosen one: a value, a signal or a closure.
    pub(crate) fn value<M>(mut self, value: impl IntoProp<T, M>) -> Self {
        self.value = Some(value.into_prop());
        self
    }

    /// The width of the trigger and of its menu.
    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub(crate) fn on_change(self, on_change: impl Fn(T) + 'static) -> View {
        let Dropdown { name, id, items, value: chosen, width } = self;
        let on_change = Rc::new(on_change);
        let items = Rc::new(items);
        let (all, at) = (items.clone(), chosen.clone());
        let label = computed(move || {
            let now = at.as_ref().map(|c| c.get());
            all.iter().find(|i| now.as_ref() == Some(&i.value)).map_or_else(SharedString::default, |i| i.label.clone())
        });
        let trigger = select_trigger(FieldSize::Medium, ui(move || label.get()).min_w(px(0.0)).truncate(), &id, width, || false)
            .role(AccessibilityRole::Button)
            .label(move || SharedString::from(format!("{name}: {}", label.get())));
        // The menu makes its items at each opening, from a copy of what it was given: the region reads the
        // choice then, and when it changes.
        let list_id = format!("{id}-list");
        let list = menu_list(&list_id).child(dynamic(move || {
            let now = chosen.as_ref().map(|c| c.get());
            items.iter().fold(view(), |list, item| {
                let on = now.as_ref() == Some(&item.value);
                let why = item.why_off.clone().unwrap_or_default();
                let (value, on_change) = (item.value.clone(), on_change.clone());
                list.child(menu_choice_row(item.label.clone(), why, on, item.why_off.is_none(), &item.id, move || on_change(value.clone())))
            })
        }));
        view().flex_row().min_w(px(0.0)).child(
            menu()
                .placement(Placement::Bottom)
                .align(Align::Start)
                .offset(Points(sp::XS))
                .popup_style(menu_popup_style(width.unwrap_or(size::NAME_W)))
                .trigger(trigger)
                .child(list),
        )
    }
}
