//! Drag-to-resize parts: the one drag behind every handle that resizes something
//! (`Drag`), its strip, its pointer over the window, and the guide line.
//!
//! A handle says only what its drag does: what it takes, what a move changes, and
//! what happens when it ends. When it starts, whether it moved, Esc, a drag the
//! system takes over and a handle that goes away while held are the same for all.

use crate::kit::ui;
use crate::size;
use nsh_base::theme;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use nsh_core::{Cursor, TouchEvent, TouchPhase};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// A handle's strip, wide enough to take, and the line in its middle that
/// shows under the pointer and while held.
pub(crate) const HANDLE_W: f32 = 8.0;
pub(crate) const HANDLE_LINE: f32 = 2.0;
/// The guide line that follows the pointer while a handle is held.
const GUIDE_W: f32 = 2.0;
/// How long the pointer rests on a strip before its line shows: a pointer that
/// only passes over lights nothing. Its cursor changes at once.
const LIT_AFTER: Duration = Duration::from_millis(150);
/// A splitter's part less than this away from the size it had is not a change (a click).
const MOVED: f32 = 0.5;

thread_local! {
    /// The pointer's look while a handle is held (there is one pointer).
    static CURSOR: Cell<Option<Signal<Option<Cursor>>>> = const { Cell::new(None) };
}

fn cursor() -> Signal<Option<Cursor>> {
    CURSOR.with(|c| match c.get() {
        Some(s) => s,
        None => {
            let s = signal(None);
            c.set(Some(s));
            s
        }
    })
}

/// Made with the app, so that the pointer's signal outlives every handle.
pub(crate) fn install_drags() {
    CURSOR.with(|c| c.set(Some(signal(None))));
}

/// While a handle is held, its pointer over the whole window (the pointer runs
/// ahead of the handle). Each window with handles has one.
pub(crate) fn drag_cursor() -> impl IntoElement {
    let held = cursor();
    dynamic(move || match held.get() {
        Some(c) => view().absolute().left(px(0.0)).right(px(0.0)).top(px(0.0)).bottom(px(0.0)).cursor(c).test_id("drag-cursor"),
        None => view(),
    })
}

struct Parts {
    cursor: Cursor,
    start: Box<dyn Fn() -> bool>,
    moved: Box<dyn Fn(f32, f32)>,
    end: Box<dyn Fn(bool)>,
    /// Whether it is held; `lit` says so to what draws. A handle that goes away
    /// has lost its signals by the time it is told, so the drag asks the cell.
    held: Cell<bool>,
    lit: Signal<bool>,
    /// Where the pointer went down, in the window.
    from: Cell<(f32, f32)>,
    went: Cell<bool>,
}

/// The drag of one handle. Make it where the handle is built: it ends with it.
#[derive(Clone)]
pub(crate) struct Drag(Rc<Parts>);

impl Drag {
    /// `start` takes what is dragged (false: not now); `moved` hears how far the
    /// pointer is from where it went down, never before it moved; `end` hears
    /// whether what the drag did is kept: it moved and was let go. Not kept (a
    /// click, Esc, taken over by the system, the handle is gone): put it back. When the
    /// handle is gone, so are the signals made with it: `end` reads those with `try_get`.
    pub(crate) fn new(cursor: Cursor, start: impl Fn() -> bool + 'static, moved: impl Fn(f32, f32) + 'static, end: impl Fn(bool) + 'static) -> Drag {
        let drag = Drag(Rc::new(Parts {
            cursor,
            start: Box::new(start),
            moved: Box::new(moved),
            end: Box::new(end),
            held: Cell::new(false),
            lit: signal(false),
            from: Cell::new((0.0, 0.0)),
            went: Cell::new(false),
        }));
        let gone = drag.clone();
        cleanup(move || gone.finish(false));
        drag
    }

    /// Whether it is held (reactive).
    pub(crate) fn held(&self) -> bool {
        self.0.lit.get()
    }

    pub(crate) fn begin(&self) {
        self.finish(false);
        if (self.0.start)() {
            self.0.went.set(false);
            self.0.held.set(true);
            self.0.lit.set(true);
            cursor().set(Some(self.0.cursor));
        }
    }

    /// The pointer is (`dx`, `dy`) from where it went down.
    pub(crate) fn step(&self, dx: f32, dy: f32) {
        if !self.0.held.get() || (!self.0.went.get() && dx == 0.0 && dy == 0.0) {
            return;
        }
        self.0.went.set(true);
        (self.0.moved)(dx, dy);
    }

    /// The drag is over: let go, or not (`end`). Nothing when it is not held.
    pub(crate) fn finish(&self, let_go: bool) {
        if !self.0.held.replace(false) {
            return;
        }
        self.0.lit.try_set(false);
        cursor().set(None);
        (self.0.end)(let_go && self.0.went.get());
    }

    /// Esc while it is held, in the window of the handle and even when a field has
    /// the focus: nothing is kept. A child of the handle.
    pub(crate) fn esc(&self) -> impl IntoElement {
        let (held, drag) = (self.0.lit, self.clone());
        when(move || held.get(), move || {
            let drag = drag.clone();
            on_key_with("escape", KeyOptions { when: When::Always, ..KeyOptions::default() }, move |_| drag.finish(false));
            view().absolute()
        })
    }

