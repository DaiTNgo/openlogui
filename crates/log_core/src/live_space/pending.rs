//! Held: what came for one file while its Log Space is Paused, at most a
//! Live Window of lines. The lines past it leave as they leave the Live
//! Window while it reads: the oldest first, counted, under one Break
//! (`BreakKind::Skipped`, as a source counts what it could not keep).

use super::file::Partly;
use crate::breaks::BreakKind;
use crate::live::SourceEvent;
use std::collections::VecDeque;

/// What came while Paused, applied on Resume in the order it came.
#[derive(Debug, Default)]
pub(super) struct Pending {
    events: VecDeque<(SourceEvent, Partly)>,
    /// The new lines in `events` (not the older ones Load more read).
    lines: usize,
    /// The lines that left `events` since it was last empty.
    left: usize,
}

/// The new lines an event adds at the end of its file.
fn lines_of(ev: &SourceEvent) -> usize {
    match ev {
        SourceEvent::Append { lines, .. } | SourceEvent::Tail { lines, .. } => lines.len(),
        _ => 0,
    }
}

fn starts_generation(ev: &SourceEvent) -> bool {
    match ev {
        SourceEvent::Break { kind } => kind.starts_generation(),
        SourceEvent::Marker { starts_generation, .. } => *starts_generation,
        _ => false,
    }
}

