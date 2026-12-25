//! What the tab rows of the window share: keeping the open tab in sight of a row that scrolls
//! ([`InSight`], the top tab bar and the Bottom View), and what a box of tabs that scrolls inside a
//! Bottom View row knows of itself ([`TabStrip`]): whether it cuts tabs off, and at which edge ([`Edges`]);
//! [`Shield`] takes the second click of a double click on a row that just moved.

use crate::bottom::FpTab;
use crate::ws::Ws;
use nsh_core::element::ElementRef;
use nsh_core::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

/// The value a drag from a tab's × or a name being edited carries: no
/// place takes it, so pressing there and moving drags no tab or group (and the
/// press is no click on ×).
pub(super) struct NoDrag;

/// Keeps the shown tab in sight of the tab strip.
#[derive(Clone, Default)]
pub(super) struct InSight {
    /// The shown tab, when it is drawn.
    tab: Rc<Cell<Option<ElementRef>>>,
    /// The box it is in, if that scrolls too: it comes into sight first.
    outer: Rc<Cell<Option<ElementRef>>>,
    /// The strip's width when it was last laid out.
    width: Rc<Cell<f32>>,
}

impl InSight {
    /// No tab shows, until the next [`Self::target`].
    pub(super) fn clear(&self) {
        self.tab.set(None);
        self.outer.set(None);
    }

    /// A ref for the shown tab, being drawn now.
    pub(super) fn target(&self) -> ElementRef {
        let r = element_ref();
        self.set_tab(r);
        r
    }

    fn set_tab(&self, tab: ElementRef) {
        self.tab.set(Some(tab));
    }

    /// The shown tab is in `outer`, a box of a row that scrolls too.
    pub(super) fn set_outer(&self, outer: ElementRef) {
        self.outer.set(Some(outer));
    }

    /// Scrolls the strip to the shown tab on the next tick, once the tabs
    /// are drawn again with the new shown tab.
    pub(super) fn reveal_soon(&self) {
        let sight = self.clone();
        set_timeout(Duration::from_millis(16), move || {
            for r in [sight.outer.get(), sight.tab.get()].into_iter().flatten() {
                r.reveal(nsh_core::RevealOptions::default().horizontal(nsh_core::ScrollAlignment::Nearest).vertical(nsh_core::ScrollAlignment::Nearest).animated(false));
            }
        });
    }

    /// The strip was laid out `width` wide. A new width (a dock, the window,
    /// the status note beside it) can cut the shown tab off: back to it.
    pub(super) fn strip_width(&self, width: f32) {
        if changed(&self.width, width) {
            self.reveal_soon();
        }
    }
}

/// Whether `now` is another width than the last one in `last`, which it takes over.
pub(super) fn changed(last: &Cell<f32>, now: f32) -> bool {
    (last.replace(now) - now).abs() > 0.5
}

/// A row that scrolls sideways: its width, its content's, how far it is scrolled, and at which edges it is cut.
#[derive(Clone)]
pub(super) struct Edges {
    view: Rc<Cell<f32>>,
    content: Rc<Cell<f32>>,
    offset: Rc<Cell<f32>>,
    /// Something is cut off at the left edge, at the right one.
    pub(super) cut: Signal<(bool, bool)>,
}

impl Edges {
    fn new() -> Self {
        Edges { view: Rc::default(), content: Rc::default(), offset: Rc::default(), cut: signal((false, false)) }
    }

    pub(super) fn set_view(&self, width: f32) {
        self.view.set(width);
        self.weigh();
    }

    pub(super) fn set_content(&self, width: f32) {
        self.content.set(width);
        self.weigh();
    }

    pub(super) fn set_offset(&self, offset: f32) {
        self.offset.set(offset);
        self.weigh();
    }

    /// Whether what is at `x`, `width` wide, in the content is wholly in sight.
    fn whole(&self, (x, width): (f32, f32)) -> bool {
        let from = self.offset.get();
        x >= from - 0.5 && x + width <= from + self.view.get() + 0.5
    }

    fn weigh(&self) {
        // Tabs closed at the end leave the last offset past it until the row says its own.
        let (view, content) = (self.view.get(), self.content.get());
        let at = self.offset.get().min((content - view).max(0.0));
        let cut = (at > 0.5, at + view < content - 0.5);
        if self.cut.get_untracked() != cut {
            self.cut.set(cut);
        }
    }
}

/// The two edges of a box, 1 pt each.
const EDGES_W: f32 = 2.0;

/// What a box of tabs draws.
#[derive(Clone, PartialEq)]
pub(super) struct Drawn {
    pub(super) group: FpTab,
    /// The number of its open tab, and of all of them (none for a group of one tab).
    pub(super) open: u32,
    pub(super) tabs: Vec<u32>,
}

impl Drawn {
    /// After `before`, no other tab was opened and none was made: some may have closed.
    fn only_closed(&self, before: &Drawn) -> bool {
        (self.group, self.open) == (before.group, before.open) && self.tabs.iter().all(|t| before.tabs.contains(t))
    }
}

