//! What a command on a Device prints, on its way to the app: a channel bounded by bytes. A
//! sender waits while the app has not taken what is there, so the Device slows down (SSH's
//! window, TCP) instead of the output piling up in memory.
//!
//! A terminal prints one stream ([`OutputSender::send`], [`OutputReceiver::recv`]); a command
//! run with [`Remote::exec`](super::Remote::exec) two, kept apart and in the order they came
//! ([`OutputSender::send_blocking`], [`OutputReceiver::recv_apart`]).

use super::ExecOut;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use tokio::sync::Notify;

/// The most bytes that wait to be taken. A screen's worth is a few KB; a flood comes in pieces
/// of up to this.
pub const OUTPUT_LIMIT: usize = 256 * 1024;

#[derive(Default)]
struct State {
    /// What came, oldest first: two pieces next to each other are of two streams.
    waiting: Vec<ExecOut>,
    /// The bytes in `waiting`.
    size: usize,
    /// The sender is gone: what waits is the last output.
    ended: bool,
    /// The receiver is gone: nothing is wanted any more.
    unwanted: bool,
}

impl State {
    fn add(&mut self, bytes: &[u8], err: bool) {
        if bytes.is_empty() {
            return;
        }
        self.size += bytes.len();
        match self.waiting.last_mut() {
            Some(ExecOut::Stdout(b)) if !err => b.extend_from_slice(bytes),
            Some(ExecOut::Stderr(b)) if err => b.extend_from_slice(bytes),
            _ => self.waiting.push(if err { ExecOut::Stderr(bytes.to_vec()) } else { ExecOut::Stdout(bytes.to_vec()) }),
        }
    }

