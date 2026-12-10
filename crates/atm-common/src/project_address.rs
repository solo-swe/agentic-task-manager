//! Where a workspace finds one of its projects (ADR-013 §5): a URI whose scheme says what opens it, `file:///home/me/app`
//! or `memory:app`. A plain path is a `file` address, so the workspace files written before addresses keep working.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::{Error, Result};

/// The scheme of a project in a folder: its repository's working copy.
pub const FILE_SCHEME: &str = "file";

/// A project's address: its scheme, and where that scheme finds it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProjectAddress {
    scheme: String,
    location: String,
}

impl ProjectAddress {
    /// The address `text` writes: `scheme:location`, `file://` and a path, or a plain path (a `file` address). A
    /// scheme is a lowercase letter, then lowercase letters, digits, `+`, `-` or `.`, two characters at least, so a
    /// Windows drive (`C:\…`) is a path.
    ///
    /// # Errors
    /// `Invalid`: nothing, or a scheme with nothing after it.
    pub fn parse(text: &str) -> Result<Self> {
        let refuse = |why: &str| Error::Invalid(format!("{text:?}: {why}"));
        if text.is_empty() {
            return Err(refuse("not a project's address"));
        }
        let (scheme, location) = match text.split_once(':') {
            Some((FILE_SCHEME, rest)) if rest.starts_with("//") => (FILE_SCHEME, &rest[2..]),
            Some((scheme, rest)) if is_scheme(scheme) => (scheme, rest),
            _ => (FILE_SCHEME, text),
        };
        if location.is_empty() {
            return Err(refuse(
                "an address names where its scheme finds the project",
            ));
        }
        Ok(Self {
            scheme: scheme.into(),
            location: location.into(),
        })
    }

    /// The address of the project in `folder`.
    #[must_use]
    pub fn of_folder(folder: &Path) -> Self {
        Self {
            scheme: FILE_SCHEME.into(),
            location: folder.to_string_lossy().into_owned(),
        }
    }

    /// What opens it.
    #[must_use]
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// Where its scheme finds it: a `file` address's folder, a `memory` address's name.
    #[must_use]
    pub fn location(&self) -> &str {
        &self.location
    }

    /// The folder of a `file` address; none for any other.
    #[must_use]
    pub fn folder(&self) -> Option<PathBuf> {
        (self.scheme == FILE_SCHEME).then(|| PathBuf::from(&self.location))
    }
}

/// `file://` and the path for a folder, `scheme:location` for any other.
impl fmt::Display for ProjectAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.scheme == FILE_SCHEME {
            write!(f, "file://{}", self.location)
        } else {
            write!(f, "{}:{}", self.scheme, self.location)
        }
    }
}

fn is_scheme(text: &str) -> bool {
    let mut bytes = text.bytes();
    text.len() >= 2
        && bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+-.".contains(&b))
}

#[cfg(test)]
mod tests;
