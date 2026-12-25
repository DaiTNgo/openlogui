//! What the tab rows of the window share: keeping the open tab in sight of a row that scrolls
//! ([`InSight`], the top tab bar and the Bottom View), and what a box of tabs that scrolls inside a
//! Bottom View row knows of itself ([`TabStrip`]): whether it cuts tabs off, and at which edge ([`Edges`]);
//! [`Shield`] takes the second click of a double click on a row whose boxes just moved.

use crate::bottom::FpTab;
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
    /// The shown tab, when it is drawn, after the box it is in, if that scrolls too.
    refs: Rc<RefCell<Vec<ElementRef>>>,
    /// The strip's width when it was last laid out.
    width: Rc<Cell<f32>>,
}

impl InSight {
    /// No tab shows, until the next [`Self::target`].
    pub(super) fn clear(&self) {
        self.refs.borrow_mut().clear();
    }

    /// A ref for the shown tab, being drawn now.
    pub(super) fn target(&self) -> ElementRef {
        let r = element_ref();
        *self.refs.borrow_mut() = vec![r.clone()];
        r
    }

    /// The shown tab is in `outer`, a box of a row that scrolls too: it comes into sight first.
    pub(super) fn within(&self, outer: ElementRef) {
        self.refs.borrow_mut().insert(0, outer);
    }

    /// Scrolls the strip to the shown tab on the next tick, once the tabs
    /// are drawn again with the new shown tab.
    pub(super) fn reveal_soon(&self) {
        let refs = self.refs.clone();
        set_timeout(Duration::from_millis(16), move || {
            for r in refs.borrow().iter() {
                r.reveal(nsh_core::RevealOptions::default().horizontal(nsh_core::ScrollAlignment::Nearest).vertical(nsh_core::ScrollAlignment::Nearest).animated(false));
            }
        });
    }

    /// The strip was laid out `width` wide. A new width (a dock, the window,
    /// the status note beside it) can cut the shown tab off: back to it.
    pub(super) fn strip_width(&self, width: f32) {
        if (self.width.replace(width) - width).abs() > 0.5 {
            self.reveal_soon();
        }
    }
}

/// A row that scrolls sideways: its width, its content's, how far it is scrolled, and at which edges it is cut.
#[derive(Clone)]
pub(super) struct Edges {
    view: Rc<Cell<f32>>,
    all: Rc<Cell<f32>>,
    offset: Rc<Cell<f32>>,
    /// Something is cut off at the left edge, at the right one.
    pub(super) cut: Signal<(bool, bool)>,
}

impl Edges {
    fn new() -> Self {
        Edges { view: Rc::default(), all: Rc::default(), offset: Rc::default(), cut: signal((false, false)) }
    }

    pub(super) fn viewed(&self, width: f32) {
        self.view.set(width);
        self.weigh();
    }

    pub(super) fn all_of(&self, width: f32) {
        self.all.set(width);
        self.weigh();
    }

    pub(super) fn scrolled(&self, offset: f32) {
        self.offset.set(offset);
        self.weigh();
    }

    fn weigh(&self) {
        // Tabs closed at the end leave the last offset past it until the row says its own.
        let (view, all) = (self.view.get(), self.all.get());
        let at = self.offset.get().min((all - view).max(0.0));
        let cut = (at > 0.5, at + view < all - 0.5);
        if self.cut.get_untracked() != cut {
            self.cut.set(cut);
        }
    }
}

/// The two edges of a box, 1 pt each.
const EDGES_W: f32 = 2.0;

/// What a box of tabs draws: its group, its open tab, its tabs.
type Drawn = (FpTab, u32, Vec<u32>);

/// The tabs of an open group, scrolling inside its box, and the row its box is in. One per tab row, made outside
/// the `dynamic` that draws it, so the row drawn anew stays scrolled where it was.
#[derive(Clone)]
pub(super) struct TabStrip {
    pub(super) sight: InSight,
    /// The strip of tabs in the open box; the row of boxes.
    pub(super) edges: Edges,
    pub(super) row: Edges,
    /// The room the "All tabs" button takes from the tabs.
    button: f32,
    /// Tabs are cut off: the "All tabs" button shows.
    pub(super) more: Signal<bool>,
    /// The width of the open tab and of what follows the tabs: the box gets no narrower than both.
    pub(super) open_w: Signal<f32>,
    pub(super) tail_w: Signal<f32>,
    /// The width of each other box of the row, with its gap, and of all of them.
    parts: Rc<RefCell<BTreeMap<usize, f32>>>,
    rest: Signal<f32>,
    closing: Rc<RefCell<Option<Closing>>>,
    drawn: Rc<RefCell<Option<Drawn>>>,
}

