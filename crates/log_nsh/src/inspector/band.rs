//! The Time band above the Inspector's text: one row per line the current line is measured from.

use crate::spaces::{Build};
use nsh_base::theme;
use crate::kit::*;
use crate::bottom::FpTab;
use crate::ws::*;
use crate::inspector::time_band::{Back, Kind, LOOK_BACK, Origin, Since, band, look, next};
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::time::Duration;

/// How long after the current line changes the looks back start: a key
/// held down moves on before they would.
pub(super) const LOOK_AFTER: Duration = Duration::from_millis(120);


/// The width of the band from which its rows stand side by side; with the
/// Break row of a Live Log Space, the wider one. At the usual text size: larger text needs a wider band.
const ONE_LINE: f32 = 560.0;
const ONE_LINE_LIVE: f32 = 700.0;
/// The height of one row of the band.
const ROW_H: f32 = 18.0;

/// The Time band of the current line: one item per line it is measured against,
/// each a press away (it becomes the current line). Its height goes by its
/// width only, never by what it says, so the text under it does not move: one
/// line when wide, else one row per item, an absent item's row left blank. The
/// look back for the same MODULE or process runs in the background, only while
/// the Inspector is in sight, a moment after the current line last changed; a
/// look for a line no longer current is dropped.
pub(super) fn time_band(w: Ws) -> View {
    // What the look back found, and for which view and row.
    // Keyed on the view's [`Build`], not its `SharedSpace`: a Live batch that
    // only adds rows at the end keeps what was found, and starts no new look.
    let looked: Signal<Option<(Build, usize, Back)>> = signal(None);
    let seq = signal(0u64);
    effect(move || {
        let build = w.build.get();
        let n = w.selected.get();
        let seen = crate::bottom::in_sight(w, FpTab::Inspector);
        untracked(|| {
            let g = seq.get() + 1;
            seq.set(g);
            let (Some(build), Some(n), true, Some(sp)) = (build, n, seen, w.file.get_untracked()) else { return };
            if looked.with(|l| l.as_ref().is_some_and(|(b, r, _)| *b == build && *r == n)) {
                return;
            }
            set_timeout(LOOK_AFTER, move || {
                if seq.try_get() != Some(g) {
                    return;
                }
                spawn(async move {
                    let space = sp.space.clone();
                    let Ok(found) = blocking(move || look(&space, n, LOOK_BACK)).await else { return };
                    if seq.try_get() == Some(g) {
                        looked.try_set(Some((build, n, found)));
                    }
                });
            });
        });
    });
    // Live: since the last Break above (Breaks are drawn on the merged view only).
    // A memo: a batch changes `Info`, mostly not the Break above the current line.
    let origin = computed(move || {
        let n = w.selected.get()?;
        let (id, part) = crate::spaces::show::view_key_tracked(w)?;
        Some(w.live.info().with(|m| match m.get(&id) {
            Some(info) if part.is_none() => Origin::Break(info.breaks.range(..=n).next_back().map(|(r, _)| *r)),
            Some(_) => Origin::Break(None),
            None => Origin::Static,
        }))
    });
    // The line below: a Live batch can bring it, with the Build as it was.
    let below = computed(move || {
        let n = w.selected.get()?;
        next(&w.file.get()?.space, n)
    });
    // The width of the band, told apart at [`ONE_LINE`] and [`ONE_LINE_LIVE`] only.
    let wide: Signal<(bool, bool)> = signal((true, true));
    let grown = crate::kit::data_font::scale().max(1.0);
    let measure = view().flex_none().w_full().on_layout(move |b: &Bounds<Points>| {
        let width = b.size.width.0;
        let now = (width >= ONE_LINE * grown, width >= ONE_LINE_LIVE * grown);
        if wide.get_untracked() != now {
            wide.set(now);
        }
    });
    measure.child(dynamic(move || {
        #[cfg(any(test, feature = "testing"))]
        crate::diagnostics::probe::ran(|c| &mut c.time_band_builds);
        // The rows up to the current one stay as they were while the Build does.
        let (Some(build), Some(n), Some(origin)) = (w.build.get(), w.selected.get(), origin.get()) else { return view() };
        below.get();
        let Some(sp) = w.file.get_untracked() else { return view() };
        let found = looked.with(|l| l.as_ref().filter(|(b, r, _)| *b == build && *r == n).map(|(_, _, l)| *l));
        let process = sp.space.parsed(n, 1).into_iter().next().and_then(|r| crate::live::ui::process_name_of_row(w, &r));
        let mut rows = band(&sp.space, n, origin, found, process.as_deref());
        let live = matches!(origin, Origin::Break(_));
        let (plain, with_break) = wide.get();
        let strip = view().flex_none().px_2().py_1().bg(theme().muted).border_b(px(1.0)).border_color(theme().border).test_id("time-band");
        if if live { with_break } else { plain } {
            return rows.into_iter().fold(strip.flex_row().items_center().gap_x_3().h(px(size::text_h(ROW_H) + 9.0)), |v, s| v.child(band_item(w, s, false)));
        }
        let slots: &[&[Kind]] = &[&[Kind::Prev], &[Kind::Module, Kind::Process], &[Kind::Next], &[Kind::First], &[Kind::Break]];
        slots.iter().take(if live { 5 } else { 4 }).fold(strip.gap(px(1.0)), |v, kinds| {
            let item = rows.iter().position(|s| kinds.contains(&s.kind)).map(|i| rows.remove(i));
            v.child(match item {
                Some(s) => band_item(w, s, true),
                None => view().h(px(size::text_h(ROW_H))),
            })
        })
    }))
}

