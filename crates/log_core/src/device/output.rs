//! What a command on a Device prints, on its way to the app: a channel bounded by bytes. A
//! sender waits while the app has not taken what is there, so the Device slows down (SSH's
//! window, TCP) instead of the output piling up in memory.

use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::Notify;

/// The most bytes that wait to be taken. A screen's worth is a few KB; a flood comes in pieces
/// of up to this.
pub const OUTPUT_LIMIT: usize = 256 * 1024;

#[derive(Default)]
struct State {
    waiting: Vec<u8>,
    /// The sender is gone: what waits is the last output.
    ended: bool,
    /// The receiver is gone: nothing is wanted any more.
    unwanted: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    /// Something came, or the sender went.
    more: Notify,
    /// Something was taken, or the receiver went.
    room: Notify,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Where the output is written; dropped, the output ends.
pub struct OutputSender(Arc<Shared>);

/// Where the app takes the output.
pub struct OutputReceiver(Arc<Shared>);

/// A channel for one sender and one receiver that holds at most [`OUTPUT_LIMIT`] bytes.
pub fn output() -> (OutputSender, OutputReceiver) {
    let shared = Arc::new(Shared::default());
    (OutputSender(shared.clone()), OutputReceiver(shared))
}

impl OutputSender {
    /// Adds `bytes`, waiting for room as often as needed. False: nobody takes the output any
    /// more. Dropped while it waits, a part of `bytes` may have been added.
    pub async fn send(&self, mut bytes: &[u8]) -> bool {
        loop {
            {
                let mut s = self.0.lock();
                if s.unwanted {
                    return false;
                }
                let (now, later) = bytes.split_at(bytes.len().min(OUTPUT_LIMIT.saturating_sub(s.waiting.len())));
                s.waiting.extend_from_slice(now);
                bytes = later;
                drop(s);
                if !now.is_empty() {
                    self.0.more.notify_one();
                }
            }
            if bytes.is_empty() {
                return true;
            }
            self.0.room.notified().await;
        }
    }

    /// Adds `bytes` whether there is room or not (a fake Device: a few bytes at a time).
    #[cfg(any(test, feature = "testing"))]
    pub(super) fn push(&self, bytes: &[u8]) -> bool {
        let mut s = self.0.lock();
        if s.unwanted {
            return false;
        }
        s.waiting.extend_from_slice(bytes);
        drop(s);
        self.0.more.notify_one();
        true
    }
}

impl Drop for OutputSender {
    fn drop(&mut self) {
        self.0.lock().ended = true;
        self.0.more.notify_one();
    }
}

impl OutputReceiver {
    /// All the output that is there, in one piece, waiting for some; `None` once it ended.
    pub async fn recv(&mut self) -> Option<Vec<u8>> {
        loop {
            {
                let mut s = self.0.lock();
                if !s.waiting.is_empty() {
                    let all = std::mem::take(&mut s.waiting);
                    drop(s);
                    self.0.room.notify_one();
                    return Some(all);
                }
                if s.ended {
                    return None;
                }
            }
            self.0.more.notified().await;
        }
    }

    /// Whether output waits now: `recv` would give it at once.
    pub fn is_waiting(&self) -> bool {
        !self.0.lock().waiting.is_empty()
    }
}

impl Drop for OutputReceiver {
    fn drop(&mut self) {
        let mut s = self.0.lock();
        s.unwanted = true;
        s.waiting = Vec::new();
        drop(s);
        self.0.room.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn a_receiver_that_does_not_read_holds_a_bounded_amount() {
        let (tx, mut rx) = output();
        // 200 MB in pieces of 1 MB.
        let sending = tokio::spawn(async move {
            let piece = vec![b'x'; 1_000_000];
            let mut sent = 0;
            while sent < 200 && tx.send(&piece).await {
                sent += 1;
            }
            sent
        });
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(!sending.is_finished(), "the sender waits");
        assert_eq!(rx.0.lock().waiting.len(), OUTPUT_LIMIT);
        let mut got = 0;
        while let Some(b) = rx.recv().await {
            assert!(b.len() <= OUTPUT_LIMIT);
            got += b.len();
        }
        assert_eq!((sending.await.unwrap(), got), (200, 200_000_000), "nothing is dropped");
    }

    #[tokio::test]
    async fn what_is_ready_comes_in_one_piece_then_the_end() {
        let (tx, mut rx) = output();
        assert!(!rx.is_waiting());
        for part in ["one ", "two ", "three"] {
            assert!(tx.send(part.as_bytes()).await);
        }
        assert!(rx.is_waiting());
        drop(tx);
        assert_eq!(rx.recv().await.as_deref(), Some(&b"one two three"[..]));
        assert_eq!(rx.recv().await, None);
    }

    #[tokio::test]
    async fn a_waiting_sender_hears_that_nobody_reads_any_more() {
        let (tx, rx) = output();
        let sending = tokio::spawn(async move { tx.send(&vec![0; OUTPUT_LIMIT + 1]).await });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!sending.is_finished());
        drop(rx);
        assert!(!sending.await.unwrap());
    }
}