impl TabStrip {
    pub(super) fn new(button: f32) -> Self {
        TabStrip {
            sight: InSight::default(),
            edges: Edges::new(),
            row: Edges::new(),
            button,
            more: signal(false),
            open_w: signal(0.0),
            tail_w: signal(0.0),
            parts: Rc::default(),
            rest: signal(0.0),
            closing: Rc::default(),
            drawn: Rc::default(),
        }
    }

    /// The row is being drawn anew, showing `now`. Another open tab, or a tab made: the open one comes
    /// into sight. Else (another tab closed, a group came or went) the strip stays as scrolled by hand.
    pub(super) fn drawn_anew(&self, now: Drawn) {
        self.sight.clear();
        self.parts.borrow_mut().clear();
        let before = self.drawn.replace(Some(now.clone()));
        if before.as_ref().map(|b| b.0) != Some(now.0) {
            self.edges.offset.set(0.0);
        }
        let stays = before.is_some_and(|b| (b.0, b.1) == (now.0, now.1) && now.2.iter().all(|t| b.2.contains(t)));
        if !stays {
            self.sight.reveal_soon();
        }
    }

    /// The tab with `before` and `after` beside it is being closed by the pointer. Once the tabs are laid out
    /// without it, `under` is the one that slid under a pointer at rest, if any.
    pub(super) fn closing(&self, before: Option<String>, after: Option<String>, under: Signal<Option<String>>) {
        *self.closing.borrow_mut() = Some(Closing { was: self.edges.all.get(), at: self.edges.offset.get(), before, after, under });
    }

    /// The ref of the strip of tabs being drawn now: put back where the last one was scrolled.
    pub(super) fn scroll_ref(&self) -> ElementRef {
        let (r, at) = (element_ref(), self.edges.offset.get());
        if at > 0.0 {
            effect(move || r.scroll_to(point(Points(at), Points(0.0)), false));
        }
        r
    }

    pub(super) fn viewed(&self, width: f32) {
        self.edges.viewed(width);
        self.weigh();
        self.sight.strip_width(width);
    }

    pub(super) fn all_tabs(&self, width: f32) {
        // The tabs may say their old width once more first.
        let narrower = self.closing.borrow().as_ref().is_some_and(|c| width < c.was - 0.5);
        if narrower && let Some(c) = self.closing.take() {
            let under = match slid_under(c.was, width, self.edges.view.get(), c.at) {
                Slid::After => c.after,
                Slid::Before => c.before,
                Slid::Between => None,
            };
            c.under.set(under);
        }
        self.edges.all_of(width);
        self.weigh();
    }

    pub(super) fn scrolled(&self, offset: f32) {
        self.edges.scrolled(offset);
    }

    /// Box `i` of the row, not the open one, takes `width` with its gap.
    pub(super) fn part(&self, i: usize, width: f32) {
        self.parts.borrow_mut().insert(i, width);
        let rest: f32 = self.parts.borrow().values().sum();
        if (self.rest.get_untracked() - rest).abs() > 0.5 {
            self.rest.set(rest);
        }
    }

    /// The least width the row shows everything in (tracked): narrower, it scrolls.
    pub(super) fn least(&self) -> f32 {
        self.rest.get() + self.open_least()
    }

    /// The least width of the open box (tracked): its open tab and what follows its tabs.
    pub(super) fn open_least(&self) -> f32 {
        self.open_w.get() + self.tail_w.get() + EDGES_W
    }

    fn weigh(&self) {
        let shown = self.more.get_untracked();
        let more = cuts_off(self.edges.all.get(), self.edges.view.get(), if shown { self.button } else { 0.0 });
        if more != shown {
            self.more.set(more);
        }
    }
}

