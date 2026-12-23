//! A point in time as atm keeps it (ATM-933): UTC, to the second, written `YYYY-MM-DDTHH:MM:SSZ` in every file atm
//! writes. Not [`std::time::Instant`], which is a monotonic reading inside one process: it can't be written down, read
//! back or compared with another process's. Where both are needed, std's is named by its path.

use std::fmt;
use std::ops::{Add, Sub};
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::date::Date;
use crate::time;

/// A point in time, UTC, to the second: read from and written as atm writes a time (`2026-05-01T08:00:00Z`), ordered,
/// moved by a [`Duration`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Instant {
    /// Seconds since 1970-01-01T00:00:00Z.
    seconds: i64,
}

impl Instant {
    /// 1970-01-01T00:00:00Z.
    pub const EPOCH: Self = Self { seconds: 0 };

    /// The time `seconds` after (or, negative, before) 1970-01-01T00:00:00Z: what the system and the lock files give.
    #[must_use]
    pub const fn from_unix_seconds(seconds: i64) -> Self {
        Self { seconds }
    }

    /// The time `millis` milliseconds after 1970-01-01T00:00:00Z (or before, negative), to the second: the fraction
    /// of one is dropped, towards the earlier second.
    #[must_use]
    pub const fn from_unix_millis(millis: i64) -> Self {
        Self::from_unix_seconds(millis.div_euclid(1000))
    }

    /// The time `nanos` nanoseconds after 1970-01-01T00:00:00Z, to the second (a file stamp's modification time); the
    /// latest time there is past `i64`'s seconds.
    #[must_use]
    pub fn from_unix_nanos(nanos: u128) -> Self {
        Self::from_unix_seconds(i64::try_from(nanos / 1_000_000_000).unwrap_or(i64::MAX))
    }

    /// Seconds since 1970-01-01T00:00:00Z, for what counts time that way (the system's file times, a lock file's
    /// stamp, a time zone's offset).
    #[must_use]
    pub const fn unix_seconds(self) -> i64 {
        self.seconds
    }

    /// Milliseconds since 1970-01-01T00:00:00Z, as the dashboard counts time (its statistics' periods).
    #[must_use]
    pub const fn unix_millis(self) -> i64 {
        self.seconds.saturating_mul(1000)
    }

    /// The current time; in a debug build, `ATM_NOW` (a time as atm writes one) replaces it, for the CLI suite and
    /// the e2e suite, never in a release (ATM-665/666, audit C4).
    #[must_use]
    pub fn now() -> Self {
        Self::from_unix_seconds(time::now())
    }

    /// The system's current time, whatever `ATM_NOW` says (how old a lock is).
    #[must_use]
    pub fn real_now() -> Self {
        Self::from_unix_seconds(time::real_now())
    }