    /// Adds as much of `bytes` as there is room for; the rest.
    fn fill<'a>(&mut self, bytes: &'a [u8], err: bool) -> &'a [u8] {
        let (now, later) = bytes.split_at(bytes.len().min(OUTPUT_LIMIT.saturating_sub(self.size)));
        self.add(now, err);
        later
    }

    fn take(&mut self) -> Vec<ExecOut> {
        self.size = 0;
        std::mem::take(&mut self.waiting)
    }
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    /// Something came, or the sender went.
    more: Notify,
    /// Something was taken, or the receiver went: for a sender that awaits…
    room: Notify,
    /// …and for one that blocks its thread.
    room_blocking: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn tell_room(&self) {
        self.room.notify_one();
        self.room_blocking.notify_one();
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
                let later = s.fill(bytes, false);
                drop(s);
                if later.len() < bytes.len() {
                    self.0.more.notify_one();
                }
                bytes = later;
            }
            if bytes.is_empty() {
                return true;
            }
            self.0.room.notified().await;
        }
    }

    /// [`OutputSender::send`] for a thread that may block, `piece` kept as the stream it is:
    /// the callback of [`Remote::exec`](super::Remote::exec). Never on a runtime's worker or
    /// the UI thread. A Stop ends the wait: its receiver goes.
    pub fn send_blocking(&self, piece: &ExecOut) -> bool {
        let (mut bytes, err) = match piece {
            ExecOut::Stdout(b) => (&b[..], false),
            ExecOut::Stderr(b) => (&b[..], true),
        };
        let mut s = self.0.lock();
        loop {
            if s.unwanted {
                return false;
            }
            let later = s.fill(bytes, err);
            if later.len() < bytes.len() {
                self.0.more.notify_one();
            }
            bytes = later;
            if bytes.is_empty() {
                return true;
            }
            s = self.0.room_blocking.wait(s).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Adds `bytes` whether there is room or not (a fake Device: a few bytes at a time).
    #[cfg(any(test, feature = "testing"))]
    pub(super) fn push(&self, bytes: &[u8]) -> bool {
        let mut s = self.0.lock();
        if s.unwanted {
            return false;
        }
        s.add(bytes, false);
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
        let mut all = Vec::new();
        for piece in self.recv_apart().await? {
            let (ExecOut::Stdout(b) | ExecOut::Stderr(b)) = piece;
            if all.is_empty() {
                all = b;
            } else {
                all.extend_from_slice(&b);
            }
        }
        Some(all)
    }

    /// [`OutputReceiver::recv`] with stdout and stderr apart, in the order they came.
    pub async fn recv_apart(&mut self) -> Option<Vec<ExecOut>> {
        loop {
            {
                let mut s = self.0.lock();
                if !s.waiting.is_empty() {
                    let all = s.take();
                    drop(s);
                    self.0.tell_room();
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

    /// Drops the output that is there: how many bytes, `None` when it ended.
    pub fn discard(&mut self) -> Option<usize> {
        let mut s = self.0.lock();
        if s.ended {
            return None;
        }
        let size = s.size;
        s.take();
        drop(s);
        self.0.tell_room();
        Some(size)
    }
}

impl Drop for OutputReceiver {
    fn drop(&mut self) {
        let mut s = self.0.lock();
        s.unwanted = true;
        s.take();
        drop(s);
        self.0.tell_room();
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
        assert_eq!(rx.0.lock().size, OUTPUT_LIMIT);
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
    #[tokio::test]
    async fn a_thread_that_sends_is_held_too_and_nothing_is_dropped() {
        let (tx, mut rx) = output();
        // 200 MB in pieces of 1 MB, one in ten of them stderr.
        let sending = std::thread::spawn(move || {
            let (out, err) = (ExecOut::Stdout(vec![b'x'; 1_000_000]), ExecOut::Stderr(vec![b'e'; 1_000_000]));
            (0..200).filter(|i| tx.send_blocking(if i % 10 == 0 { &err } else { &out })).count()
        });
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(!sending.is_finished(), "the thread waits");
        assert_eq!(rx.0.lock().size, OUTPUT_LIMIT);
        let (mut out, mut err) = (0, 0);
        while let Some(pieces) = rx.recv_apart().await {
            for p in pieces {
                match p {
                    ExecOut::Stdout(b) => out += b.len(),
                    ExecOut::Stderr(b) => err += b.len(),
                }
            }
        }
        assert_eq!((sending.join().unwrap(), out, err), (200, 180_000_000, 20_000_000));
    }

    #[tokio::test]
    async fn the_two_streams_stay_apart_and_in_order() {
        let (tx, mut rx) = output();
        let (out, err) = (|t: &str| ExecOut::Stdout(t.into()), |t: &str| ExecOut::Stderr(t.into()));
        for p in [out("a"), out("b"), err("c"), out("d")] {
            assert!(tx.send_blocking(&p));
        }
        assert_eq!(rx.recv_apart().await, Some(vec![out("ab"), err("c"), out("d")]));
        assert!(tx.send_blocking(&err("e")) && tx.send_blocking(&out("f")));
        assert_eq!(rx.recv().await.as_deref(), Some(&b"ef"[..]), "or as one");
    }

    #[test]
    fn a_blocked_thread_hears_that_nobody_reads_any_more() {
        let (tx, rx) = output();
        let sending = std::thread::spawn(move || tx.send_blocking(&ExecOut::Stdout(vec![0; OUTPUT_LIMIT + 1])));
        std::thread::sleep(Duration::from_millis(50));
        assert!(!sending.is_finished());
        drop(rx);
        assert!(!sending.join().unwrap());
    }

    #[tokio::test]
    async fn what_waits_can_be_dropped() {
        let (tx, mut rx) = output();
        assert_eq!(rx.discard(), Some(0));
        assert!(tx.send(b"old").await);
        assert_eq!(rx.discard(), Some(3));
        assert!(tx.send(b"new").await);
        assert_eq!(rx.recv().await.as_deref(), Some(&b"new"[..]));
        drop(tx);
        assert_eq!(rx.discard(), None);
    }
}