    /// `v` is the handle: its touches are the drag.
    pub(crate) fn on(&self, v: View) -> View {
        let drag = self.clone();
        v.child(self.esc()).on_touch(move |e: &TouchEvent| match e.phase {
            TouchPhase::Start => {
                if let Some(p) = e.points.first() {
                    drag.0.from.set((p.page.x.0, p.page.y.0));
                    drag.begin();
                }
            }
            TouchPhase::Move => {
                if let Some(p) = e.points.first() {
                    let (x, y) = drag.0.from.get();
                    drag.step(p.page.x.0 - x, p.page.y.0 - y);
                }
            }
            TouchPhase::End => drag.finish(true),
            TouchPhase::Cancel => drag.finish(false),
        })
    }

    /// Its strip (`strip`), taking the pointer. The caller places it.
    pub(crate) fn strip(&self) -> View {
        let drag = self.clone();
        self.on(strip(move || drag.held()))
    }
}

/// The strip of a handle that resizes sideways: `HANDLE_W` wide over the full
/// height of its parent, the col-resize pointer, and a thin line in its middle
/// (test id `handle-line`) that shows once the pointer rests on it and while
/// `held`. Center it on the divider it moves, so the line lies over that divider
/// and not beside it. The look alone: `Drag::strip`.
pub(crate) fn strip(held: impl Fn() -> bool + 'static) -> View {
    let hover = signal(false);
    // Which stay of the pointer this is: one that ended lights nothing.
    let stay = Rc::new(Cell::new(0u32));
    let left = stay.clone();
    let inset = (HANDLE_W - HANDLE_LINE) / 2.0;
    let line = view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(inset))
        .w(px(HANDLE_LINE))
        .bg(move || if hover.get() || held() { theme().primary } else { rgba(0).into() })
        .test_id("handle-line");
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .w(px(HANDLE_W))
        .cursor(Cursor::ColResize)
        .on_mouse_enter(move |_: &MouseEvent| {
            let now = stay.get().wrapping_add(1);
            stay.set(now);
            let stay = stay.clone();
            set_timeout(LIT_AFTER, move || {
                if stay.get() == now {
                    hover.try_set(true);
                }
            });
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            left.set(left.get().wrapping_add(1));
            hover.set(false);
        })
        .child(line)
}

/// The guide line of a drag: `GUIDE_W` wide, centered at `x` (in the content
/// of the view it covers, which must be `relative`), never taking the pointer,
/// with a label under the header (`label_top` from the top) that says the
/// width it stands for, "N px". The caller shows it only while a drag is held.
pub(crate) fn guide_line(id: &str, x: impl Fn() -> f32 + 'static, label_top: f32, value: impl Fn() -> f32 + 'static) -> View {
    let label = view()
        .absolute()
        .left_1p5()
        .top(px(label_top))
        .h(px(size::text_h(size::BADGE_H)))
        .px_1p5()
        .flex_row()
        .items_center()
        .rounded_md()
        .bg(theme().background)
        .test_id(&format!("{id}-label"))
        .child(ui(move || SharedString::from(format!("{} px", value().round() as i64))).text_xs().text_color(theme().primary));
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(move || Length::from(px(x() - GUIDE_W / 2.0)))
        .w(px(GUIDE_W))
        .bg(theme().primary)
        .pointer_events(PointerEvents::None)
        .test_id(id)
        .child(label)
}

/// The drag of a splitter: a divider that sets the size of the part beside it. Only `guide` moves, so
/// nothing is drawn again until it is let go; the caller shows its `guide_line` while `held` says
/// something is. `take` gives what is held and the size the part has, `to` where the pointer, `dx` from
/// where it went down, puts it from that size, and `done` the size to keep: not for a click, Esc, or a
/// splitter gone while held.
pub(crate) fn split_drag<H: Copy + PartialEq + 'static>(
    held: Signal<Option<H>>,
    guide: Signal<f32>,
    take: impl Fn() -> (H, f32) + 'static,
    to: impl Fn(H, f32, f32) -> f32 + 'static,
    done: impl Fn(H, f32) + 'static,
) -> Drag {
    let start = Rc::new(Cell::new(0.0f32));
    let (moving, ending) = (start.clone(), start.clone());
    Drag::new(
        Cursor::ColResize,
        move || {
            let (what, size) = take();
            start.set(size);
            guide.set(size);
            held.set(Some(what));
            true
        },
        move |dx, _| {
            let Some(what) = held.get_untracked() else { return };
            let now = to(what, moving.get(), dx);
            if guide.get_untracked() != now {
                guide.set(now);
            }
        },
        move |kept| {
            // The splitter's view may be gone, its signals with it.
            let Some(what) = held.try_get().flatten() else { return };
            held.set(None);
            let now = guide.get_untracked();
            if kept && (now - ending.get()).abs() >= MOVED {
                done(what, now);
            }
        },
    )
}

/// A splitter's strip (`Drag::strip`): a double click on it calls `reset`. The caller places and names it.
pub(crate) fn split_strip(drag: &Drag, reset: impl Fn() + 'static) -> View {
    drag.strip().on_press(move |e: &PressEvent| {
        if e.clicks == 2 {
            reset();
        }
    })
}
