//! Taking a bug report through a fake adb server: `bugreportz -v`, then
//! `bugreportz -p` with its BEGIN, PROGRESS, OK and FAIL lines. The device
//! output here is written from the documented lines of `bugreportz`, not
//! recorded (task 1.1 of `adb-bugreport` waits for a real capture).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use log_core::adb::bugreport::{take, Failure};

mod adb_support;
use adb_support::*;

const V: &str = "shell,v2,raw:bugreportz -v";
const P: &str = "shell,v2,raw:bugreportz -p";
const ZIP: &str = "/bugreports/bugreport-pixel-7-2026-12-19-10-42-07.zip";

fn packet(id: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![id];
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    out
}

fn okay(mut tail: Vec<u8>) -> Vec<u8> {
    let mut out = b"OKAY".to_vec();
    out.append(&mut tail);
    out
}

/// `bugreportz -v` that works: its version, exit 0.
fn version_ok() -> Script {
    let mut r = packet(1, b"1.1\n");
    r.extend(packet(3, &[0]));
    device(V, okay(r))
}

fn run(chunks: Vec<Vec<u8>>) -> Script {
    let mut script: Script = vec![
        (Expect::Service("host:transport:emulator-5554"), b"OKAY".to_vec()),
        (Expect::Service(P), b"OKAY".to_vec()),
    ];
    for c in chunks {
        script.push((Expect::Wait(5), c));
    }
    script
}

fn feats() -> Vec<String> {
    vec!["shell_v2".to_string()]
}

#[tokio::test]
async fn a_run_gives_the_zip_and_its_percentages() {
    let out = |s: &str| packet(1, s.as_bytes());
    let server = fake(vec![
        version_ok(),
        run(vec![
            out(&format!("BEGIN:{ZIP}\n")),
            out("PROGRESS:10/100\nPROGRESS:42/100\n"),
            // A line in two packets.
            out("PROGRESS:9"),
            out("0/100\n"),
            out(&format!("OK:{ZIP}\n")),
            packet(3, &[0]),
        ]),
    ])
    .await;
    let seen = Mutex::new(Vec::new());
    let stop = AtomicBool::new(false);
    let got = take(&server, "emulator-5554", &feats(), &|p| seen.lock().unwrap().push(p), &stop).await;
    assert_eq!(got, Ok(ZIP.to_string()));
    assert_eq!(*seen.lock().unwrap(), vec![0, 10, 42, 90, 100]);
}

#[tokio::test]
async fn fail_gives_the_devices_reason() {
    let server = fake(vec![version_ok(), run(vec![packet(1, b"BEGIN:/b.zip\nFAIL:not enough space\n"), packet(3, &[1])])]).await;
    let stop = AtomicBool::new(false);
    let got = take(&server, "emulator-5554", &feats(), &|_| {}, &stop).await;
    assert_eq!(got, Err(Failure::Device("not enough space".into())));
}

#[tokio::test]
async fn a_device_without_bugreportz_is_unsupported() {
    let mut r = packet(2, b"/system/bin/sh: bugreportz: not found\n");
    r.extend(packet(3, &[127]));
    let server = fake(vec![device(V, okay(r))]).await;
    let stop = AtomicBool::new(false);
    let got = take(&server, "emulator-5554", &feats(), &|_| {}, &stop).await;
    assert_eq!(got, Err(Failure::Unsupported));
}

#[tokio::test]
async fn cancel_closes_the_shell_and_gives_cancelled() {
    let script = vec![
        (Expect::Service("host:transport:emulator-5554"), b"OKAY".to_vec()),
        (Expect::Service(P), b"OKAY".to_vec()),
        (Expect::Wait(5), packet(1, b"BEGIN:/b.zip\nPROGRESS:30/100\n")),
        (Expect::Wait(5000), Vec::new()),
    ];
    let server = fake(vec![version_ok(), script]).await;
    let stop = Arc::new(AtomicBool::new(false));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (s2, seen2) = (stop.clone(), seen.clone());
    let started = Instant::now();
    let got = take(&server, "emulator-5554", &feats(), &move |p| {
        seen2.lock().unwrap().push(p);
        if p == 30 {
            s2.store(true, Ordering::Relaxed);
        }
    }, &stop)
    .await;
    assert_eq!(got, Err(Failure::Cancelled));
    assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
    assert_eq!(*seen.lock().unwrap(), vec![0, 30]);
}

#[tokio::test]
async fn a_connection_lost_before_ok_is_lost() {
    let server = fake(vec![version_ok(), run(vec![packet(1, b"BEGIN:/b.zip\nPROGRESS:5/100\n")])]).await;
    let stop = AtomicBool::new(false);
    let got = take(&server, "emulator-5554", &feats(), &|_| {}, &stop).await;
    assert_eq!(got, Err(Failure::Lost));
}
