//! The tab's keys, and its tests.

use crate::otel::traces::ByPtr;
use crate::otel::traces::Pane;
use crate::otel::traces::Tab;
use crate::otel::traces::Visible;
use crate::otel::traces::fold_key;
use crate::otel::traces::parent_row;
use log_core::telemetry::assemble::TraceTree;
use crate::ws::*;
use nsh_core::prelude::*;

/// `j`/`k`/Enter while the list has the keyboard; ↑/↓/←/→ in the waterfall.
pub(super) fn keys(w: Ws, tab: Tab) -> View {
    let _ = w;
    let list_keys = when(move || tab.pane.get() == Some(Pane::List), move || {
        let o = KeyOptions { for_focus: true, ..KeyOptions::default() };
        let step = move |d: isize| {
            let n = tab.traces.with(Visible::len);
            if n == 0 {
                return;
            }
            let at = (tab.cursor.get_untracked() as isize + d).clamp(0, n as isize - 1) as usize;
            tab.cursor.set(at);
            if let Some(t) = tab.traces.with_untracked(|v| v.get(at)) {
                tab.trace.set(Some(t.trace_id));
                tab.span.set(None);
            }
        };
        on_key_with("j", o, move |_| step(1));
        on_key_with("k", o, move |_| step(-1));
        on_key_with("down", o, move |_| step(1));
        on_key_with("up", o, move |_| step(-1));
        on_key_with("enter", o, move |_| tab.fall_ref.focus());
        view()
    });
    let fall_keys = when(move || tab.pane.get() == Some(Pane::Waterfall), move || {
        let o = KeyOptions { for_focus: true, ..KeyOptions::default() };
        // The chosen row's place among the rows in sight.
        let at = move || -> Option<(ByPtr<TraceTree>, usize, usize)> {
            let t = tab.tree.get_untracked()?;
            let key = tab.span.get_untracked();
            let rows = tab.rows.get_untracked();
            let pos = key.and_then(|k| rows.iter().position(|&n| fold_key(&t.rows[n]) == k)).unwrap_or(0);
            let n = *rows.get(pos)?;
            Some((t, pos, n))
        };
        let step = move |d: isize| {
            let Some((t, pos, _)) = at() else { return };
            let rows = tab.rows.get_untracked();
            let p = (pos as isize + d).clamp(0, rows.len() as isize - 1) as usize;
            tab.span.set(Some(fold_key(&t.rows[rows[p]])));
        };
        on_key_with("down", o, move |_| step(1));
        on_key_with("up", o, move |_| step(-1));
        on_key_with("j", o, move |_| step(1));
        on_key_with("k", o, move |_| step(-1));
        on_key_with("left", o, move |_| {
            let Some((t, _, n)) = at() else { return };
            let mut f = tab.folds.get_untracked();
            if f.fold(&t.rows[n]) {
                tab.folds.set(f);
            } else if let Some(p) = parent_row(&t, n) {
                tab.span.set(Some(fold_key(&t.rows[p])));
            }
        });
        on_key_with("right", o, move |_| {
            let Some((t, _, n)) = at() else { return };
            let mut f = tab.folds.get_untracked();
            if f.unfold(&t.rows[n]) {
                tab.folds.set(f);
            }
        });
        view()
    });
    view().absolute().w(px(0.0)).h(px(0.0)).child(list_keys).child(fall_keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::otel::{ListFilter, SortBy};
    use crate::otel::traces::{count_text, fold_key, left_out_text, log_marks, row_says, FoldKey, MARKS_ALL, Bar, LabelAt, LabelSide, bar_label, date_time_text, day_time_text, label_at, lane_width, of_many_days, shows_service, CHOOSE_READER, FOLD_ABOVE, Folds, LANE_MIN, LIST_MIN, LinkGuard, MIN_BAR, NAME_MIN, NO_TELEMETRY, SERVICE_COLORS, Split, TELEMETRY_READER, WATERFALL_MIN, Widths, bar, diag_text, drag_range, dragged, duration_text, empty_text, fit, log_dots, no_telemetry_text, rows_in_sight, scale_steps, service_color, share_of_trace, time_text, visible_traces};
    use log_core::telemetry::{SpanId, TraceId};
    use log_core::telemetry::assemble::{NodeKind, TraceSummary, TreeRow};
    use log_core::telemetry::diag::{DiagGroup, Level};
    use log_core::telemetry::assemble::{LogRef, SpanCore};
    use log_core::telemetry::{Severity, Src, SpanKind, StatusCode};
    use std::sync::Arc;

    fn summary(id: u8, name: &str, service: &str, start: u64, dur: u64, errors: usize) -> TraceSummary {
        let mut t = [0u8; 16];
        t[0] = id;
        TraceSummary {
            trace_id: TraceId(t),
            root_name: Arc::from(name),
            root_service: Arc::from(service),
            has_root: true,
            start_ns: start,
            end_ns: start + dur,
            span_count: 3,
            error_count: errors,
        }
    }

    fn row(id: u8, depth: usize, start: u64, end: u64, has_children: bool) -> TreeRow {
        let mut s = [0u8; 8];
        s[0] = id;
        TreeRow {
            kind: NodeKind::Span,
            depth,
            span: SpanCore {
                span_id: SpanId(s),
                parent: None,
                name: Arc::from("s"),
                service: Arc::from("api"),
                kind: SpanKind::default(),
                status: StatusCode::default(),
                start_ns: Some(start),
                end_ns: Some(end),
                src: Src { file: 0, line: id as u64 },
                src_count: 1,
                end_src: None,
                end_count: 0,
            },
            start_ns: start,
            end_ns: end,
            open: false,
            clock_skew: false,
            has_children,
            logs: vec![],
        }
    }

    fn tree(rows: Vec<TreeRow>) -> TraceTree {
        TraceTree { trace_id: TraceId([7; 16]), start_ns: 1_000, end_ns: 2_000, rows, logs: vec![] }
    }

    #[test]
    fn the_list_is_by_start_and_sorts_by_duration_or_errors() {
        let all = vec![summary(1, "GET /a", "api", 30, 5, 0), summary(2, "POST /orders", "api", 10, 50, 1), summary(3, "job", "worker", 20, 20, 3)];
        let f = ListFilter::default();
        let names = |v: Vec<TraceSummary>| v.iter().map(|t| t.root_name.to_string()).collect::<Vec<_>>();
        assert_eq!(names(visible_traces(&all, &f, SortBy::Start)), ["POST /orders", "job", "GET /a"]);
        assert_eq!(names(visible_traces(&all, &f, SortBy::Duration)), ["POST /orders", "job", "GET /a"]);
        assert_eq!(names(visible_traces(&all, &f, SortBy::Errors)), ["job", "POST /orders", "GET /a"]);
    }

    #[test]
    fn the_filter_takes_a_trace_id_start_a_name_a_service_or_errors_only() {
        let mut a = summary(0x5b, "GET /a", "api", 0, 1, 0);
        a.trace_id.0[1] = 0x8e;
        let all = vec![a, summary(2, "POST /orders", "checkout", 1, 1, 1)];
        let by = |text: &str, errors_only| visible_traces(&all, &ListFilter { text: text.into(), errors_only }, SortBy::Start).len();
        assert_eq!(by("5b8e", false), 1);
        assert_eq!(by("8e", false), 0, "a trace id matches from its start only");
        assert_eq!(by("orders", false), 1);
        assert_eq!(by("CHECK", false), 1);
        assert_eq!(by("", true), 1);
        assert_eq!(by("api", true), 0);
    }

    #[test]
    fn the_group_of_logs_says_how_many_and_keeps_its_marks_in_the_trace() {
        let log = |time_ns, severity, line| LogRef { time_ns, span_id: None, severity, src: Src { file: 0, line }, count: 1, nth: 0 };
        let mut r = row(0, 0, 500, 2_500, false);
        r.kind = NodeKind::LogGroup;
        r.span.name = Arc::from("Logs with no span");
        r.logs = vec![log(500, Severity::INFO, 1), log(2_500, Severity::INFO, 2)];
        let t = tree(vec![r.clone()]);
        assert_eq!(row_says(&r), "Logs with no span (2). These log records name no span of this trace that was read.");
        assert_eq!(fold_key(&r), FoldKey::LogGroup);
        assert_eq!(log_marks(&t, &r), [(0.0, 0), (1.0, 1)], "outside the trace's times: at its ends");
        assert_eq!(bar(&t, &r), Bar { left: 0.0, width: 1.0 });
        // Many on one place: one mark, the error's.
        r.logs = (0..=MARKS_ALL as u64).map(|i| log(1_500, if i == 7 { Severity::ERROR } else { Severity::INFO }, i)).collect();
        assert_eq!(log_marks(&t, &r), [(0.5, 7)]);
    }

    #[test]
    fn the_head_says_what_is_in_no_list_only_when_there_is_any() {
        assert_eq!(left_out_text(0, 0), "");
        assert_eq!(left_out_text(1, 0), "1 trace with only logs");
        assert_eq!(left_out_text(0, 1_204), "1,204 logs with no trace id");
        assert_eq!(left_out_text(2, 1), "2 traces with only logs · 1 log with no trace id");
    }

    #[test]
    fn the_count_is_of_all_traces_while_filtered() {
        assert_eq!(count_text(120, 120, false), "120 traces");
        assert_eq!(count_text(3, 120, true), "3 of 120 traces");
        assert_eq!(count_text(1, 1, true), "1 of 1 trace");
        assert_eq!(count_text(0, 1_204, true), "0 of 1,204 traces");
    }

    #[test]
    fn a_folded_row_hides_its_descendants_only() {
        // 0
        // ├ 1
        // │ └ 2
        // └ 3
        let t = tree(vec![row(0, 0, 1000, 2000, true), row(1, 1, 1000, 1500, true), row(2, 2, 1100, 1200, false), row(3, 1, 1500, 2000, false)]);
        let mut f = Folds::opening(&t);
        assert_eq!(rows_in_sight(&t, &f), [0, 1, 2, 3]);
        assert!(f.fold(&t.rows[1]));
        assert_eq!(rows_in_sight(&t, &f), [0, 1, 3]);
        assert!(!f.fold(&t.rows[3]), "a row with no children does not fold");
        assert_eq!(parent_row(&t, 3), Some(0));
        f.toggle(&t.rows[0]);
        assert_eq!(rows_in_sight(&t, &f), [0]);
        f.toggle(&t.rows[0]);
        assert_eq!(rows_in_sight(&t, &f), [0, 1, 3], "the inner fold is kept");
    }

    #[test]
    fn a_big_trace_opens_folded_from_depth_three_and_keeps_its_folds_as_it_grows() {
        let mut rows = vec![row(0, 0, 1000, 2000, true), row(1, 1, 1000, 2000, true), row(2, 2, 1000, 2000, true), row(3, 3, 1000, 2000, true)];
        rows.extend((0..FOLD_ABOVE).map(|i| {
            let mut r = row(4, 4, 1000, 1001, false);
            r.span.span_id.0[1..5].copy_from_slice(&(i as u32).to_le_bytes());
            r
        }));
        let t = tree(rows);
        let f = Folds::opening(&t);
        assert_eq!(rows_in_sight(&t, &f), [0, 1, 2, 3]);
        assert!(f.says_folded());
        let small = tree(vec![row(0, 0, 1000, 2000, true), row(1, 1, 1000, 2000, false)]);
        assert!(Folds::opening(&small).folded.is_empty());
        let mut kept = Folds::opening(&small);
        kept.fold(&small.rows[0]);
        assert_eq!(kept.clone().for_tree(&small), kept, "the same trace keeps its folds");
        let mut other = small.clone();
        other.trace_id = TraceId([9; 16]);
        assert!(kept.for_tree(&other).folded.is_empty(), "another trace opens with its own");
    }

    #[test]
    fn bars_and_log_dots_sit_on_the_traces_time_axis() {
        let mut r = row(1, 1, 1_250, 1_750, false);
        r.logs.push(log_core::telemetry::assemble::LogRef { time_ns: 1_380, span_id: None, severity: Default::default(), src: Src { file: 0, line: 9 }, count: 1, nth: 0 });
        let t = tree(vec![row(0, 0, 1000, 2000, true), r.clone()]);
        assert_eq!(bar(&t, &t.rows[0]), Bar { left: 0.0, width: 1.0 });
        assert_eq!(bar(&t, &r), Bar { left: 0.25, width: 0.5 });
        assert!((log_dots(&t, &r)[0] - 0.38).abs() < 1e-6);
        assert_eq!(share_of_trace(&t, &r), 50);
        let dot = bar(&t, &row(2, 1, 2_000, 2_000, false));
        assert!(dot.width >= MIN_BAR && dot.left + dot.width <= 1.0 + 1e-6, "a span of no length at the end still shows: {dot:?}");
    }

    #[test]
    fn a_service_keeps_its_color_and_durations_read_well() {
        assert_eq!(service_color("checkout"), service_color("checkout"));
        assert!(service_color("api") < SERVICE_COLORS);
        assert_eq!(duration_text(850), "850 ns");
        assert_eq!(duration_text(4_200), "4 µs");
        assert_eq!(duration_text(2_500_000), "2.5 ms");
        assert_eq!(duration_text(182_000_000), "182 ms");
        assert_eq!(duration_text(4_200_000_000), "4.2 s");
        assert_eq!(duration_text(125_000_000_000), "2 m 05 s");
        assert_eq!(time_text(1_796_551_512_481_000_000), "10:05:12.481");
    }

    #[test]
    fn a_rows_text_stands_after_its_bar_else_before_it_else_inside_and_never_leaves_the_lane() {
        let at = |left, width| label_at(Bar { left, width }, 200.0, 40.0);
        assert_eq!(at(0.0, 0.5), Some(LabelAt { side: LabelSide::After, left: 104.0 }));
        assert_eq!(at(0.5, 0.5), Some(LabelAt { side: LabelSide::Before, left: 56.0 }));
        assert_eq!(at(0.0, 1.0), Some(LabelAt { side: LabelSide::Inside, left: 4.0 }));
        assert_eq!(label_at(Bar { left: 0.2, width: 0.6 }, 60.0, 40.0), None, "no room after, before or in it");
        assert_eq!(label_at(Bar { left: 0.0, width: 1.0 }, 30.0, 40.0), None, "wider than the lane");
        assert_eq!(label_at(Bar { left: 0.0, width: 1.0 }, 0.0, 40.0), None);
    }

    #[test]
    fn the_service_is_dropped_before_the_duration() {
        let bar = Bar { left: 0.0, width: 0.1 };
        let text = |lane| bar_label(bar, lane, Some("checkout"), "182 ms").map(|(t, _)| t);
        assert_eq!(text(400.0).as_deref(), Some("checkout · 182 ms"));
        assert_eq!(text(80.0).as_deref(), Some("182 ms"));
        assert_eq!(text(20.0), None);
    }

    #[test]
    fn a_row_writes_its_service_where_it_differs_from_its_parents_and_its_label_always() {
        let mut other = row(2, 1, 1000, 1500, false);
        other.span.service = Arc::from("db");
        let t = tree(vec![row(0, 0, 1000, 2000, true), row(1, 1, 1000, 1500, false), other]);
        assert_eq!([0, 1, 2].map(|i| shows_service(&t, i)), [true, false, true]);
        assert_eq!(row_says(&t.rows[1]), "s · api · 500 ns");
    }

    #[test]
    fn open_all_ends_the_folds_a_big_trace_opened_with_and_what_is_said_of_them() {
        let mut f = Folds::default();
        assert!(!f.says_folded());
        f.folded.insert(crate::otel::traces::FoldKey::VirtualRoot);
        assert!(!f.says_folded(), "a fold the user made");
        f.opened_folded = true;
        assert!(f.says_folded());
        f.open_all();
        assert!(f.folded.is_empty() && !f.says_folded());
    }

    #[test]
    fn times_are_utc_with_a_date_once_the_traces_are_of_two_days() {
        let t = 1_796_551_512_481_000_000;
        assert_eq!(date_time_text(t), "2026-12-06 10:05:12.481 UTC");
        assert_eq!(day_time_text(t), "12-06 10:05:12");
        assert!(!of_many_days([]));
        assert!(!of_many_days([t, t + 1_000_000_000]));
        assert!(of_many_days([t, t + 86_400_000_000_000]));
    }

    #[test]
    fn the_lane_is_the_waterfall_less_the_names() {
        let f = fit(1600.0, Widths::default(), true);
        assert_eq!(lane_width(&f), 980.0 - 16.0 - 240.0 - 6.0);
    }

    #[test]
    fn the_tabs_own_move_does_not_come_back_to_it() {
        let mut g = LinkGuard::default();
        assert!(g.should_follow(5), "a move the user made in the Main View");
        g.send(12);
        assert!(!g.should_follow(12), "the echo of the tab's own move");
        assert!(g.should_follow(12), "only once");
        g.send(3);
        assert!(g.should_follow(4), "the user moved on before the echo");
    }

    #[test]
    fn a_wide_tab_gives_every_part_the_width_it_was_set_to() {
        let f = fit(1600.0, Widths::default(), true);
        assert_eq!((f.list, f.detail, f.name, f.overlay), (300.0, 320.0, 240.0, false));
        assert_eq!(f.fall, 980.0);
    }

    #[test]
    fn a_narrow_tab_keeps_the_waterfall_and_lays_the_details_over_it() {
        // 440 px, the group's narrowest: the list gives way down to its least, the waterfall keeps its room.
        let f = fit(440.0, Widths::default(), true);
        assert_eq!(f.list, LIST_MIN);
        assert!(f.overlay, "the details over the waterfall");
        assert_eq!(f.fall, 240.0);
        assert_eq!(f.detail, 240.0, "at most the waterfall's width, never under its least");
        // Without details nothing lies over it.
        let f = fit(440.0, Widths::default(), false);
        assert!(!f.overlay);
        assert_eq!(f.detail, 0.0);
    }

    #[test]
    fn the_details_lie_beside_the_waterfall_once_they_fit() {
        let w = Widths::default();
        assert!(fit(300.0 + 240.0 + 319.0, w, true).overlay);
        assert!(!fit(300.0 + 240.0 + 320.0, w, true).overlay);
    }

    #[test]
    fn the_name_column_leaves_the_bars_their_lane() {
        let f = fit(700.0, Widths { name: 900.0, ..Widths::default() }, false);
        assert_eq!(f.name, f.fall - LANE_MIN);
        let f = fit(700.0, Widths { name: 10.0, ..Widths::default() }, false);
        assert_eq!(f.name, NAME_MIN);
    }

    #[test]
    fn a_drag_stops_where_another_part_would_get_too_narrow() {
        let f = fit(1200.0, Widths::default(), true);
        let r = drag_range(Split::List, 1200.0, &f);
        assert_eq!(r, (LIST_MIN, 1200.0 - WATERFALL_MIN - 320.0));
        assert_eq!(dragged(Split::List, 300.0, 5000.0, r), r.1);
        assert_eq!(dragged(Split::List, 300.0, -5000.0, r), LIST_MIN);
        // The details' splitter is their left edge: going left makes them wider.
        let r = drag_range(Split::Detail, 1200.0, &f);
        assert_eq!(dragged(Split::Detail, 320.0, -100.0, r), 420.0);
        assert_eq!(dragged(Split::Detail, 320.0, -5000.0, r), 1200.0 - 300.0 - WATERFALL_MIN);
        let r = drag_range(Split::Name, 1200.0, &f);
        assert_eq!(r.1, f.fall - LANE_MIN);
    }

    #[test]
    fn the_time_scale_has_as_many_labels_as_its_lane_holds() {
        assert_eq!(scale_steps(0.0), 1);
        assert_eq!(scale_steps(153.0), 1);
        assert_eq!(scale_steps(250.0), 2);
        assert_eq!(scale_steps(2000.0), 4);
    }

    #[test]
    fn widths_are_kept_as_text_and_a_bad_line_keeps_its_default() {
        let w = Widths { list: 412.0, detail: 280.0, name: 199.0 };
        assert_eq!(Widths::from_text(&w.to_text()), w);
        let got = Widths::from_text("list\tabc\ndetail\t-4\nname\t150\nother\t9\n");
        assert_eq!(got, Widths { name: 150.0, ..Widths::default() });
        assert_eq!(Widths::from_text(""), Widths::default());
    }

    #[test]
    fn a_plugins_diagnostic_names_it_and_its_version() {
        use log_core::telemetry::convert::Reason;
        let g = DiagGroup { field: "trace id", reason: Reason::Said("not hex/uuid/base64".into()), level: Level::Error, count: 120, first: Src { file: 0, line: 4 } };
        assert_eq!(diag_text(Some("logcat-otel 0.1.0"), &g), "logcat-otel 0.1.0 · trace id: not hex/uuid/base64");
        assert_eq!(diag_text(None, &g), "trace id: not hex/uuid/base64");
    }

    #[test]
    fn the_empty_tab_names_a_plugin_not_installed_before_any_error() {
        assert_eq!(empty_text(Some("logcat-otel"), 1, Some("plugin: logcat-otel is not installed"), 3), "Plugin logcat-otel is not installed");
        assert_eq!(empty_text(None, 3, Some("span id: missing"), 9), "No span was read: 3 lines could not be read. The most common: span id: missing");
        assert_eq!(empty_text(None, 0, None, 0), "No span was read from this Log Space's lines.");
        assert_eq!(empty_text(None, 0, None, 1), "1 log record was read, but no spans.");
        assert_eq!(empty_text(None, 0, None, 1_204), "1,204 log records were read, but no spans.");
    }

    #[test]
    fn show_traces_without_telemetry_names_the_log_format() {
        assert!(no_telemetry_text(Some("Logcat (threadtime)")).contains("Logcat (threadtime) has no Reader Plugin"));
        assert_eq!(no_telemetry_text(None), NO_TELEMETRY);
        assert_eq!((TELEMETRY_READER, CHOOSE_READER), ("Telemetry Reader…", "Choose a Reader Plugin…"));
    }
}
