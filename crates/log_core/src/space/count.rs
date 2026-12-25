//! Rows of a Log Space counted by group: what is read around a [`Counter`]. Both MCP servers count through here.

use super::space::Space;
use crate::row_count::Counter;
use crate::row_set::RowSet;

/// The most rows parsed at a time.
const RUN: usize = 1024;

impl Space {
    fn is_continuation(&self, row: usize) -> bool {
        self.row_time(row).is_some_and(|(_, continuation)| continuation)
    }

    /// Each Continuation Line of `rows` as its Parent Line.
    pub fn as_parents(&self, rows: &RowSet) -> RowSet {
        rows.into_iter().map(|n| if self.is_continuation(n) { self.timed_row(n).unwrap_or(n) } else { n }).collect()
    }

    /// Adds `rows` to `counter` (blocking); a Continuation Line counts as its
    /// Parent Line. `None` once `cancel` says to stop.
    pub fn count_rows(&self, rows: &RowSet, counter: &mut Counter, cancel: &dyn Fn() -> bool) -> Option<()> {
        let columns = counter.columns();
        let rows = self.as_parents(rows);
        let mut rows = rows.into_iter().peekable();
        while let Some(from) = rows.next() {
            if cancel() {
                return None;
            }
            let mut n = 1;
            while n < RUN && rows.next_if_eq(&(from + n)).is_some() {
                n += 1;
            }
            for (i, row) in self.parsed(from, n).iter().enumerate() {
                // A Continuation Line whose Parent Line has no time stays itself.
                if self.is_continuation(from + i) {
                    continue;
                }
                let values: Vec<Option<&str>> = columns
                    .iter()
                    .map(|c| {
                        let v = match c.as_str() {
                            "level" => row.level(),
                            "module" => row.tag(),
                            "source" => &row.source,
                            field => row.field(field).0,
                        };
                        (!v.is_empty()).then_some(v)
                    })
                    .collect();
                counter.add(&values, self.own_time(from + i), row.time());
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "2026-12-08 10:00:00.000 INFO [DB] open\n\
2026-12-08 10:00:01.240 ERROR [DB] query failed\n    at db.Pool.run\n    at db.Pool.get\n\
2026-12-08 10:01:02.000 ERROR [API] timeout\n";

    fn space(tag: &str) -> Space {
        let path = std::env::temp_dir().join(format!("log_core_count_{tag}_{}.log", std::process::id()));
        std::fs::write(&path, LOG).unwrap();
        let space = Space::open("count".into(), std::slice::from_ref(&path), 4, 2).unwrap();
        let _ = std::fs::remove_file(&path);
        space
    }

    fn counter(by: &str) -> Counter {
        Counter::parse(&[by.to_string()], &[]).unwrap()
    }

    #[test]
    fn a_stack_trace_is_one_row_with_its_parent_line() {
        let s = space("parents");
        assert_eq!(s.len(), 5);
        let mut all = counter("module");
        s.count_rows(&(0..s.len()).collect(), &mut all, &|| false).unwrap();
        let table = all.finish(20);
        assert_eq!(table.total, 3, "{}", table.text);
        // Its lines alone count the row they belong to, once.
        let mut trace = counter("1m");
        s.count_rows(&RowSet::from(vec![2, 3]), &mut trace, &|| false).unwrap();
        assert_eq!(trace.finish(20).text, "time\trows\n2026-12-08 10:00\t1\n");
    }

    #[test]
    fn it_stops_when_told() {
        let s = space("stop");
        assert!(s.count_rows(&(0..s.len()).collect(), &mut counter("level"), &|| true).is_none());
    }
}
