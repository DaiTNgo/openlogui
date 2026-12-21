//! The Bottom View's memory: its signals.

use super::dnd::{DropPlan, Grab, Rect};
use super::layout::{MAX_COLS, N_GROUPS, Slot, idx, load};
use nsh_core::prelude::*;
use super::*;

/// The Bottom View's signals (one field of `Ws`). Whether it shows is
/// `focus_open`; these are the rest.
#[derive(Clone, Copy)]
pub struct Bottom {
    /// Whether the Bottom View shows (written by `bottom/` only: others call `bottom::set_open`).
    pub(in crate::bottom) open: Signal<bool>,
    pub layout: Signal<Layout>,
    /// The columns and order of the layout, without its sizes and open
    /// groups: what is built from them is not built again while a splitter
    /// is dragged or another tab opens.
    pub(crate) arrangement: Memo<([Slot; N_GROUPS], [FpTab; N_GROUPS])>,
    /// Each column's open group.
    pub(crate) opens: Memo<[FpTab; MAX_COLS]>,
    /// The Bookmarks lists (their numbers, the first is 1) and the open one.
    pub lists: Signal<Vec<u32>>,
    pub list: Signal<u32>,
    /// The names given to lists (a list not here has its default name).
    pub names: Signal<Vec<(u32, String)>>,
    /// The list whose tab name is being edited in place, and the text typed.
    pub renaming: Signal<Option<u32>>,
    pub rename_text: Signal<String>,
    /// The Bottom View in the window, measured when layout settles (None while hidden).
    pub(crate) shown_at: Signal<Option<Rect>>,
    pub(crate) view_ref: ElementRef,
    /// Each column, and its tab row, measured with the Bottom View (by column).
    pub(crate) col_at: Signal<[Option<Rect>; MAX_COLS]>,
    pub(crate) col_refs: [ElementRef; MAX_COLS],
    pub(crate) bar_at: Signal<[Option<Rect>; MAX_COLS]>,
    pub(crate) bar_refs: [ElementRef; MAX_COLS],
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
    pub(crate) focused: Signal<FpTab>,
    pub(crate) grab: Signal<Option<(Grab, f32, f32)>>,
    /// How small and how big the held splitter may make what it moves.
    pub(crate) room: Signal<(f32, f32)>,
    /// The Log Space shown showed the Bottom View by itself already, or the
    /// user showed or hid it with ⌘J or the status bar: it does not show by
    /// itself again (kept with the Log Space for the session).
    pub auto_done: Signal<bool>,
    /// Whether Search was set and how many Filter conditions there were, when last looked at.
    pub(crate) seen: Signal<(bool, usize)>,
    /// A Log Space's view is being put back: its Search and Filter are not the user's doing.
    pub(crate) restoring: Signal<bool>,
    /// The Log Space shown has telemetry (`otel::has_telemetry`): the
    /// OpenTelemetry group is there. Set when another Log Space shows or
    /// its lineage changes, not at every Live batch.
    pub otel_here: Signal<bool>,
    /// The widths of the Traces tab's parts, as dragged (`otel_tab.tsv`, for the whole app).
    pub otel_widths: Signal<crate::otel::traces::Widths>,
}

impl Bottom {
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
            lists: signal(vec![1]),
            list: signal(1),
            names: signal(Vec::new()),
            renaming: signal(None),
            rename_text: signal(String::new()),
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
            room: signal((0.0, f32::MAX)),
            auto_done: signal(false),
            seen: signal((false, 0)),
            restoring: signal(false),
            otel_here: signal(false),
            otel_widths: signal(crate::otel::traces::load_widths()),
        }
    }
}
