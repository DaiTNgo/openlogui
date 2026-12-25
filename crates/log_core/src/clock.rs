//! A line's time as a number and as text: µs and seconds on the clock of the
//! lines' own times (a time as written, read as UTC), and the text an Arrival
//! Time shows.

/// The seconds of a timestamp in µs, as the parser reads a time.
pub(crate) fn seconds(us: i64) -> f64 {
    us.div_euclid(1_000_000) as f64 + us.rem_euclid(1_000_000) as f64 / 1_000_000.0
}

/// µs of a timestamp in seconds.
pub(crate) fn micros(seconds: f64) -> i64 {
    (seconds * 1e6).round() as i64
}

/// An Arrival Time as the TIMESTAMP cell shows it (`10:00:02.123`), from µs
/// on that clock. Its width in characters is [`ARRIVAL_TEXT_CHARS`].
pub fn arrival_text(us: i64) -> String {
    match chrono::DateTime::from_timestamp_micros(us) {
        Some(at) => at.naive_utc().format("%H:%M:%S%.3f").to_string(),
        None => String::new(),
    }
}

/// The characters of [`arrival_text`].
pub const ARRIVAL_TEXT_CHARS: usize = 12;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_is_the_time_of_day_with_milliseconds() {
        assert_eq!(arrival_text(36_002_123_000), "10:00:02.123");
        assert_eq!(arrival_text(0).len(), ARRIVAL_TEXT_CHARS);
    }
}
