//! What workspaces and their projects are known by (ADR-003 §1, ADR-013): each ID a key in URLs and a file name, so
//! it is checked once, where it comes in (a command line, a route, a stored file), and held as its type after.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Error, Result};

/// Letters, digits, `.`, `_` and `-`, 1 to 64 of them: what a workspace's or project's ID may be made of.
fn id_characters(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// A workspace's ID: its file's name, so never starting with `.` (its folder's own files do, `.order.json`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "specta", derive(specta::Type), specta(transparent))]
pub struct WorkspaceId(String);

impl WorkspaceId {
    /// The workspace every project atm meets joins, always there.
    pub const DEFAULT: &str = "default";

    /// `id` as a workspace's ID.
    ///
    /// # Errors
    /// `Invalid`: not 1 to 64 letters, digits, `.`, `_` and `-`, or starting with `.`.
    pub fn parse(id: &str) -> Result<Self> {
        if id_characters(id) && !id.starts_with('.') {
            Ok(Self(id.to_string()))
        } else {
            Err(Error::Invalid(format!(
                "{id:?} isn't a workspace ID (letters, digits, '.', '_' and '-')"
            )))
        }
    }

    /// The `default` workspace's ID.
    #[must_use]
    pub fn default_workspace() -> Self {
        Self(Self::DEFAULT.to_string())
    }

    /// Whether it is `default`'s, which can't be deleted or renamed.
    #[must_use]
    pub fn is_default(&self) -> bool {
        self.0 == Self::DEFAULT
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A project's ID in a workspace: a key in URLs (`p/<id>/…`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "specta", derive(specta::Type), specta(transparent))]
pub struct ProjectId(String);

impl ProjectId {
    /// `id` as a project's ID.
    ///
    /// # Errors
    /// `Invalid`: not 1 to 64 letters, digits, `.`, `_` and `-`.
    pub fn parse(id: &str) -> Result<Self> {
        if id_characters(id) {
            Ok(Self(id.to_string()))
        } else {
            Err(Error::Invalid(format!(
                "{id:?} isn't a project ID (letters, digits, '.', '_' and '-')"
            )))
        }
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

macro_rules! text_id {
    ($id:ident) => {
        impl fmt::Display for $id {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                // Padded, so a width or an alignment holds as for the text
                f.pad(&self.0)
            }
        }

        impl AsRef<str> for $id {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl PartialEq<str> for $id {
            fn eq(&self, other: &str) -> bool {
                self.0 == other
            }
        }

        impl PartialEq<&str> for $id {
            fn eq(&self, other: &&str) -> bool {
                self.0 == *other
            }
        }

        impl PartialEq<String> for $id {
            fn eq(&self, other: &String) -> bool {
                &self.0 == other
            }
        }

        impl Serialize for $id {
            fn serialize<S: Serializer>(
                &self,
                serializer: S,
            ) -> std::result::Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $id {
            fn deserialize<D: Deserializer<'de>>(
                deserializer: D,
            ) -> std::result::Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                Self::parse(&text).map_err(serde::de::Error::custom)
            }
        }
    };
}

pub(crate) use text_id;

text_id!(WorkspaceId);
text_id!(ProjectId);

/// The order workspaces, or a workspace's projects, are listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// The order the user set (workspaces: `default` first and the rest by ID until moved; projects: as added).
    Display,
    /// The one the user opened last first, then the others they opened, then the rest in [`Order::Display`]'s order.
    LastAccessed,
}

#[cfg(test)]
mod tests;
