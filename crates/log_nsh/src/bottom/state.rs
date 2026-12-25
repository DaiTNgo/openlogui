//! The Bottom View's memory: its signals.

use super::dnd::{DropPlan, Grab, Rect};
use super::layout::{MAX_COLS, N_GROUPS, Slot, idx, load};
use nsh_core::prelude::*;
use super::layout::FpTab;
use super::layout::Layout;

/// The Bottom View's signals (one field of `Ws`). Whether it shows is
/// `focus_open`; these are the rest.
#[derive(Clone, Copy)]
pub struct Bottom {
    /// Whether the Bottom View shows (written by `bottom/` only: others call `bottom::set_open`).
    pub(in crate::bottom) open: Signal<bool>,
    /// The group asked for that is not there: a note at the Bottom View's edge says why.
    pub(in crate::bottom) absent: Signal<Option<FpTab>>,
    pub(in crate::bottom) layout: Signal<Layout>,
    /// The columns and order of the layout, without its sizes and open
    /// groups: what is built from them is not built again while a splitter
    /// is dragged or another tab opens.
    pub(in crate::bottom) arrangement: Memo<([Slot; N_GROUPS], [FpTab; N_GROUPS])>,
    /// Each column's open group.
    pub(in crate::bottom) opens: Memo<[FpTab; MAX_COLS]>,
    /// The text typed in the field that renames a Bookmarks list's tab (the list is `Marks::renaming`).
    /// The Bottom View in the window, measured when layout settles (None while hidden).
    pub(in crate::bottom) shown_at: Signal<Option<Rect>>,
    pub(in crate::bottom) view_ref: ElementRef,
    /// Each column, and its tab row, measured with the Bottom View (by column).
    pub(in crate::bottom) col_at: Signal<[Option<Rect>; MAX_COLS]>,
    pub(in crate::bottom) col_refs: [ElementRef; MAX_COLS],
    pub(in crate::bottom) bar_at: Signal<[Option<Rect>; MAX_COLS]>,
    pub(in crate::bottom) bar_refs: [ElementRef; MAX_COLS],
    /// The `group_box` frames in the tab rows (by `idx`), measured with the Bottom View.
    pub(super) group_at: Signal<[Option<Rect>; N_GROUPS]>,
    pub(super) group_refs: [ElementRef; N_GROUPS],
    /// What a drop where the drag is now would do (shown, not done), the
    /// tab row's boxes slid to show a reorder (by `idx`), and the group dragged.
    pub(super) plan: Signal<Option<DropPlan>>,
    pub(super) rail_dx: Signal<[f32; N_GROUPS]>,
    pub(super) dragged: Signal<Option<FpTab>>,
    /// The group held up by a long press on one of its tabs, and where (in
    /// window points), until the pointer moves (Native Shell's drag then
    /// shows its own preview there) or is let go.
    pub(super) lifted: Signal<Option<(FpTab, f32, f32)>>,
    /// Measurement generation counter and settled generation to guard against stale rects.
    pub(super) meas_gen: Signal<u32>,
    pub(super) meas_ready: Signal<u32>,
    /// The group last pressed in or opened: its column is the one the user works in (see `active`).
    pub(in crate::bottom) focused: Signal<FpTab>,
    /// The splitter held, if one is.
    pub(in crate::bottom) grab: Signal<Option<Grab>>,
    /// The Log Space shown showed the Bottom View by itself already, or the
    /// user showed or hid it with ⌘J or the status bar: it does not show by
    /// itself again (kept with the Log Space for the session).
    pub(in crate::bottom) auto_done: Signal<bool>,
    /// Whether Search was set and how many Filter conditions there were, when last looked at.
    pub(in crate::bottom) seen: Signal<(bool, usize)>,
    /// A Log Space's view is being put back: its Search and Filter are not the user's doing.
    pub(in crate::bottom) restoring: Signal<bool>,
    /// The Log Space shown has telemetry (`otel::has_telemetry`): the
    /// OpenTelemetry group is there. Set when another Log Space shows or
    /// its lineage changes, not at every Live batch.
    pub(in crate::bottom) otel_here: Signal<bool>,
    /// The Traces tab was asked for by a Command (`otel::cmds`): how many times.
    pub(in crate::bottom) open_asked: Signal<u64>,
    /// New since as the Command `patterns.since` asks for it (the time as typed, Only new), until the Patterns tab takes it.
    pub(in crate::bottom) since_asked: Signal<Option<(String, bool)>>,
    /// The group last asked to show its open tab, and how many times one was.
    pub(in crate::bottom) revealed: Signal<(u64, FpTab)>,
    /// The widths of the Traces tab's parts, as dragged (`otel_tab.tsv`, for the whole app).
    pub(in crate::bottom) otel_widths: Signal<crate::otel::traces::Widths>,
    /// The Traces tab's filter box and sort: the window's, so the tab drawn again keeps them
    /// and the Commands `otel.filter`, `otel.sort` and `otel.clear` set them.
    pub(in crate::bottom) otel_filter: Signal<crate::otel::ListFilter>,
    pub(in crate::bottom) otel_sort: Signal<crate::otel::SortBy>,
}

impl Bottom {
    /// See [`Bottom::absent`].
    pub fn absent(self) -> Signal<Option<FpTab>> {
        self.absent
    }

    /// How far group `k`'s box is slid along the tab row while a drag there shows a new order.
    pub fn rail_dx_of(self, k: FpTab) -> f32 {
        self.rail_dx.with(|a| a[idx(k)])
    }

