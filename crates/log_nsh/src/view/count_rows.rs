//! Rows: Count, for agents (mcp-parity/19): how many rows by level, module, a field or a stretch of time, as
//! `log_mcp`'s `count` gives them (both count through `Space::count_rows`).
//!
//! It takes the Log Space as it is at the call, reads it off the UI thread and answers later; it stops
//! after [`DEADLINE`] or once nobody waits for the answer.

use super::cmds::{agent, space_of};
use crate::command::Command;
use crate::command::args::{Arg, ArgKind};
use crate::command::ctx::Ctx;
use log_core::palette::Tone;
use log_core::row_count::Counter;
use log_core::row_set::RowSet;
use log_core::search::{Bad, Compiled};
use log_core::search_scan::scan;
use log_core::space::Space;
use nsh_core::prelude::*;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long one count may run.
const DEADLINE: Duration = Duration::from_secs(30);

/// One count at a time: it reads the whole Log Space, and a scan takes the threads the user's Search needs.
static ONE: Mutex<()> = Mutex::new(());

const COUNT: &[Arg] = &[
    Arg::optional("by", ArgKind::Texts, "Up to two of: level, module, source, a detected column, or one stretch of time (10s, 1m, 1h, 1d). Left out: the total, with the first and last time."),
    Arg::optional("query", ArgKind::Text, "Only rows matching this Search Expression, as search_rows takes it."),
    Arg::optional("regex", ArgKind::Bool, "true: the query is one regex."),
    Arg::optional("filtered", ArgKind::Bool, "true: only rows passing the Filter and Time Range of the target's View."),
    Arg::optional("limit", ArgKind::Int, "How many groups to list, most rows first (default 20, or 200 by a stretch of time alone; at most 500). The others are summed on an \"other\" line, or by time on \"cut\" lines where they belong."),
];

/// Rows: Count.
pub fn commands() -> Vec<Command> {
    vec![agent("rows.count", "Rows", "Count", COUNT, count)]
}

/// What is counted, taken on the UI thread.
struct Ask {
    by: Vec<String>,
    search: Option<Compiled>,
    /// The rows passing the Filter (None: every row).
    pass: Option<Arc<RowSet>>,
    limit: Option<usize>,
}

fn count(cx: &Ctx) -> Result<Value, String> {
    let v = cx.tab_view()?;
    let sp = space_of(v)?;
    let regex = cx.flag("regex").unwrap_or(false);
    let search = match cx.text("query") {
        Some(q) => match Compiled::compile(q, regex, Tone::Light) {
            Ok(Some(c)) => Some(c),
            Ok(None) => return Err("The query is empty".into()),
            Err(Bad { message, .. }) => return Err(message),
        },
        None if regex => return Err("`regex` needs `query`".into()),
        None => None,
    };
    let ask = Ask {
        by: cx.arg("by").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
        search,
        pass: if cx.flag("filtered").unwrap_or(false) { v.passing_rows(sp.key())? } else { None },
        limit: cx.arg("limit").and_then(Value::as_i64).map(|n| usize::try_from(n).unwrap_or(1)),
    };
    let (slot, gone) = (cx.later(), cx.while_waited());
    let space = sp.space.clone();
    cx.w.root.run(|| {
        spawn(async move {
            let r = blocking(move || work(&space, &ask, &gone)).await.unwrap_or_else(|e| Err(format!("the count failed: {e}")));
            slot.try_set(Some(r));
        });
    });
    Ok(Value::Null)
}

/// Counts (blocking). `gone`: nobody waits for the answer any more.
fn work(space: &Space, ask: &Ask, gone: &AtomicBool) -> Result<Value, String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let until = Instant::now() + DEADLINE;
    let stop = || gone.load(Ordering::Relaxed) || Instant::now() >= until;
    let why = || {
        if gone.load(Ordering::Relaxed) {
            "The count was cancelled".to_string()
        } else {
            format!("The count took longer than {} s and was stopped", DEADLINE.as_secs())
        }
    };
    // Before the scan: an unknown column must not cost one.
    let mut counter = Counter::parse(&ask.by, &space.field_names())?;
    let found = match &ask.search {
        Some(search) => Some(scan(space, search, &stop).ok_or_else(why)?),
        None => None,
    };
    let rows = match (found, &ask.pass) {
        (Some(found), Some(pass)) => found.intersect(pass),
        (Some(found), None) => found,
        (None, Some(pass)) => RowSet::clone(pass),
        (None, None) => (0..space.len()).collect(),
    };
    space.count_rows(&rows, &mut counter, &stop).ok_or_else(why)?;
    let limit = counter.limit(ask.limit);
    let table = counter.finish(limit);
    Ok(json!({ "counted": table.total, "len": space.len(), "table": table.text }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by(names: &[&str]) -> Ask {
        Ask { by: names.iter().map(|n| n.to_string()).collect(), search: None, pass: None, limit: None }
    }

    #[test]
    fn it_counts_the_rows_that_pass_and_match() {
        let sp = crate::spaces::test_support::space_of("count_rows", 90);
        let go = AtomicBool::new(false);
        let all = work(&sp.space, &by(&["1m"]), &go).unwrap();
        assert_eq!(all, json!({ "counted": 90, "len": 90, "table": "time\trows\n2026-12-08 10:00\t60\n2026-12-08 10:01\t30\n" }));
        let ask = Ask { search: Compiled::compile("\"line 1\"", false, Tone::Light).ok().flatten(), pass: Some(Arc::new((0..15).collect())), ..by(&["1m"]) };
        // Lines 1 and 10 to 14.
        assert_eq!(work(&sp.space, &ask, &go).unwrap()["counted"], 6);
        assert!(work(&sp.space, &by(&["nope"]), &go).unwrap_err().contains("module"));
    }

    #[test]
    fn it_stops_once_nobody_waits() {
        let sp = crate::spaces::test_support::space_of("count_rows_gone", 5);
        assert_eq!(work(&sp.space, &by(&["level"]), &AtomicBool::new(true)).unwrap_err(), "The count was cancelled");
    }
}
