//! Focus recovery for a list of rows (ui-sdk's createFocusRecovery; ticket ui-behaviors/02).
//!
//! When the focused row of a list leaves, focus goes to the next row still
//! there (in the list's own order, not the element order), else the one
//! before, else nowhere. When that row comes back (Undo of the remove), it
//! gets focus again. A row added or moved while the user types elsewhere
//! never takes focus: only the row that held it does.
//!
//! One [`RowFocus`] per list, made once where the list is built, with the
//! list's keys in order read from its state. Each row's focus target (its ×
//! button, or the row when the row itself takes presses) says so:
//! `.element_ref(&rf.item(&key)).on_focus(rf.on_focus(&key)).on_blur(rf.on_blur(&key))`.
//!
//! Charter note: R13's closed list for `kit/` does not name this. It is here
//! because it knows no feature and no `Ws` (layer L1) and five features use it;
//! it needs an amendment to ADR 0048 (see the ticket).

use nsh_core::element::ElementRef;
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;

/// Runs `f` once the change being made is on screen, with no wait: in the commit after the one that renders it, so
/// the elements it makes have their refs, and the popups it closes have given the focus back. Both commits go out in
/// one batch, so no key comes between. `focus()` right after setting the signal that makes an element does nothing: no
/// element has the ref yet.
///
/// It runs under no owner, as the menu or the palette that asked may be gone by then: `f` reads only what lives as long
/// as the window, or refs (the ref of an element that went does nothing). It runs once: an element made later is not
/// focused.
pub(crate) fn once_shown(f: impl FnOnce() + 'static) {
    Owner::detached().run(|| after_answer(f));
}

/// Gives `el`, made or made again by the change under way (or there already), the keyboard focus.
/// A text field made by the change needs none of this: `auto_focus(true)`.
pub(crate) fn focus_shown(el: ElementRef) {
    once_shown(move || el.focus());
}

/// The key that should take focus now that `removed` left `before` (the order
/// with it) and the list is `after`: the first key after it in `before` that
/// is still in `after`, else the nearest one before it, else none.
pub(crate) fn neighbor<K: PartialEq + Clone>(removed: &K, before: &[K], after: &[K]) -> Option<K> {
    let at = before.iter().position(|k| k == removed)?;
    before[at + 1..].iter().find(|k| after.contains(k)).or_else(|| before[..at].iter().rev().find(|k| after.contains(k))).cloned()
}

struct Inner<K> {
    refs: RefCell<HashMap<K, ElementRef>>,
    focused: RefCell<Option<K>>,
    prev: RefCell<Vec<K>>,
    /// The key that held focus when it left: it gets focus back if it returns.
    back: RefCell<Option<K>>,
}

/// Focus recovery of one list; clone it into the row builders.
pub(crate) struct RowFocus<K: 'static>(Rc<Inner<K>>);

/// A list's hold on the focus of one row's target ([`RowFocus::hold`]), for a kit builder that makes the target itself.
pub(crate) struct Held {
    pub target: ElementRef,
    pub on_focus: Box<dyn Fn()>,
    pub on_blur: Box<dyn Fn()>,
}

impl<K: 'static> Clone for RowFocus<K> {
    fn clone(&self) -> Self {
        RowFocus(self.0.clone())
    }
}