    /// The frame handle of group `k`'s box in a tab row.
    pub fn group_ref(self, k: FpTab) -> ElementRef {
        self.group_refs[idx(k)]
    }

    /// The group held up by a long press (and where), or none.
    pub fn lifted(self) -> ReadSignal<Option<(FpTab, f32, f32)>> {
        self.lifted.read_only()
    }

    /// The group being dragged, or none.
    pub fn dragged(self) -> ReadSignal<Option<FpTab>> {
        self.dragged.read_only()
    }

    /// What dropping the group now would do (drawn as the preview), or none.
    pub fn plan(self) -> ReadSignal<Option<DropPlan>> {
        self.plan.read_only()
    }
}

impl Bottom {
    /// The Bottom View's layout: columns, widths, heights, which tab is open.
    pub fn layout(self) -> ReadSignal<Layout> {
        self.layout.read_only()
    }
    /// Which group sits in which slot and the order of the groups (changes only when they move).
    pub fn arrangement(self) -> Memo<([Slot; N_GROUPS], [FpTab; N_GROUPS])> {
        self.arrangement
    }
    /// Where the Bottom View is drawn, in the window.
    pub fn shown_at(self) -> ReadSignal<Option<Rect>> {
        self.shown_at.read_only()
    }
    /// Where each column is drawn, in the window.
    pub fn col_at(self) -> ReadSignal<[Option<Rect>; MAX_COLS]> {
        self.col_at.read_only()
    }
    /// Where each column's tab row is drawn, in the window.
    pub fn bar_at(self) -> ReadSignal<[Option<Rect>; MAX_COLS]> {
        self.bar_at.read_only()
    }
    /// The frame handle of the Bottom View.
    pub fn view_ref(self) -> ElementRef {
        self.view_ref
    }
    /// The frame handle of column `c`.
    pub fn col_ref(self, c: usize) -> ElementRef {
        self.col_refs[c]
    }
    /// The frame handle of column `c`'s tab row.
    pub fn bar_ref(self, c: usize) -> ElementRef {
        self.bar_refs[c]
    }
    /// The Bottom View was closed or opened by its automatic opening already for this view.
    pub fn auto_done(self) -> ReadSignal<bool> {
        self.auto_done.read_only()
    }
    /// The widths of the Traces tab's parts.
    pub fn otel_widths(self) -> ReadSignal<crate::otel::traces::Widths> {
        self.otel_widths.read_only()
    }
    /// The Traces tab's filter box and sort, for the tab that edits them (`otel::traces`) and the
    /// Commands `otel.filter`, `otel.sort`, `otel.clear` (`otel::cmds`): the window keeps them
    /// so the tab drawn again shows the same list.
    pub fn otel_list(self) -> (Signal<crate::otel::ListFilter>, Signal<crate::otel::SortBy>) {
        (self.otel_filter, self.otel_sort)
    }
    /// The OpenTelemetry group is there (the Log Space shown has telemetry).
    pub fn otel_here(self) -> ReadSignal<bool> {
        self.otel_here.read_only()
    }
    /// A Command of `otel` asks for the Traces tab to open (as a press on its tab does): the
    /// Bottom View reacts to it (`install`).
    pub fn ask_open_otel(self) {
        self.open_asked.update(|n| *n += 1);
    }
    /// New since for the Patterns tab, whose own signals exist only while it is drawn: set by its Command, emptied by the tab that takes it.
    pub fn since_asked(self) -> Signal<Option<(String, bool)>> {
        self.since_asked
    }
    /// The open tab of group `k` comes into sight, though it was open already and scrolled away.
    pub fn reveal(self, k: FpTab) {
        self.revealed.update(|r| *r = (r.0 + 1, k));
    }
    /// The group last asked to show its open tab ([`Self::reveal`]), with a count.
    pub fn revealed(self) -> ReadSignal<(u64, FpTab)> {
        self.revealed.read_only()
    }
    /// The Traces tab's splitter moved: these widths hold (and are kept by the caller).
    pub fn set_otel_widths(self, now: crate::otel::traces::Widths) {
        self.otel_widths.set(now);
    }

    pub fn open(self) -> ReadSignal<bool> {
        self.open.read_only()
    }

    pub fn new() -> Self {
        let layout = signal(load());
        let arrangement = computed(move || layout.with(|l| (l.slot, l.order)));
        let opens = computed(move || layout.with(|l| l.open));
        fn refs<const N: usize>() -> [ElementRef; N] {
            std::array::from_fn(|_| element_ref())
        }
        Bottom {
            open: signal(false),
            layout,
            arrangement,
            opens,
            shown_at: signal(None),
            view_ref: element_ref(),
            col_at: signal([None; MAX_COLS]),
            col_refs: refs(),
            bar_at: signal([None; MAX_COLS]),
            bar_refs: refs(),
            group_at: signal([None; N_GROUPS]),
            group_refs: refs(),
            plan: signal(None),
            rail_dx: signal([0.0; N_GROUPS]),
            dragged: signal(None),
            lifted: signal(None),
            meas_gen: signal(0),
            meas_ready: signal(0),
            focused: signal(FpTab::Focus),
            grab: signal(None),
            auto_done: signal(false),
            seen: signal((false, 0)),
            restoring: signal(false),
            otel_here: signal(false),
            open_asked: signal(0),
            since_asked: signal(None),
            revealed: signal((0, FpTab::Focus)),
            absent: signal(None),
            otel_widths: signal(crate::otel::traces::load_widths()),
            otel_filter: signal(crate::otel::ListFilter::default()),
            otel_sort: signal(crate::otel::SortBy::default()),
        }
    }
}
