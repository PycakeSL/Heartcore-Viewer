//! The sentences the viewer and the Unlocker share: dates, lengths of time
//! and refusals.

use crate::{Error, net};
use aurora_i18n::tr;

/// A Unix time in the computer's own time: the same digits in every
/// language, never a day and a month that could be read the wrong way.
pub fn date(unix: u64) -> String {
    i64::try_from(unix)
        .ok()
        .and_then(|time| chrono::DateTime::from_timestamp(time, 0))
        .map(|time| time.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

/// When a random date opens, for all that can be known.
pub fn between(earliest: u64, latest: u64) -> String {
    tr!("timelock-between", from = date(earliest), to = date(latest))
}

/// A length of time, in its two largest units.
pub fn span(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3_600 % 24, seconds / 60 % 60);
    if days > 0 {
        tr!("timelock-span-days", days = days, hours = hours)
    } else if hours > 0 {
        tr!("timelock-span-hours", hours = hours, minutes = minutes)
    } else if minutes > 0 {
        tr!("timelock-span-minutes", minutes = minutes, seconds = seconds % 60)
    } else {
        tr!("timelock-span-seconds", seconds = seconds)
    }
}

/// A round length of time, as a choice shows it.
pub fn length(seconds: u64) -> String {
    if seconds.is_multiple_of(86_400) {
        tr!("timelock-days", days = seconds / 86_400)
    } else if seconds.is_multiple_of(3_600) {
        tr!("timelock-hours", hours = seconds / 3_600)
    } else {
        tr!("timelock-minutes", minutes = seconds / 60)
    }
}

/// The hours of a safety unlock: 24, 48 and 72 stay in hours.
pub fn hours(hours: u32) -> String {
    if hours > 72 {
        length(u64::from(hours) * 3_600)
    } else {
        tr!("timelock-hours", hours = hours)
    }
}

pub fn refusal(error: Error) -> &'static str {
    match error {
        Error::Empty => tr!("timelock-error-empty"),
        Error::TooLong => tr!("timelock-error-too-long"),
        Error::TooSoon => tr!("timelock-error-too-soon"),
        Error::TooFar => tr!("timelock-error-too-far"),
        Error::Narrow => tr!("timelock-error-narrow"),
        Error::Damaged | Error::Safety => tr!("timelock-error-damaged"),
        Error::Version => tr!("timelock-error-version"),
        Error::WrongKey => tr!("timelock-error-wrong-key"),
        Error::OtherAnswer => tr!("timelock-error-answer"),
        Error::System => tr!("timelock-error-system"),
    }
}

pub fn no_answer(error: net::Error) -> &'static str {
    match error {
        net::Error::TooEarly => tr!("timelock-error-too-early"),
        net::Error::Offline => tr!("timelock-error-offline"),
    }
}

/// The round and the key of a lock's date, or why there is none.
pub fn key(asked: Result<net::Asked, net::Error>) -> Result<net::Found, &'static str> {
    asked.map_err(no_answer)?.key.ok_or_else(|| tr!("timelock-error-not-yet"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_keeps_its_two_largest_units() {
        aurora_i18n::select("en", None);
        let plain = |seconds| span(seconds).replace(['\u{2068}', '\u{2069}'], "");
        assert_eq!(plain(59), "59 s");
        assert_eq!(plain(61), "1 min 1 s");
        assert_eq!(plain(3_600 + 1_800), "1 h 30 min");
        assert_eq!(plain(86_400 + 3_600), "1 day 1 h");
        assert_eq!(plain(3 * 86_400), "3 days 0 h");
    }

    #[test]
    fn a_length_keeps_its_round_unit() {
        aurora_i18n::select("en", None);
        let plain = |text: String| text.replace(['\u{2068}', '\u{2069}'], "");
        assert_eq!(plain(length(600)), "10 minutes");
        assert_eq!(plain(length(3_600)), "1 hour");
        assert_eq!(plain(length(86_400)), "1 day");
        assert_eq!(plain(hours(24)), "24 hours");
        assert_eq!(plain(hours(168)), "7 days");
    }

    #[test]
    fn a_date_reads_the_same_everywhere() {
        let shown = date(1_800_000_000);
        assert!(shown.starts_with("2027-01-1") && shown.len() == 16, "{shown}");
        assert_eq!(date(u64::MAX), "");
    }
}
