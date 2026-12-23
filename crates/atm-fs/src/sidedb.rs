//! What atm's stores on sidedb share (ADR-017): a record's values as sidedb's scalars ([`scalar`]), the lines one
//! import writes ([`lines`]), and the change feed a subscription follows ([`feed`]). The task store (atm-db) keeps its
//! items in one database, the review store (atm-review) in another, each with its own schema.

pub mod feed;
pub mod lines;
pub mod scalar;

/// The name of a sidedb database, in a clone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseName(String);

impl DatabaseName {
    /// The database `name` names; `default` for none or an empty name.
    #[must_use]
    pub fn or(name: Option<&str>, default: &str) -> Self {
        Self(
            name.filter(|n| !n.trim().is_empty())
                .unwrap_or(default)
                .trim()
                .to_string(),
        )
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::DatabaseName;

    #[test]
    fn a_database_is_the_one_named_or_the_default_for_none() {
        for (name, kept) in [
            (Some(" x "), "x"),
            (Some(" "), "atm"),
            (Some(""), "atm"),
            (None, "atm"),
        ] {
            assert_eq!(DatabaseName::or(name, "atm").as_str(), kept, "{name:?}");
        }
    }
}
