//! Tests of the columns' model (`log_core::view_cols`).

#[cfg(test)]
mod tests {
    use log_core::view_cols::*;
    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    fn keys(cols: &[ViewCol]) -> Vec<String> {
        cols.iter().map(|c| c.name()).collect()
    }

    #[test]
    fn columns_follow_the_log_format_in_its_order() {
        let fields = v(&["timestamp", "pid", "level", "thread", "message"]);
        let c = Cols::starting(true);
        assert_eq!(keys(&Cols::listed(&fields, false)), v(&["TIMESTAMP", "PID", "LEVEL", "THREAD"]));
        // SOURCE right after TIMESTAMP in a Log Space of several files.
        assert_eq!(keys(&c.layout(&fields, true, &[])), v(&["TIMESTAMP", "SOURCE", "PID", "LEVEL", "THREAD"]));
        // A format without MODULE: no MODULE; a new Log Space: nothing hidden.
        assert!(!keys(&c.layout(&fields, true, &[])).contains(&"MODULE".to_string()));
        assert_eq!(c.hidden(&fields, true), 0);
        // Detected Fields switched on come after the format's columns; one of the format's is not detected twice.
        assert_eq!(keys(&c.layout(&fields, false, &v(&["region", "pid"]))), v(&["TIMESTAMP", "PID", "LEVEL", "THREAD", "region"]));
        // Auto-detect: TIMESTAMP, LEVEL, MODULE.
        assert_eq!(keys(&Cols::listed(&crate::formats::fields_of(None), false)), v(&["TIMESTAMP", "LEVEL", "MODULE"]));
        // raw names no field: MESSAGE alone, with SOURCE in a Log Space of several files.
        let raw = crate::formats::fields_of(Some(&crate::formats::built_in("builtin-raw").unwrap()));
        assert_eq!(keys(&Cols::listed(&raw, false)), v(&[]));
        assert_eq!(keys(&Cols::listed(&raw, true)), v(&["SOURCE"]));
        // Nor a Detected Field switched on under another format: raw reads none.
        assert_eq!(keys(&c.layout(&raw, false, &v(&["region"]))), v(&[]));
        assert_eq!(keys(&c.layout(&raw, true, &v(&["region"]))), v(&["SOURCE"]));
        // A format without a timestamp still has TIMESTAMP first.
        assert_eq!(keys(&Cols::listed(&v(&["client", "status"]), true)), v(&["TIMESTAMP", "SOURCE", "CLIENT", "STATUS"]));
    }

    #[test]
    fn switches_are_kept_by_column_name() {
        let mut c = Cols::starting(true);
        c.flip("level");
        let fields = v(&["timestamp", "level", "module", "message"]);
        assert_eq!(c.hidden(&fields, false), 1);
        assert!(!keys(&c.layout(&fields, false, &[])).contains(&"LEVEL".to_string()));
        // Another format with LEVEL and HOST: LEVEL stays off, HOST shows; MODULE's switch is forgotten.
        c.flip("module");
        let other = v(&["timestamp", "host", "level", "message"]);
        c.keep_only(&other);
        assert_eq!(c.off, v(&["level"]));
        assert_eq!(keys(&c.layout(&other, false, &[])), v(&["TIMESTAMP", "HOST"]));
        // Show all: the format's columns and SOURCE on, Detected Fields untouched.
        c.source = false;
        assert_eq!(c.hidden(&other, true), 2);
        c.show_all(true);
        assert_eq!((c.hidden(&other, true), c.source, c.source_own), (0, true, true));
        assert_eq!(keys(&c.layout(&other, true, &[])), v(&["TIMESTAMP", "SOURCE", "HOST", "LEVEL"]));
    }

    #[test]
    fn columns_kept_before_they_followed_the_format_still_read() {
        let old: Cols = serde_json::from_str(r#"{"source":false,"level":false,"module":true,"source_own":true}"#).unwrap();
        assert_eq!(old, Cols { source: false, source_own: true, off: v(&["level"]), ..Cols::starting(false) });
        let new = Cols { source: true, source_own: false, off: v(&["pid"]), ..Cols::starting(true) };
        assert_eq!(serde_json::from_str::<Cols>(&serde_json::to_string(&new).unwrap()).unwrap(), new);
        assert_eq!(serde_json::from_str::<Cols>("{}").unwrap(), Cols::starting(true));
    }

    #[test]
    fn manual_widths_are_kept_and_old_files_read_as_all_auto() {
        let mut c = Cols::starting(true);
        assert_eq!(c.manual("module"), None);
        c.set_width("module", 140.0, 12.0);
        c.set_width("pid", 55.5, 12.0);
        assert_eq!(c.manual("module"), Some(ManualWidth { px: 140.0, font: 12.0 }));
        // Kept with the Log Space: written, then read back.
        let back: Cols = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        assert_eq!(back.manual("pid"), Some(ManualWidth { px: 55.5, font: 12.0 }));
        // A file from before widths has none: every column Auto-fit.
        let old: Cols = serde_json::from_str(r#"{"source":true,"source_own":false,"off":["level"]}"#).unwrap();
        assert!(old.widths.is_empty() && old.manual("module").is_none());
        // Cols with no widths do not write the field.
        assert!(!serde_json::to_string(&Cols::starting(true)).unwrap().contains("widths"));
    }

    #[test]
    fn widths_stay_while_a_column_is_off_and_auto_fit_takes_them_away() {
        let mut c = Cols::starting(true);
        c.set_width("module", 140.0, 12.0);
        c.set_width("level", 70.0, 12.0);
        c.flip("module");
        assert!(!c.on("module") && c.manual("module").is_some());
        c.flip("module");
        assert_eq!(c.manual("module"), Some(ManualWidth { px: 140.0, font: 12.0 }));
        // A new width for the same column replaces the old one.
        c.set_width("module", 90.0, 12.0);
        assert_eq!(c.widths.len(), 2);
        assert_eq!(c.manual("module").map(|m| m.px), Some(90.0));
        c.auto_fit("module");
        assert!(c.manual("module").is_none() && c.manual("level").is_some());
        c.auto_fit_all();
        assert!(c.widths.is_empty());
        // Not a width: nothing set.
        c.set_width("time", f32::NAN, 12.0);
        c.set_width("time", 0.0, 12.0);
        c.set_width("time", 100.0, 0.0);
        assert!(c.widths.is_empty());
    }
}
