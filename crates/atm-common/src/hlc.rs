use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Instant;

/// The clone a change was made in, which orders two changes of the same moment: a UUID v7, made once per running atm
/// (ADR-022). Empty for a field written before clocks, whose clock is its record's `updated_at`.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReplicaId(String);

impl ReplicaId {
    /// A new one, never made before.
    #[must_use]
    pub fn new() -> Self {
        Self(uuid::Uuid::now_v7().hyphenated().to_string())
    }

    /// The ID `text` says: lowercase hexadecimal digits and hyphens, or empty for none.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        text.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b) || b == b'-')
            .then(|| Self(text.to_owned()))
    }

    /// As written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// When a field was changed, by a hybrid logical clock (ADR-022): its wall time in milliseconds, a count of the
/// changes in that millisecond, and the clone. Ordered in that order, the same in every clone.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hlc {
    wall: u64,
    count: u32,
    replica: ReplicaId,
}

impl Hlc {
    /// The clock of a change at `now` in `replica`, later than `latest`, the latest clock of the record it changes.
    #[must_use]
    pub fn after(now: Instant, latest: Option<&Self>, replica: &ReplicaId) -> Self {
        let wall = wall_of(now);
        match latest {
            Some(seen) if seen.wall >= wall => Self {
                wall: seen.wall,
                count: seen.count.saturating_add(1),
                replica: replica.clone(),
            },
            _ => Self {
                wall,
                count: 0,
                replica: replica.clone(),
            },
        }
    }

    /// The clock of a field written at `at` before clocks: no clone's, so any clocked change of the same moment is
    /// later.
    #[must_use]
    pub fn before_clocks(at: Option<Instant>) -> Self {
        Self {
            wall: at.map_or(0, wall_of),
            count: 0,
            replica: ReplicaId::default(),
        }
    }

    /// Whether its wall time is more than [`FAR_AHEAD_MS`] after `now`: one of the two computers' clocks is wrong, and
    /// changes made elsewhere without having seen it lose to it until its time has passed (ADR-022's consequences).
    #[must_use]
    pub fn far_ahead_of(&self, now: Instant) -> bool {
        self.wall > wall_of(now).saturating_add(FAR_AHEAD_MS)
    }

    /// How many whole seconds its wall time is after `now`; none when it isn't after it.
    #[must_use]
    pub fn seconds_after(&self, now: Instant) -> Option<u64> {
        self.wall.checked_sub(wall_of(now)).map(|ms| ms / 1000)
    }

    /// Whether its wall time is later than `other`'s: a change counted on from another keeps its wall time.
    #[must_use]
    pub fn wall_after(&self, other: &Self) -> bool {
        self.wall > other.wall
    }

    /// Its wall time, to the second.
    #[must_use]
    pub fn moment(&self) -> Instant {
        Instant::from_unix_seconds(i64::try_from(self.wall / 1000).unwrap_or(i64::MAX))
    }

    /// As text whose order is the clocks' order: its wall time and count zero-padded to a fixed width
    /// (`000001798617977000.0000000003@0193…`), which [`Self::parse`] reads back.
    #[must_use]
    pub fn ordered_text(&self) -> String {
        format!("{:020}.{:010}@{}", self.wall, self.count, self.replica.0)
    }

    /// The clock `text` says (`1798617977000.3@0193…`), read strictly.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (time, replica) = text.split_once('@')?;
        let (wall, count) = time.split_once('.')?;
        let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        if !digits(wall) || !digits(count) {
            return None;
        }
        Some(Self {
            wall: wall.parse().ok()?,
            count: count.parse().ok()?,
            replica: ReplicaId::parse(replica)?,
        })
    }
}

/// How far ahead of the wall time a clock may be before atm warns of it: a minute.
pub const FAR_AHEAD_MS: u64 = 60_000;

fn wall_of(at: Instant) -> u64 {
    u64::try_from(at.unix_seconds())
        .unwrap_or(0)
        .saturating_mul(1000)
}

impl fmt::Display for Hlc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}@{}", self.wall, self.count, self.replica.0)
    }
}

impl Serialize for Hlc {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Hlc {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("{text} isn't a clock")))
    }
}

impl specta::Type for Hlc {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        <String as specta::Type>::definition(types)
    }
}

/// Each field's clock, by the field's name, for the fields written since clocks came; a clock that can't be read is
/// left out, as missing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct FieldClocks(BTreeMap<String, Hlc>);

impl FieldClocks {
    /// `field`'s clock, when it has one.
    #[must_use]
    pub fn of(&self, field: &str) -> Option<&Hlc> {
        self.0.get(field)
    }

    /// `field` changed at `clock`.
    pub fn set(&mut self, field: &str, clock: Hlc) {
        self.0.insert(field.to_owned(), clock);
    }

    /// `field` has no clock.
    pub fn remove(&mut self, field: &str) {
        self.0.remove(field);
    }

    /// The latest of them.
    #[must_use]
    pub fn latest(&self) -> Option<&Hlc> {
        self.0.values().max()
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum WrittenClock {
    Text(String),
    Other(serde::de::IgnoredAny),
}

impl<'de> Deserialize<'de> for FieldClocks {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let written = BTreeMap::<String, WrittenClock>::deserialize(deserializer)?;
        Ok(Self(
            written
                .into_iter()
                .filter_map(|(field, written)| match written {
                    WrittenClock::Text(text) => Hlc::parse(&text).map(|clock| (field, clock)),
                    WrittenClock::Other(_) => None,
                })
                .collect(),
        ))
    }
}

#[cfg(test)]
mod tests;