/// A tab being closed: the tabs' width and scroll with it, its neighbours, and where to say which came under the
/// pointer.
struct Closing {
    was: f32,
    at: f32,
    before: Option<String>,
    after: Option<String>,
    under: Signal<Option<String>>,
}

/// Which neighbour of a closed tab came to its place.
#[derive(Debug, PartialEq)]
enum Slid {
    Before,
    After,
    Between,
}

/// Tabs `was` wide got `now` wide, a tab closed, in a strip `view` wide scrolled by `at`. The tabs after it close up;
/// but at the end of the strip there is nothing more to come, and those before it slide right instead.
fn slid_under(was: f32, now: f32, view: f32, at: f32) -> Slid {
    let back = at - at.min((now - view).max(0.0));
    if back < SLID_NEAR {
        Slid::After
    } else if (was - now - back).abs() < SLID_NEAR {
        Slid::Before
    } else {
        Slid::Between
    }
}

/// How far a tab may be from the closed one's place and have its × under the pointer still.
const SLID_NEAR: f32 = 6.0;

/// How long and how near a second click counts as a double click.
const DOUBLE_MS: u64 = 500;
const DOUBLE_AT: f32 = 4.0;

/// Opening a folded group moves the boxes of its row under the pointer. The second click of a double click there
/// must press nothing (a list's ×, a rename, +): for that long a bare spot lies under the pointer and takes it.
#[derive(Clone, Copy)]
pub(super) struct Shield(Signal<Option<(u32, f32, f32)>>);

impl Shield {
    pub(super) fn new() -> Self {
        let at = signal(None::<(u32, f32, f32)>);
        // The timer is the row's: the tab pressed goes with its press, as its group unfolds.
        effect(move || {
            if at.with(|s| s.is_some()) {
                set_timeout(Duration::from_millis(DOUBLE_MS), move || at.set(None));
            }
        });
        Shield(at)
    }

    /// The press `e` moved the row, whose corner is at `row` in the window. A press from the keyboard needs no spot.
    pub(super) fn raise(self, e: &PressEvent, row: Option<(f32, f32)>) {
        let (Some((x, y)), true) = (row, e.clicks > 0) else { return };
        let nth = self.0.with_untracked(|s| s.map_or(0, |s| s.0)).wrapping_add(1);
        self.0.set(Some((nth, e.page_position.x.0 - x, e.page_position.y.0 - y)));
    }

    /// The spot, for the row it lies over.
    pub(super) fn view(self) -> impl IntoElement {
        when(move || self.0.with(|s| s.is_some()), move || {
            let at = move |f: fn((u32, f32, f32)) -> f32| move || px(self.0.get().map_or(0.0, f) - DOUBLE_AT);
            view().absolute().left(at(|s| s.1)).top(at(|s| s.2)).w(px(DOUBLE_AT * 2.0)).h(px(DOUBLE_AT * 2.0)).test_id("bv-shield").on_press(|| {})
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
    use super::{Slid, cuts_off, slid_under};

    #[test]
    fn the_tab_that_comes_under_the_pointer() {
        // Five tabs of 100 in a room of 250: not at the end, then at it, then a last one that lets all fit.
        assert_eq!(slid_under(500.0, 400.0, 250.0, 0.0), Slid::After);
        assert_eq!(slid_under(500.0, 400.0, 250.0, 100.0), Slid::After);
        assert_eq!(slid_under(500.0, 400.0, 250.0, 250.0), Slid::Before);
        assert_eq!(slid_under(300.0, 200.0, 250.0, 50.0), Slid::Between);
        assert_eq!(slid_under(200.0, 100.0, 250.0, 0.0), Slid::After);
    }

    #[test]
    fn the_button_does_not_flicker_at_the_limit() {
        // 100 of tabs in a room of 95: it shows, takes 24, and stays.
        assert!(cuts_off(100.0, 95.0, 0.0) && cuts_off(100.0, 95.0 - 24.0, 24.0));
        // A room of 105: it goes, and stays away.
        assert!(!cuts_off(100.0, 105.0 - 24.0, 24.0) && !cuts_off(100.0, 100.0, 0.0));
    }
}