/// A tab as it is drawn: its id, its handle, and where it is among the tabs (its left edge and width) once laid out.
#[derive(Clone)]
struct Placed {
    id: String,
    at: ElementRef,
    span: Rc<Cell<Option<(f32, f32)>>>,
}

/// The tabs of an open group, scrolling inside its box, and the row its box is in. One per tab row, made outside
/// the `dynamic` that draws it, so the row drawn anew stays scrolled where it was (columns made or gone make new ones).
#[derive(Clone)]
pub(super) struct TabStrip {
    pub(super) sight: InSight,
    /// The strip of tabs in the open box; the row of boxes.
    pub(super) edges: Edges,
    pub(super) row: Edges,
    /// The tab the pointer is on, by its id: it shows its ×.
    pub(super) over: Signal<Option<String>>,
    /// The room the "All tabs" button takes from the tabs.
    button: f32,
    /// Tabs are cut off: the "All tabs" button shows.
    pub(super) more: Signal<bool>,
    /// The width of the open tab and of what follows the tabs: the box gets no narrower than both.
    open_w: Signal<f32>,
    pub(super) tail_w: Signal<f32>,
    /// The width of each other box of the row, with its gap, and of all of them.
    boxes: Rc<RefCell<BTreeMap<usize, f32>>>,
    rest: Signal<f32>,
    /// The tabs drawn, and where the pointer is across the window while it is on the row.
    tabs: Rc<RefCell<Vec<Placed>>>,
    pointer: Rc<Cell<Option<f32>>>,
    drawn: Rc<RefCell<Option<Drawn>>>,
}

/// When the tabs drawn anew are in their place: laid out, and the open one scrolled into sight (`reveal_soon`).
const SETTLED_MS: u64 = 48;

impl TabStrip {
    pub(super) fn new(button: f32) -> Self {
        TabStrip {
            sight: InSight::default(),
            edges: Edges::new(),
            row: Edges::new(),
            over: signal(None),
            button,
            more: signal(false),
            open_w: signal(0.0),
            tail_w: signal(0.0),
            boxes: Rc::default(),
            rest: signal(0.0),
            tabs: Rc::default(),
            pointer: Rc::default(),
            drawn: Rc::default(),
        }
    }

    /// The row is being drawn anew, showing `now`. Another open tab, or a tab made: the open one comes
    /// into sight. Else (another tab closed, a folded group came or went) the strip stays as scrolled by hand.
    pub(super) fn draw(&self, now: Drawn) {
        self.sight.clear();
        self.boxes.borrow_mut().clear();
        self.tabs.borrow_mut().clear();
        let before = self.drawn.replace(Some(now.clone()));
        if before.as_ref().map(|b| b.group) != Some(now.group) {
            self.edges.offset.set(0.0);
        }
        if !before.is_some_and(|b| now.only_closed(&b)) {
            self.sight.reveal_soon();
        }
        self.find_over_soon();
    }

    /// Tab `t` of the open group, with the test id `id`. The `open` one is what comes into sight.
    pub(super) fn tab(&self, t: View, id: String, open: bool) -> View {
        let at = element_ref();
        if open {
            self.sight.set_tab(at);
        }
        let span = Rc::new(Cell::new(None));
        self.tabs.borrow_mut().push(Placed { id, at, span: span.clone() });
        let strip = self.clone();
        t.element_ref(&at).on_layout(move |b: &Bounds<Points>| {
            let (x, width) = (b.origin.x.0, b.size.width.0);
            if open {
                strip.keep_whole(|| span.set(Some((x, width))));
                strip.open_w.set(width);
            } else {
                span.set(Some((x, width)));
            }
        })
    }

    /// `change` moves or resizes the open tab or the strip: if that cuts the open tab, whole until then, it comes
    /// back into sight. Scrolled away by hand, it stays away.
    fn keep_whole(&self, change: impl FnOnce()) {
        let open = self.drawn.borrow().as_ref().map_or(0, |d| d.tabs.iter().position(|&t| t == d.open).unwrap_or(0));
        let whole = || self.tabs.borrow().get(open).and_then(|t| t.span.get()).is_some_and(|s| self.edges.whole(s));
        let before = whole();
        change();
        if before && !whole() {
            self.sight.reveal_soon();
        }
    }

    /// Whether tab `id` is not wholly in sight: a press on it scrolls the strip.
    pub(super) fn cuts(&self, id: &str) -> bool {
        self.tabs.borrow().iter().any(|t| t.id == id && t.span.get().is_some_and(|s| !self.edges.whole(s)))
    }

    /// The pointer is at `x` across the window, on the row; None: it left.
    pub(super) fn point_at(&self, x: Option<f32>) {
        self.pointer.set(x);
        if x.is_none() {
            self.over.set(None);
        }
    }

