//! The paint probe (ignored): how long the Highlight Rules' paint takes over a large Log Space. It opens
//! a [`Space`](crate::spaces::timeline::Space), which the filter folder sits below (ticket 18).

use crate::filter::compute::{ColInfo, Rule, RuleKind, paint, parse_rule, rule_colors_for};
use log_core::palette::Tone;
use std::sync::atomic::AtomicBool;

/// How long the paint of every row takes (the rule that won each row: what the
/// ruler's Highlight lane and the Ruler Lens count), and what counting it costs,
/// on a large file; 20 rules on a column (a rule for each module) and 5 on the
/// whole line (Search Expressions). Probe for the openspec change
/// `ruler-density-and-lens`, task 1.1:
/// `LOG_PROBE_LINES=5000000 cargo test --release --lib spaces::paint_probe::probe_paint -- --ignored --nocapture`
///
/// The file is made for the run, in the system's temp folder, and removed after.
/// With `LOG_PROBE_KEEP=logs/big-5m.log` it is made there instead (a relative path
/// is from the repository root), kept, and read again by the next run, so the same
/// file can be opened in the app (`/logs/big-*` is in `.gitignore`).
#[test]
#[ignore]
fn probe_paint_of_a_large_file() {
    use std::io::Write;
    use std::time::Instant;
    let lines: usize = std::env::var("LOG_PROBE_LINES").ok().and_then(|v| v.parse().ok()).unwrap_or(1_000_000);
    let keep = std::env::var("LOG_PROBE_KEEP").ok().filter(|v| !v.is_empty()).map(|v| {
        let v = std::path::PathBuf::from(v);
        if v.is_absolute() { v } else { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(v) }
    });
    let dir = std::env::temp_dir().join(format!("log_nsh_paint_probe_{}", std::process::id()));
    let p = match &keep {
        Some(k) => {
            std::fs::create_dir_all(k.parent().unwrap()).unwrap();
            k.clone()
        }
        None => {
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            dir.join("big.log")
        }
    };
    if keep.is_some() && p.exists() {
        println!("{} is kept from an earlier run: read again, not made", p.display());
    } else {
        // Made beside the name, then renamed: a run stopped half way leaves no file that looks whole.
        let part = p.with_extension("log.part");
        let mut w = std::io::BufWriter::new(std::fs::File::create(&part).unwrap());
        for i in 0..lines {
            let (s, ms) = (i / 1000, i % 1000);
            let level = match i % 97 {
                0 => "ERROR",
                1..=3 => "WARN",
                _ => "INFO",
            };
            writeln!(
                w,
                r#"{{"time":"2026-12-08T{:02}:{:02}:{:02}.{ms:03}Z","level":"{level}","module":"m{:02}","msg":"request id={i} took {}ms user=u{} path=/api/v1/orders/{} payment timeout={}"}}"#,
                s / 3600 % 24,
                s / 60 % 60,
                s % 60,
                i % 20,
                i % 250,
                i % 50,
                i % 1000,
                i % 3
            )
            .unwrap();
        }
        w.flush().unwrap();
        drop(w);
        std::fs::rename(&part, &p).unwrap();
        println!("{} made: {lines} lines, {} MB", p.display(), std::fs::metadata(&p).unwrap().len() >> 20);
    }
    let t = Instant::now();
    let space = crate::spaces::timeline::Space::open("paint".into(), std::slice::from_ref(&p), 600, 6).unwrap();
    println!("{} rows opened in {:.2?}", space.len(), t.elapsed());
    assert_eq!(space.len(), lines, "{} holds another number of lines than LOG_PROBE_LINES: delete it to make it again", p.display());
    let cols = space.with_rows(|_, idx| idx.columns_in_use().filter(|c| c.key != "stream").map(ColInfo::of).collect::<Vec<_>>());
    println!("columns: {:?}", cols.iter().map(|c| format!("{}({} values)", c.key, c.values.len())).collect::<Vec<_>>());
    let colors = rule_colors_for(Tone::Light);
    let by_column: Vec<Rule> = (0..20).filter_map(|i| parse_rule(i as u64 + 1, &format!("MODULE = m{i:02}"), colors[i % 6], &cols).ok()).collect();
    let by_line: Vec<Rule> = ["timeout=1 && payment", "id=99", "ERROR || WARN", "orders/7 && took", "user=u3"]
        .iter()
        .enumerate()
        .map(|(i, t)| parse_rule(i as u64 + 100, t, colors[i % 6], &cols).unwrap())
        .collect();
    let real = by_column.iter().filter(|r| matches!(r.kind, RuleKind::Column(_))).count();
    println!("rules: {} made on a column, {real} of them read as a rule on a column; {} on the line", by_column.len(), by_line.len());
    assert_eq!(real, 20, "the probe needs 20 rules on a column; the file has the columns {:?}", cols.iter().map(|c| c.key.clone()).collect::<Vec<_>>());
    for (name, rules) in [("20 column rules", by_column), ("5 line rules", by_line)] {
        if rules.is_empty() {
            println!("{name}: no rules could be made");
            continue;
        }
        let stop = AtomicBool::new(false);
        let t = Instant::now();
        let bytes = space.with_rows(|rows, idx| paint(&rules, rows, idx, &stop)).unwrap();
        let took = t.elapsed();
        let painted = bytes.iter().filter(|b| **b != 0).count();
        println!("{name}: paint of {} rows {took:.2?} ({painted} rows painted)", bytes.len());
        // What the ruler then does with the bytes: pinned places 1..=3, 400 stretches (a 800 px ruler).
        let t = Instant::now();
        let steps = log_core::ruler::count_pinned(&bytes, &[1, 2, 3], 0..bytes.len(), 400);
        println!("  Highlight lane (3 pinned, 400 stretches): {:.2?} (fullest {})", t.elapsed(), steps.iter().max().unwrap());
        // The Lens' Wide picture over 6 % of the rows, and a Narrow one.
        let window = (bytes.len() / 2)..(bytes.len() / 2 + bytes.len() / 16);
        let t = Instant::now();
        let _ = log_core::ruler::count_pinned(&bytes, &[1, 2, 3], window.clone(), log_core::ruler::LENS_STRETCHES);
        println!("  Lens wide window of {} rows: {:.2?}", window.len(), t.elapsed());
    }
    // The Level lane and the status bar counts of a Filter letting every row through (the worst case).
    let t = Instant::now();
    let (by, all) = log_core::ruler::count_levels(0..space.len(), space.len(), 400, |r| space.level_at(r));
    println!("count_levels over every row, 400 stretches: {:.2?} ({} errors, {} warns, {} stretches)", t.elapsed(), all[0], all[1], by.len());
    let t = Instant::now();
    let b = space.level_stretches(400);
    println!("level_stretches (no Filter), 400 stretches: {:.2?} ({} stretches)", t.elapsed(), b.len());
    if keep.is_none() {
        let _ = std::fs::remove_dir_all(&dir);
    }
}
