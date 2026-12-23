//! A day as the task file writes it (a sprint's due date, a release's target): `YYYY-MM-DD`, digits and dashes in their
//! places. Read once, written as the text it was read from; not a check of the calendar (atm never made one).

use std::fmt;

/// A day, `YYYY-MM-DD`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Date(String);

impl Date {
    /// `text` as a day; none when it isn't `YYYY-MM-DD`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let shaped = bytes.len() == 10
            && bytes.iter().enumerate().all(|(i, b)| {
                if i == 4 || i == 7 {
                    *b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            });
        shaped.then(|| Self(text.to_string()))
    }

    /// Its text, `YYYY-MM-DD`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

impl serde::Serialize for Date {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

// Its TypeScript type: its text
impl specta::Type for Date {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        <String as specta::Type>::definition(types)
    }
}

impl<'de> serde::Deserialize<'de> for Date {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(deserializer)?;
        Self::parse(&text)
            .ok_or_else(|| serde::de::Error::custom(format!("{text:?} is no date (YYYY-MM-DD)")))
    }
}

#[cfg(test)]
mod tests {
    use super::Date;

    #[test]
    fn a_date_is_four_two_and_two_digits_between_dashes() {
        for text in ["2026-12-10", "0000-00-00", "2026-02-31"] {
            assert_eq!(Date::parse(text).unwrap().as_str(), text, "{text}");
        }
        for text in [
            "",
            "2026-1-10",
            "2026/12/10",
            "26-12-10",
            "2026-12-10T00:00:00Z",
            "Friday",
            "2026-12-1x",
            "２０２６-12-10",
        ] {
            assert_eq!(Date::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_date_is_read_and_written_as_its_text() {
        let date: Date = serde_json::from_str(r#""2026-12-10""#).unwrap();
        assert_eq!(date.to_string(), "2026-12-10");
        assert_eq!(serde_json::to_string(&date).unwrap(), r#""2026-12-10""#);
        for refused in [r#""July""#, "20261210", "null"] {
            assert!(serde_json::from_str::<Date>(refused).is_err(), "{refused}");
        }
    }
}
