//! The Assembler thread: batches in, summaries made again, snapshots out.

use log_core::telemetry::assemble::Summaries;
use log_core::telemetry::{Assembler, ReadOut, TraceId, TraceSummary};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use super::{ListView, Model, Shared, Snapshot, trace_order};

/// The Assembler thread publishes a new snapshot at most this often while batches come.
pub const PUBLISH_EVERY: Duration = Duration::from_millis(100);
/// Batches waiting for the Assembler thread before the reader waits for it.
pub(super) const QUEUE: usize = 16;
/// Messages taken at a time before the Assembler thread looks whether to publish.
const DRAIN_MAX: usize = 64;

/// What the Assembler thread is sent.
pub(super) enum ToAsm {
    /// A batch of a file's light records.
    Batch { file: u32, out: ReadOut },
    /// The tab asked for something (`Shared::wanted`).
    Wake,
    /// A list of its own, the tab's left as it is: the snapshot it is of, and
    /// the numbers of its traces in order.
    List { view: ListView, reply: mpsc::SyncSender<(Arc<Snapshot>, Vec<u32>)> },
    /// This many builds were read through: publish what changed, then count them done.
    BuildDone(usize),
}

/// The Assembler thread (task 6.1): takes the batches, publishes snapshots.
/// Ends when the model and its reading thread are gone.
pub(super) fn assemble(sh: &Shared, rx: mpsc::Receiver<ToAsm>) {
    let mut st = AsmState { asm: Assembler::new(), view: ListView::default(), chosen: None, asked: 0, order: Arc::from(Vec::new()), named: None, version: 0 };
    // Records came since the last publish.
    let mut changed = false;
    let mut last = Instant::now().checked_sub(PUBLISH_EVERY).unwrap_or_else(Instant::now);
    loop {
        let first = if changed {
            match rx.recv_timeout(PUBLISH_EVERY.saturating_sub(last.elapsed())) {
                Ok(m) => Some(m),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match rx.recv() {
                Ok(m) => Some(m),
                Err(_) => return,
            }
        };
        if sh.stop.load(Ordering::Relaxed) {
            return;
        }
        let mut done = 0;
        let mut lists = Vec::new();
        let mut msgs: Vec<ToAsm> = first.into_iter().collect();
        while msgs.len() < DRAIN_MAX {
            match rx.try_recv() {
                Ok(m) => msgs.push(m),
                Err(_) => break,
            }
        }
        for m in msgs {
            match m {
                ToAsm::Batch { file, out } => {
                    st.asm.push_batch(file, out);
                    changed = true;
                }
                ToAsm::Wake => {}
                ToAsm::List { view, reply } => lists.push((view, reply)),
                ToAsm::BuildDone(n) => done += n,
            }
        }
        // An ask is published at once; batches at most every PUBLISH_EVERY.
        let asked = st.take_asks(sh);
        if asked || (changed && (done > 0 || !lists.is_empty() || last.elapsed() >= PUBLISH_EVERY)) {
            st.publish(sh, asked);
            changed = false;
            last = Instant::now();
        }
        // Answered from what was just published: every record taken is in it.
        for (view, reply) in lists {
            let snap = sh.snap.load_full();
            let order = st.order_for(&snap.summaries, &view);
            // Gone: the asker stopped waiting.
            let _ = reply.send((snap, order));
        }
        if done > 0 {
            sh.pending.fetch_sub(done, Ordering::Relaxed);
        }
    }
}

/// What the Assembler thread keeps between two publishes.
struct AsmState {
    asm: Assembler,
    pub(super) view: ListView,
    pub(super) chosen: Option<TraceId>,
    /// The number of the last ask taken.
    pub(super) asked: u64,
    /// The list as last published.
    pub(super) order: Arc<[u32]>,
    /// The last filter text matched and the traces it names a span of, until
    /// a trace changes.
    named: Option<(String, HashSet<u32>)>,
    pub(super) version: u64,
}

impl AsmState {
    /// Takes the tab's asks; true when the view or the chosen trace changed.
    fn take_asks(&mut self, sh: &Shared) -> bool {
        let w = sh.wanted.lock().unwrap();
        if w.2 == self.asked {
            return false;
        }
        self.asked = w.2;
        let changed = self.view != w.0 || self.chosen != w.1;
        self.view = w.0.clone();
        self.chosen = w.1;
        changed
    }

    /// `trace_order`, the spans' names looked through only for another text
    /// or after a trace changed.
    fn order_for(&mut self, summaries: &Summaries, view: &ListView) -> Vec<u32> {
        let q = view.filter.query();
        if self.named.as_ref().is_none_or(|(text, _)| *text != q) {
            let traces = if q.is_empty() { HashSet::new() } else { self.asm.traces_naming(&q) };
            self.named = Some((q, traces));
        }
        let none = HashSet::new();
        trace_order(summaries, view, self.named.as_ref().map_or(&none, |(_, traces)| traces))
    }

    /// Publishes a snapshot: the summaries of the traces changed made again,
    /// the list sorted again when they or the view changed, the chosen
    /// trace's tree (made again only when it changed).
    pub(super) fn publish(&mut self, sh: &Shared, view_changed: bool) {
        let refreshed = self.asm.refresh();
        let summaries = self.asm.summary_table();
        if refreshed {
            self.named = None;
        }
        if refreshed || view_changed {
            let view = self.view.clone();
            self.order = Arc::from(self.order_for(&summaries, &view));
        }
        let tree = self.chosen.and_then(|id| self.asm.trace(id));
        self.version += 1;
        let snap = Snapshot {
            version: self.version,
            view: self.view.clone(),
            trace_count: summaries.iter().flatten().count(),
            log_only_traces: self.asm.log_only_traces(),
            untraced_logs: self.asm.untraced_logs(),
            log_count: self.asm.log_count(),
            summaries,
            order: self.order.clone(),
            chosen: self.chosen,
            tree,
            diagnostics: Arc::from(self.asm.diagnostics()),
            span_count: self.asm.span_count(),
            by_src: self.asm.src_lookup(),
        };
        sh.snap.store(Arc::new(snap));
        sh.version.store(self.version, Ordering::Relaxed);
    }
}

impl Model {
    /// The traces `view` shows, in its order, apart from the tab's own list
    /// (`otel.traces`), with the snapshot they are of. A filter text is matched
    /// against the spans' names on the Assembler thread, which is waited for at
    /// most `wait`; `None` when it did not answer.
    pub fn list(&self, view: ListView, wait: Duration) -> Option<(Arc<Snapshot>, Vec<TraceSummary>)> {
        let (snap, order) = if view.filter.query().is_empty() {
            let snap = self.snapshot();
            let order = trace_order(&snap.summaries, &view, &HashSet::new());
            (snap, order)
        } else {
            let until = Instant::now() + wait;
            let (reply, answer) = mpsc::sync_channel(1);
            // Its queue is full while batches come: asked again until it takes it.
            while !self.send_asm(ToAsm::List { view: view.clone(), reply: reply.clone() }) {
                if Instant::now() >= until {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            // Not kept here, so a thread that ends without answering is noticed.
            drop(reply);
            answer.recv_timeout(until.saturating_duration_since(Instant::now())).ok()?
        };
        let traces = order.iter().filter_map(|&i| snap.summaries.get(i as usize)?.clone()).collect();
        Some((snap, traces))
    }
}