    /// Tabs drawn anew under a pointer at rest never hear it come: once they are in their place, the one it is on
    /// shows its ×, so tabs close one after another without a move.
    fn find_over_soon(&self) {
        if self.pointer.get().is_none() {
            return;
        }
        let strip = self.clone();
        set_timeout(Duration::from_millis(SETTLED_MS), move || {
            spawn(async move {
                // All asked at once, so the answers are of one layout.
                let asked: Vec<_> = strip.tabs.borrow().iter().map(|t| (t.id.clone(), t.at.measure())).collect();
                for (id, place) in asked {
                    let Some(m) = place.await else { continue };
                    let Some(x) = strip.pointer.get() else { return };
                    if x >= m.page.x.0 && x < m.page.x.0 + m.frame.size.width.0 {
                        strip.over.set(Some(id));
                        return;
                    }
                }
                strip.over.set(None);
            });
        });
    }

    /// The ref of the strip of tabs being drawn now: put back where the last one was scrolled.
    pub(super) fn scroll_ref(&self) -> ElementRef {
        let (r, at) = (element_ref(), self.edges.offset.get());
        if at > 0.0 {
            effect(move || r.scroll_to(point(Points(at), Points(0.0)), false));
        }
        r
    }

    pub(super) fn set_view(&self, width: f32) {
        self.keep_whole(|| self.edges.set_view(width));
        self.weigh();
    }

    pub(super) fn set_content(&self, width: f32) {
        self.edges.set_content(width);
        self.weigh();
    }

    /// Box `i` of the row, not the open one, takes `width` with its gap.
    pub(super) fn set_box(&self, i: usize, width: f32) {
        self.boxes.borrow_mut().insert(i, width);
        let rest: f32 = self.boxes.borrow().values().sum();
        if (self.rest.get_untracked() - rest).abs() > 0.5 {
            self.rest.set(rest);
        }
    }

    /// The least width the row shows everything in (tracked): narrower, it scrolls.
    pub(super) fn row_least(&self) -> f32 {
        self.rest.get() + self.box_least()
    }

    /// The least width of the open box (tracked): its open tab and what follows its tabs.
    pub(super) fn box_least(&self) -> f32 {
        self.open_w.get() + self.tail_w.get() + EDGES_W
    }

    fn weigh(&self) {
        let shown = self.more.get_untracked();
        let more = cuts_off(self.edges.content.get(), self.edges.view.get(), if shown { self.button } else { 0.0 });
        if more != shown {
            self.more.set(more);
        }
    }
}

/// How long and how near a second click counts as a double click.
const DOUBLE_MS: u64 = 500;
const DOUBLE_AT: f32 = 4.0;

/// Opening a folded group, or a tab that is cut off, moves the row under the pointer. The second click of a double
/// click there must press nothing (a tab's ×, a rename, +): for that long a bare spot lies under the pointer and takes it.
#[derive(Clone, Copy)]
pub(super) struct Shield {
    w: Ws,
    /// The column whose tab row it lies over.
    column: usize,
    /// Its middle in that row.
    at: Signal<Option<(f32, f32)>>,
}

impl Shield {
    pub(super) fn new(w: Ws, column: usize) -> Self {
        let at = signal(None);
        // The timer is the row's: the tab pressed goes with its press, as its group unfolds.
        effect(move || {
            if at.with(|s| s.is_some()) {
                set_timeout(Duration::from_millis(DOUBLE_MS), move || at.set(None));
            }
        });
        Shield { w, column, at }
    }

    /// The press `e` moves the row. A press from the keyboard needs no spot.
    pub(super) fn raise(self, e: &PressEvent) {
        let Some(row) = self.w.bottom.bar_at().get_untracked()[self.column].filter(|_| e.clicks > 0) else { return };
        self.at.set(Some((e.page_position.x.0 - row.x, e.page_position.y.0 - row.y)));
    }

    /// The spot, for the row it lies over.
    pub(super) fn view(self) -> impl IntoElement {
        let at = self.at;
        when(move || at.with(|s| s.is_some()), move || {
            let side = move |of: fn((f32, f32)) -> f32| move || px(at.get().map_or(0.0, of) - DOUBLE_AT);
            view().absolute().left(side(|s| s.0)).top(side(|s| s.1)).w(px(DOUBLE_AT * 2.0)).h(px(DOUBLE_AT * 2.0)).test_id("bv-shield").on_press(|| {})
        })
    }
}

/// Whether tabs `all` wide do not fit a strip `view` wide that gets `button` wider once the "All tabs"
/// button beside it goes: weighed as if it were not there, so at the limit it does not come and go.
fn cuts_off(all: f32, view: f32, button: f32) -> bool {
    all > view + button + 0.5
}

#[cfg(test)]
mod tests {
    use super::cuts_off;

    #[test]
    fn the_button_does_not_flicker_at_the_limit() {
        // 100 of tabs in a room of 95: it shows, takes 24, and stays.
        assert!(cuts_off(100.0, 95.0, 0.0) && cuts_off(100.0, 95.0 - 24.0, 24.0));
        // A room of 105: it goes, and stays away.
        assert!(!cuts_off(100.0, 105.0 - 24.0, 24.0) && !cuts_off(100.0, 100.0, 0.0));
    }
}