/// The process of the current line, when it is a Logcat line of an app whose
/// process is running: "Process   4127 · com.example.maps:remote", under the
/// Time band. Said beside the line, never written into it (ADR-0007); nothing
/// for a line of another source or of a process that is gone.
pub(super) fn process_band(w: Ws) -> View {
    // The current line's Log Space, source and `pid`: read again for another line, not for a batch.
    let line = computed(move || {
        w.build.get()?;
        let n = w.selected.get()?;
        let sp = w.file.get_untracked()?;
        let r = sp.space.parsed(n, 1).into_iter().next()?;
        let pid = r.field("pid").0.to_string();
        (!pid.is_empty()).then(|| (sp.id, r.source.to_string(), pid))
    });
    // What the band says: the `pid` and its process, as its source listed them last.
    let said = computed(move || {
        let (id, source, pid) = line.get()?;
        let name = w.live.info().with(|m| m.get(&id).and_then(|i| crate::live::ui::process_name(i, &source, &pid)))?;
        Some((pid, name))
    });
    view().flex_none().child(dynamic(move || {
        #[cfg(any(test, feature = "testing"))]
        crate::diagnostics::probe::ran(|c| &mut c.process_band_builds);
        let Some((pid, name)) = said.get() else { return view() };
        let value = format!("{pid} · {name}");
        view()
            .flex_none()
            .px_2()
            .py_1()
            .bg(theme().muted)
            .border_b(px(1.0))
            .border_color(theme().border)
            .test_id("process-band")
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_x_3()
                    .px_1p5()
                    .child(ui("Process").flex_grow(1.0).font_family(sans()).text_xs().text_color(theme().muted_foreground))
                    .child(
                        view()
                            .flex_row()
                            .min_w(px(0.0))
                            .flex_shrink(1.0)
                            .tooltip(crate::kit::overlay::tip_wrapped(value.clone()))
                            .child(mono(value).flex_shrink(1.0).min_w(px(0.0)).truncate().text_xs().text_color(theme().fg_2()).test_id("process-band-value")),
                    ),
            )
    }))
}

/// "Previous DB +1.2 s": pressed, its line becomes the current line. `stacked`:
/// a row of its own, the value at its end.
fn band_item(w: Ws, s: Since, stacked: bool) -> View {
    let to = s.mark.row();
    let id = s.kind.test_id();
    // Only the label of the MODULE or process can be long: it gives way first.
    let named = matches!(s.kind, Kind::Module | Kind::Process);
    let label = ui(s.label.clone()).min_w(px(0.0)).truncate().font_family(sans()).text_xs().text_color(theme().muted_foreground).test_id(&format!("{id}-label"));
    let label = if stacked { label.flex_grow(1.0) } else { label };
    let row = view()
        .flex_row()
        .items_center()
        .h(px(size::text_h(ROW_H)))
        .min_w(px(0.0))
        .gap_x_1p5()
        .px_1p5()
        .rounded_md()
        .test_id(id)
        .child(label)
        .child(mono(s.mark.text()).flex_none().text_xs().text_color(if to.is_some() { theme().fg_2() } else { theme().faint() }).test_id(&format!("{id}-value")));
    let row = if named { row.flex_shrink(1.0).tooltip(crate::kit::overlay::tip_wrapped(s.label)) } else { row.flex_none() };
    match to {
        Some(to) => row.hover_bg().label("Go to the line it is measured against").on_press(move || crate::spaces::show::show_line(w, to)),
        None => row,
    }
}