impl<K: Clone + Eq + Hash + 'static> RowFocus<K> {
    /// `order` reads the list's keys in order from its state (tracked: the
    /// recovery runs when they change). Call it once, under the owner of the
    /// list's panel.
    pub(crate) fn new(order: impl Fn() -> Vec<K> + 'static) -> Self {
        let me = RowFocus(Rc::new(Inner { refs: RefCell::default(), focused: RefCell::default(), prev: RefCell::default(), back: RefCell::default() }));
        let run = me.clone();
        effect(move || run.changed(order()));
        me
    }

    /// The ref for `key`'s focus target, made again each time its row is built
    /// (a row built again is a new element).
    pub(crate) fn item(&self, key: &K) -> ElementRef {
        let r = element_ref();
        self.0.refs.borrow_mut().insert(key.clone(), r);
        r
    }

    /// For the target's `.on_focus(..)`: `key` holds focus.
    pub(crate) fn on_focus(&self, key: &K) -> impl Fn() + 'static {
        let (me, key) = (self.clone(), key.clone());
        move || {
            *me.0.back.borrow_mut() = None;
            *me.0.focused.borrow_mut() = Some(key.clone());
        }
    }

    /// For the target's `.on_blur(..)`: focus moved on while the row stays. A row
    /// removed while focused may send no blur: its key stays noted, which is
    /// what the recovery reads.
    pub(crate) fn on_blur(&self, key: &K) -> impl Fn() + 'static {
        let (me, key) = (self.clone(), key.clone());
        move || {
            let mut f = me.0.focused.borrow_mut();
            if f.as_ref() == Some(&key) {
                *f = None;
            }
        }
    }

    /// [`Self::item`], [`Self::on_focus`] and [`Self::on_blur`] of `key` together.
    pub(crate) fn hold(&self, key: &K) -> Held {
        Held { target: self.item(key), on_focus: Box::new(self.on_focus(key)), on_blur: Box::new(self.on_blur(key)) }
    }

    fn changed(&self, now: Vec<K>) {
        let before = self.0.prev.replace(now.clone());
        let held = self.0.focused.borrow().clone();
        if let Some(k) = held.filter(|k| before.contains(k) && !now.contains(k)) {
            *self.0.focused.borrow_mut() = None;
            *self.0.back.borrow_mut() = Some(k.clone());
            if let Some(to) = neighbor(&k, &before, &now) {
                self.focus_later(to);
            }
            return;
        }
        let back = self.0.back.borrow().clone();
        if let Some(k) = back.filter(|k| now.contains(k) && !before.contains(k)) {
            *self.0.back.borrow_mut() = None;
            self.focus_later(k);
        }
    }

    /// After the list is built again: the new row's ref is the one then in `refs`.
    fn focus_later(&self, key: K) {
        let me = self.clone();
        once_shown(move || {
            if let Some(r) = me.0.refs.borrow().get(&key) {
                r.focus();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{focus_shown, neighbor};
    use nsh_core::geometry::{Points, Size};
    use nsh_core::platform::{Environment, Idiom, Os};
    use nsh_core::prelude::*;
    use nsh_engine::EngineConfig;
    use nsh_testing::{Headless, windowed_root};

    fn field(id: &str, r: ElementRef) -> Input {
        let typed = signal(String::new());
        crate::kit::text_input().h(px(20.0)).label(id.to_string()).value(typed).on_change(move |s: &str| typed.set(s.to_string())).element_ref(&r).test_id(id)
    }

    fn button(id: &str, press: impl Fn() + 'static) -> View {
        view().h(px(20.0)).test_id(id).on_press(press).child(text(id.to_string()))
    }

    /// Fields that come late, and what asks for their focus.
    #[component]
    fn Late() -> impl IntoElement {
        let (menu, made, never) = (signal(true), signal(false), signal(false));
        let (here_ref, made_ref, never_ref) = (element_ref(), element_ref(), element_ref());
        view()
            .child(field("here", here_ref))
            .child(button("ask-here", move || focus_shown(here_ref)))
            // As a menu's row: it goes as it is pressed.
            .child(when(move || menu.get(), move || {
                button("make", move || {
                    menu.set(false);
                    made.set(true);
                    focus_shown(made_ref);
                })
            }))
            .child(when(move || made.get(), move || field("made", made_ref)))
            .child(button("ask-never", move || focus_shown(never_ref)))
            .child(button("show-never", move || never.set(true)))
            .child(when(move || never.get(), move || field("never", never_ref)))
    }

    fn start_late() -> Headless {
        let mut config = EngineConfig::new(windowed_root::<Late>());
        config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
        config.viewport = Size { width: Points(400.0), height: Points(400.0) };
        config.environment.window = config.viewport;
        let mut app = Headless::start(config).unwrap();
        app.first_render().unwrap();
        app
    }

    fn typed<'a>(app: &'a Headless, id: &str) -> Option<&'a str> {
        app.screen().input_text(&format!("id:{id}")).unwrap()
    }

    #[test]
    fn a_field_made_by_the_press_takes_the_focus() {
        let mut app = start_late();
        app.press("id:make").unwrap();
        app.press_key("q").unwrap();
        assert_eq!(typed(&app, "made"), Some("q"), "though the button that asked is gone");
        assert_eq!(typed(&app, "here"), Some(""));
    }

    #[test]
    fn a_field_already_there_takes_the_focus() {
        let mut app = start_late();
        app.press("id:ask-here").unwrap();
        app.press_key("q").unwrap();
        assert_eq!(typed(&app, "here"), Some("q"));
    }

    #[test]
    fn an_element_that_did_not_come_is_not_focused_later() {
        let mut app = start_late();
        app.press("id:ask-never").unwrap();
        app.press("id:show-never").unwrap();
        app.press_key("q").unwrap();
        assert_eq!(typed(&app, "never"), Some(""));
    }

    #[test]
    fn the_next_row_still_there_takes_focus() {
        // Remove the first, a middle one, the last, and the only row.
        assert_eq!(neighbor(&1, &[1, 2, 3], &[2, 3]), Some(2));
        assert_eq!(neighbor(&2, &[1, 2, 3], &[1, 3]), Some(3));
        assert_eq!(neighbor(&3, &[1, 2, 3], &[1, 2]), Some(2));
        assert_eq!(neighbor(&1, &[1], &[]), None);
    }

    #[test]
    fn rows_that_left_with_it_are_skipped_and_the_order_is_the_list_s() {
        // 2 and 3 left together: from 2 the next still there is 4.
        assert_eq!(neighbor(&2, &[1, 2, 3, 4], &[1, 4]), Some(4));
        // Nothing after: the one before, skipping what left.
        assert_eq!(neighbor(&4, &[1, 2, 3, 4], &[1, 2]), Some(2));
        // The order is the list's, not the keys' own.
        assert_eq!(neighbor(&9, &[5, 9, 1], &[5, 1]), Some(1));
        // A key that was not in the list has no neighbor.
        assert_eq!(neighbor(&7, &[1, 2], &[1, 2]), None);
    }
}
