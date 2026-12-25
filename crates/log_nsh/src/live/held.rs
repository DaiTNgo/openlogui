//! Held: what a Live Log Space holds is `log_core::live_space`; these are the
//! app's paths to it, with what is the window's (counts grouped as the user's
//! locale writes them).

pub use log_core::live_space::{BROWSER_KEY, LOGCAT_KEY, TERMINAL_KEY, ClearedText, Limits, LiveFile, LiveSpace, OutsideScope, Prepared, Top, key_of_path};

/// `1,204`.
pub fn grouped(n: usize) -> String {
    crate::kit::grouped(n)
}

/// What the window reads from held lines.
#[cfg(test)]
mod tests {
    use super::*;
    use log_core::device::Follow;
    use log_core::index::indexing::IndexOptions;
    use log_core::breaks::BreakKind;
    use log_core::live::{SourceCommand, SourceEvent, SourceHandle, SourceStatus};

    fn lines(from: usize, to: usize) -> Vec<String> {
        (from..to).map(|i| format!("2026-12-08 10:00:{:02}.000 INFO api line {i}", i % 60)).collect()
    }

    /// A file of a Device (`name` on `device`), its source's sender, and the commands it was told.
    fn on(device: &str, name: &str, path: &str) -> (LiveFile, async_channel::Sender<SourceEvent>, async_channel::Receiver<SourceCommand>) {
        let (tx, events) = async_channel::unbounded();
        let (commands, rx) = async_channel::unbounded();
        let f = LiveFile::new(name.into(), device.into(), Follow::File(path.into()), SourceHandle { events, commands }, IndexOptions::default(), 100);
        (f, tx, rx)
    }

    /// The user cancels the sign-in dialog: the file stays waiting for a
    /// sign-in, the menus offer Reconnect, and Reconnect asks again (without
    /// closing and opening the tab).
    #[test]
    fn reconnect_asks_again_after_the_sign_in_was_cancelled() {
        use crate::live::{info_of, waits_to_reconnect};
        let (api, tx, rx) = on("prod-1", "api", "/var/log/api/app.log");
        let mut s = LiveSpace::new("api".into(), Limits::default());
        s.add(api);
        tx.try_send(SourceEvent::Status(SourceStatus::SignInRequired("prod-1".into()))).unwrap();
        s.pump();
        assert_eq!(s.take_sign_ins(), vec!["prod-1".to_string()], "asked once");
        assert!(s.take_sign_ins().is_empty(), "not asked again by itself after Cancel");
        assert!(waits_to_reconnect(&info_of(&s, None)), "the menus offer Reconnect");
        s.retry();
        assert!(matches!(rx.try_recv(), Ok(SourceCommand::Reconnect)));
        assert_eq!(s.take_sign_ins(), vec!["prod-1".to_string()], "Reconnect asks again");
    }

    #[test]
    fn a_device_that_drops_leaves_the_files_of_another_device_reading() {
        use crate::live::{device_states_of, info_of, lost_devices};
        let (api, tx1, _r1) = on("prod-1", "api", "/var/log/api/app.log");
        let (pay, tx2, _r2) = on("prod-2", "payment", "/srv/payment/app.log");
        let pay_lines = |from: usize, to: usize| -> Vec<String> { (from..to).map(|i| format!("2026-12-08 10:00:{:02}.500 INFO payment line {i}", i % 60)).collect() };
        let mut s = LiveSpace::new("checkout-prod".into(), Limits::default());
        s.add(api);
        s.add(pay);
        tx1.try_send(SourceEvent::Tail { lines: lines(0, 2), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
        tx1.try_send(SourceEvent::Status(SourceStatus::Live)).unwrap();
        tx2.try_send(SourceEvent::Tail { lines: pay_lines(0, 2), generation: 0, bytes: vec![], end_offset: 0 }).unwrap();
        tx2.try_send(SourceEvent::Status(SourceStatus::Live)).unwrap();
        s.pump();
        assert!(s.files.iter().all(|f| f.status == SourceStatus::Live && f.lost.is_none()));
        // prod-2 drops (two tries fail); prod-1 keeps sending.
        tx2.try_send(SourceEvent::Break { kind: BreakKind::Disconnected }).unwrap();
        tx2.try_send(SourceEvent::Status(SourceStatus::Reconnecting)).unwrap();
        tx2.try_send(SourceEvent::Status(SourceStatus::Reconnecting)).unwrap();
        tx1.try_send(SourceEvent::Append { lines: lines(2, 4), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
        assert!(s.pump());
        assert!(s.files[0].lost.is_none() && s.files[0].status == SourceStatus::Live, "prod-1 is not lost");
        assert_eq!(s.files[0].held(), 4, "prod-1 read on while prod-2 was down");
        assert_eq!(s.files[1].lost.as_ref().map(|l| l.tries), Some(2));
        assert_eq!(s.files[1].status, SourceStatus::Reconnecting);
        // Each Device has its own state; only prod-2 is reconnecting.
        let info = info_of(&s, None);
        assert!(crate::live::waits_to_reconnect(&info), "a lost file: the menus offer Reconnect");
        assert_eq!(device_states_of(&info), vec![("prod-1".to_string(), SourceStatus::Live), ("prod-2".to_string(), SourceStatus::Reconnecting)]);
        assert_eq!(lost_devices(&info).iter().map(|(d, _, _)| d.as_str()).collect::<Vec<_>>(), vec!["prod-2"]);
        assert!(s.files[0].breaks.is_empty(), "no Break for prod-1: {:?}", s.files[0].breaks);
        // prod-2 is back: a Break above its next line, and only its own.
        tx2.try_send(SourceEvent::Status(SourceStatus::Live)).unwrap();
        tx2.try_send(SourceEvent::Append { lines: pay_lines(2, 3), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
        tx1.try_send(SourceEvent::Append { lines: lines(4, 5), bytes: vec![], streams: None, arrival_ms: None }).unwrap();
        s.pump();
        let sp = s.build(8, 2).unwrap();
        let rows = s.break_rows(&sp);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows.values().all(|t| t.starts_with("prod-2 · connection lost")), "{rows:?}");
        assert!(s.files[0].breaks.is_empty());
        let info = info_of(&s, None);
        assert!(device_states_of(&info).iter().all(|(_, st)| *st == SourceStatus::Live));
        assert!(lost_devices(&info).is_empty());
    }
}