    /// The time `text` says, written as atm writes one (`YYYY-MM-DDTHH:MM:SSZ`); none for any other text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        time::parse_iso(text).map(Self::from_unix_seconds)
    }

    /// The time `text` says in RFC 3339 as a person may write it by hand where atm reads it (a review's header): with
    /// an offset (`2026-05-01T10:00:00+02:00`) or a fraction of a second (dropped), and without an offset or a time of
    /// day as UTC (a date alone is its midnight); none for any other text.
    #[must_use]
    pub fn parse_rfc3339(text: &str) -> Option<Self> {
        if let Ok(at) = text.parse::<jiff::Timestamp>() {
            return Some(Self::from_unix_seconds(at.as_second()));
        }
        let civil: jiff::civil::DateTime = text.parse().ok()?;
        let at = civil.to_zoned(jiff::tz::TimeZone::UTC).ok()?;
        Some(Self::from_unix_seconds(at.timestamp().as_second()))
    }

    /// How long after `earlier` it is; none when it is before it.
    #[must_use]
    pub fn duration_since(self, earlier: Self) -> Option<Duration> {
        u64::try_from(self.seconds - earlier.seconds)
            .ok()
            .map(Duration::from_secs)
    }

    /// The seconds from `earlier` to it, negative when it is before: for a lead or a lag that may be either.
    #[must_use]
    pub const fn seconds_since(self, earlier: Self) -> i64 {
        self.seconds - earlier.seconds
    }

    /// Its calendar fields in the local time zone (`TZ`, else the system's; UTC when the zone can't be read): year,
    /// month (1–12), day, hour, minute.
    #[must_use]
    pub fn local_civil(self) -> (i64, i64, i64, i64, i64) {
        time::civil(time::local_of(self.seconds))
    }

    /// Its calendar fields in UTC: year, month (1–12), day, hour, minute.
    #[must_use]
    pub fn civil(self) -> (i64, i64, i64, i64, i64) {
        time::civil(self.seconds)
    }

    /// Its day in UTC, `YYYY-MM-DD`: how atm writes a date (a project's `meta.created`, a release day).
    #[must_use]
    pub fn date(self) -> String {
        let (year, month, day, _, _) = self.civil();
        format!("{year:04}-{month:02}-{day:02}")
    }

    /// The days from its local day to `date`: 0 on the day, 1 the day before, negative once it has passed; none for a
    /// day the calendar doesn't have (`2026-02-30`). The one due-date rule (ATM-720).
    #[must_use]
    pub fn days_until(self, date: &Date) -> Option<i64> {
        time::days_until(date.as_str(), self.seconds)
    }

    /// When a due date has passed: the last second of that day in the local time zone; none for a day the calendar
    /// doesn't have.
    #[must_use]
    pub fn end_of_day(date: &Date) -> Option<Self> {
        time::end_of_day(date.as_str()).map(Self::from_unix_seconds)
    }
}

/// Seconds past `u64`'s reach of `i64` are the latest time there is: no lease or wait atm keeps comes near it.
fn whole_seconds(by: Duration) -> i64 {
    i64::try_from(by.as_secs()).unwrap_or(i64::MAX)
}

impl From<SystemTime> for Instant {
    /// A reading of the system's clock (a file's modification time), in whole seconds as atm counts time (a fraction
    /// of one is dropped).
    fn from(time: SystemTime) -> Self {
        match time.duration_since(UNIX_EPOCH) {
            Ok(after) => Self::EPOCH + after,
            Err(before) => Self::EPOCH - before.duration(),
        }
    }
}

impl Add<Duration> for Instant {
    type Output = Self;

    /// Later by `by`, in whole seconds (a fraction of one is dropped, as atm counts time).
    fn add(self, by: Duration) -> Self {
        Self::from_unix_seconds(self.seconds.saturating_add(whole_seconds(by)))
    }
}

impl Sub<Duration> for Instant {
    type Output = Self;

    /// Earlier by `by`, in whole seconds.
    fn sub(self, by: Duration) -> Self {
        Self::from_unix_seconds(self.seconds.saturating_sub(whole_seconds(by)))
    }
}

impl fmt::Display for Instant {
    /// As atm writes a time: `YYYY-MM-DDTHH:MM:SSZ`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&time::format_iso(self.seconds))
    }
}

/// A text that isn't a time as atm writes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidInstant(String);

impl fmt::Display for InvalidInstant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} isn't a time as atm writes one (YYYY-MM-DDTHH:MM:SSZ)",
            self.0
        )
    }
}

impl std::error::Error for InvalidInstant {}

impl FromStr for Instant {
    type Err = InvalidInstant;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text).ok_or_else(|| InvalidInstant(text.to_string()))
    }
}

impl Serialize for Instant {
    /// As atm writes a time, so every file is as it was.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

// Its TypeScript type: its text
impl specta::Type for Instant {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        <String as specta::Type>::definition(types)
    }
}

impl<'de> Deserialize<'de> for Instant {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests;