impl Pending {
    pub(super) fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// The lines that left it for the Live Window.
    pub(super) fn left(&self) -> usize {
        self.left
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Adds an event. One that would change nothing when applied is not kept,
    /// so a file whose lines are all outside the Scope adds nothing either.
    pub(super) fn push(&mut self, ev: SourceEvent, partly: Partly) {
        let lines = lines_of(&ev);
        match &ev {
            SourceEvent::Append { .. } | SourceEvent::Tail { .. } if lines == 0 => return,
            // `LiveFile::apply` does nothing with these.
            SourceEvent::Inode(_) | SourceEvent::TotalLines(_) | SourceEvent::Progress(_) | SourceEvent::Run { .. } | SourceEvent::TerminalChanged => return,
            // Only the last of two Checkpoints with nothing between them counts.
            SourceEvent::Checkpoint { .. } if matches!(self.events.back(), Some((SourceEvent::Checkpoint { .. }, _))) => {
                self.events.pop_back();
            }
            _ => {}
        }
        self.lines += lines;
        self.events.push_back((ev, partly));
    }

    /// The oldest event, to apply.
    pub(super) fn pop_front(&mut self) -> Option<(SourceEvent, Partly)> {
        let Some((ev, partly)) = self.events.pop_front() else {
            self.left = 0;
            return None;
        };
        self.lines -= lines_of(&ev);
        Some((ev, partly))
    }

    /// Keeps the newest `window` lines: the older ones go, and a Break with
    /// their count stands where they were. Returns how many of those that
    /// went were appended (`LiveFile::waiting` counts them).
    pub(super) fn trim(&mut self, window: usize) -> usize {
        let mut over = self.lines.saturating_sub(window.max(1));
        if over == 0 {
            return 0;
        }
        self.lines -= over;
        self.left += over;
        // The count of an earlier trim is met again on the way: one Break says them all.
        let (mut gone, mut appended) = (over, 0);
        let mut above = Vec::new();
        while over > 0 {
            let Some((mut ev, mut partly)) = self.events.pop_front() else { break };
            let is_new = matches!(ev, SourceEvent::Append { .. });
            if let SourceEvent::Append { lines, bytes, .. } | SourceEvent::Tail { lines, bytes, .. } = &mut ev {
                let k = lines.len().min(over);
                over -= k;
                if is_new {
                    appended += k;
                }
                if k == lines.len() {
                    continue;
                }
                if bytes.len() == lines.len() {
                    bytes.drain(..k);
                }
                lines.drain(..k);
                partly.retain(|(at, _)| *at >= k);
                for (at, _) in &mut partly {
                    *at -= k;
                }
                self.events.push_front((ev, partly));
                continue;
            }
            match ev {
                SourceEvent::Break { kind: BreakKind::Skipped(n) } => gone += n as usize,
                ev => above.push((ev, partly)),
            }
        }
        let count = u32::try_from(gone).unwrap_or(u32::MAX);
        self.events.push_front((SourceEvent::Break { kind: BreakKind::Skipped(count) }, Partly::new()));
        // Of what stood above the lines that went, only what says something of the lines after
        // them stays: a Break between two lines that went goes with them, and so does a
        // Checkpoint (the next batch brings its own).
        let generation = above.iter().rposition(|(ev, _)| starts_generation(ev));
        let changed = above.iter().rposition(|(ev, _)| matches!(ev, SourceEvent::CommandChanged { .. }));
        for (i, e) in above.into_iter().enumerate().rev() {
            let stays = match &e.0 {
                // Older lines the user asked for go above everything held.
                SourceEvent::Backfill { .. } | SourceEvent::Earlier { .. } | SourceEvent::EarlierAvailable(_) => true,
                SourceEvent::Break { kind: BreakKind::LeftWindow } => true,
                _ => Some(i) == generation || Some(i) == changed,
            };
            if stays {
                self.events.push_front(e);
            }
        }
        appended
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn append(from: usize, to: usize) -> SourceEvent {
        SourceEvent::Append { lines: (from..to).map(|i| i.to_string()).collect(), bytes: (from..to).map(|i| i as u32).collect(), streams: None, arrival_ms: None }
    }

    fn checkpoint(server_end: u64) -> SourceEvent {
        SourceEvent::Checkpoint { generation: 0, inode: None, server_end, head_hash: 0, tail_hash: 0 }
    }

    fn rotated() -> SourceEvent {
        SourceEvent::Break { kind: BreakKind::Rotated }
    }

    fn skipped(n: u32) -> SourceEvent {
        SourceEvent::Break { kind: BreakKind::Skipped(n) }
    }

    fn all(p: &mut Pending) -> Vec<SourceEvent> {
        std::iter::from_fn(|| p.pop_front()).map(|(ev, _)| ev).collect()
    }

    #[test]
    fn the_newest_lines_stay_under_one_count() {
        let mut p = Pending::default();
        p.push(append(0, 4), Vec::new());
        assert_eq!((p.trim(5), p.left()), (0, 0), "within the window nothing goes");
        p.push(append(4, 8), Vec::new());
        assert_eq!((p.trim(5), p.left()), (3, 3));
        p.push(append(8, 14), Vec::new());
        assert_eq!((p.trim(5), p.left()), (6, 9));
        // Cut in the middle of a batch: its lengths are cut with it.
        assert_eq!(all(&mut p), [skipped(9), append(9, 14)]);
        assert_eq!((p.is_empty(), p.left()), (true, 0));
    }

    #[test]
    fn a_long_pause_keeps_a_bounded_number_of_events() {
        let mut p = Pending::default();
        for i in 0..10_000 {
            p.push(append(i, i + 1), Vec::new());
            p.push(checkpoint(i as u64), Vec::new());
            p.trim(20);
        }
        assert_eq!((p.lines, p.left()), (20, 9_980));
        assert!(p.events.len() <= 42, "{} events", p.events.len());
        // Nothing kept by the Scope: only the last Checkpoint stands for it all.
        let mut p = Pending::default();
        for i in 0..1_000 {
            p.push(append(0, 0), Vec::new());
            p.push(checkpoint(i), Vec::new());
        }
        assert_eq!(all(&mut p), [checkpoint(999)]);
    }

    #[test]
    fn breaks_between_lines_that_went_go_and_the_last_generation_stays() {
        let mut p = Pending::default();
        for ev in [append(0, 2), rotated(), append(2, 4), SourceEvent::Navigated { url: "/a".into() }, rotated(), append(4, 8), rotated(), append(8, 10)] {
            p.push(ev, Vec::new());
        }
        assert_eq!(p.trim(4), 6);
        assert_eq!(all(&mut p), [rotated(), skipped(6), append(6, 8), rotated(), append(8, 10)]);
    }

    #[test]
    fn a_line_kept_in_part_keeps_its_records_when_lines_above_it_go() {
        let mut p = Pending::default();
        p.push(append(0, 5), vec![(1, vec![0]), (3, vec![2])]);
        assert_eq!(p.trim(3), 2);
        p.pop_front();
        assert_eq!(p.pop_front(), Some((append(2, 5), vec![(1, vec![2])])));
    }
}
