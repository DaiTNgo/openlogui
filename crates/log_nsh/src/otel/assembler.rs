//! The Assembler thread: batches in, summaries made again, snapshots out.

use log_core::telemetry::{Assembler, ReadOut, TraceId};
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use super::{ListView, Shared, Snapshot, trace_order};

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
    /// This many builds were read through: publish what changed, then count them done.
    BuildDone(usize),
}

/// The Assembler thread (task 6.1): takes the batches, publishes snapshots.
/// Ends when the model and its reading thread are gone.
pub(super) fn assemble(sh: &Shared, rx: mpsc::Receiver<ToAsm>) {
    let mut st = AsmState { asm: Assembler::new(), view: ListView::default(), chosen: None, asked: 0, order: Arc::from(Vec::new()), version: 0 };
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
                ToAsm::BuildDone(n) => done += n,
            }
        }
        // An ask is published at once; batches at most every PUBLISH_EVERY.
        let asked = st.take_asks(sh);
        if asked || (changed && (done > 0 || last.elapsed() >= PUBLISH_EVERY)) {
            st.publish(sh, asked);
            changed = false;
            last = Instant::now();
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

    /// Publishes a snapshot: the summaries of the traces changed made again,
    /// the list sorted again when they or the view changed, the chosen
    /// trace's tree (made again only when it changed).
    pub(super) fn publish(&mut self, sh: &Shared, view_changed: bool) {
        let refreshed = self.asm.refresh();
        let summaries = self.asm.summary_table();
        if refreshed || view_changed {
            self.order = Arc::from(trace_order(&summaries, &self.view));
        }
        let tree = self.chosen.and_then(|id| self.asm.trace(id));
        self.version += 1;
        let snap = Snapshot {
            version: self.version,
            view: self.view.clone(),
            trace_count: summaries.iter().flatten().count(),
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
