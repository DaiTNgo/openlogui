//! Which pages are in a window of their own (ADR-0057). Such a page stays in `Ws::pages` and in the order of
//! the tabs: a page that leaves `Ws::pages` is closed, which stops what runs in it. It is only not drawn in the
//! strip, and never `Ws::page`, the page in front in the main window. The windows themselves: `shell/page_windows.rs`.

use super::{Page, StripTab, Ws, agent_acts, user_strip};
use nsh_core::element::desktop::WindowRef;
use nsh_core::prelude::*;

/// A page in a window of its own.
#[derive(Clone, PartialEq)]
struct Moved {
    /// The window's number: it stays when the page is renamed.
    id: u32,
    page: Page,
    window: WindowRef,
}

#[derive(Clone, Copy)]
pub struct PageWindows {
    list: Signal<Vec<Moved>>,
    /// The window of these the user is in; None: the main one (or one of the Bottom View's).
    front: Signal<Option<u32>>,
    /// Counts each time something shows in the main window while the user is in another.
    main_asked: Signal<u64>,
}

impl PageWindows {
    pub fn new() -> Self {
        PageWindows { list: signal(Vec::new()), front: signal(None), main_asked: signal(0) }
    }

    /// The page in window `id`; None once it is closed. Tracked.
    pub fn page(self, id: u32) -> Option<Page> {
        self.list.with(|v| v.iter().find(|m| m.id == id).map(|m| m.page.clone()))
    }

    /// Every page in a window of its own. Tracked.
    pub fn pages(self) -> Vec<Page> {
        self.list.with(|v| v.iter().map(|m| m.page.clone()).collect())
    }

    /// Whether `p` is in a window of its own. Tracked.
    pub fn has(self, p: &Page) -> bool {
        self.list.with(|v| v.iter().any(|m| m.page == *p))
    }

    /// The lowest number no window has: a window opens where the last one of its number was.
    pub fn free_id(self) -> u32 {
        self.list.with_untracked(|v| (1..).find(|n| v.iter().all(|m| m.id != *n)).unwrap_or(1))
    }

    /// The window the user is in, of these. Tracked.
    pub fn front(self) -> Option<u32> {
        self.front.get()
    }

    /// Where what was asked for in window `asked` shows: there, or in the main window once that one is closed. Tracked.
    pub fn host(self, asked: Option<u32>) -> Option<u32> {
        asked.filter(|id| self.list.with(|v| v.iter().any(|m| m.id == *id)))
    }

    /// The user went to window `id` (None: the main one).
    pub fn went_to(self, id: Option<u32>) {
        if self.front.with_untracked(|f| *f != id) {
            self.front.set(id);
        }
    }

    pub fn main_asked(self) -> ReadSignal<u64> {
        self.main_asked.read_only()
    }

    /// Closes every window; their pages are in the strip again.
    pub fn close_all(self) {
        for m in self.list.get_untracked() {
            m.window.close();
        }
    }
}

/// The page in front where the user is: the one of the window they are in, else the main window's. Not tracked.
pub fn page_in_hand(w: Ws) -> Option<Page> {
    untracked(|| match w.windows.front() {
        Some(id) => w.windows.page(id),
        None => w.page.get(),
    })
}

/// `p` moved to window `id`, `window`: it leaves the strip, and is kept (ADR-0056).
pub fn moved_to_window(w: Ws, p: &Page, id: u32, window: WindowRef) {
    batch(|| {
        super::keep_tab(w, &StripTab::Page(p.clone()));
        w.windows.list.update(|v| v.push(Moved { id, page: p.clone(), window }));
        if w.page.with_untracked(|s| s.as_ref() == Some(p)) {
            w.page.set(None);
        }
    });
}

/// Window `id` is closed: its page, if it is still open, is in the strip again, in its place.
pub fn window_closed(w: Ws, id: u32) {
    batch(|| {
        w.windows.list.update(|v| v.retain(|m| m.id != id));
        if w.windows.front.with_untracked(|f| *f == Some(id)) {
            w.windows.front.set(None);
        }
    });
}

/// Puts `p` back in the strip: its window closes.
pub fn back_to_tab(w: Ws, p: &Page) {
    if let Some(m) = w.windows.list.with_untracked(|v| v.iter().find(|m| m.page == *p).cloned()) {
        m.window.close();
    }
}

/// Brings the window of `p` forward, if it has one. An agent's call leaves the keyboard where it is.
pub(super) fn show_window_of(w: Ws, p: &Page) -> bool {
    let window = w.windows.list.with_untracked(|v| v.iter().find(|m| m.page == *p).map(|m| m.window.clone()));
    if let Some(window) = &window
        && !agent_acts()
    {
        window.focus();
    }
    window.is_some()
}

/// Something shows in the main window: it comes forward if the user is in a page's.
pub fn ask_main(w: Ws) {
    if w.windows.front.with_untracked(Option::is_some) && !agent_acts() {
        w.windows.main_asked.update(|n| *n += 1);
    }
}

/// What window `old` shows is now called `new`.
pub(super) fn rename_in_window(w: Ws, old: &Page, new: &Page) {
    if w.windows.list.with_untracked(|v| v.iter().any(|m| m.page == *old)) {
        w.windows.list.update(|v| v.iter_mut().filter(|m| m.page == *old).for_each(|m| m.page = new.clone()));
    }
}

/// The user's tabs the strip draws, left to right: [`user_strip`] without the pages in windows. Tracked.
pub fn drawn_strip(w: Ws) -> Vec<StripTab> {
    let mut v = user_strip(w);
    v.retain(|t| !matches!(t, StripTab::Page(p) if w.windows.has(p)));
    v
}
