//! A file of the project as the document viewer shows it (docs/documents-design.md §4a), and the project's documents
//! as the Documents page lists them (§2–§3). What atm works out from the files and hands to its front ends: reading
//! the files, and what may be read, is atm-docs'.

use serde::Serialize;
use serde_json::Value;

use crate::{DocumentPath, Instant, ObjectId, ProjectPath};

/// What a file is, for the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentKind {
    /// A Markdown file, rendered as it is.
    Markdown,
    /// Source code, shown in a fence of its language.
    Code,
    /// Any other text, shown in a plain fence.
    Text,
    /// One of the image types the viewer shows.
    Image,
    /// Bytes that are no text (or an image that isn't the one its name says): only said to be there.
    Binary,
}

impl DocumentKind {
    /// The kind's name, as it is served.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Markdown => "markdown",
            Self::Code => "code",
            Self::Text => "text",
            Self::Image => "image",
            Self::Binary => "binary",
        }
    }
}

/// A file of the project for the viewer, from the working copy or as a commit or a tree has it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Document {
    pub path: DocumentPath,
    pub kind: DocumentKind,
    /// The fence language of code.
    pub language: Option<&'static str>,
    /// Its text, when it is text.
    pub text: Option<String>,
    /// The `CompMD` document to render: a Markdown file as it is, code and text in a fence, an image as a Markdown
    /// image of its own name, a binary file as a line saying so.
    pub document: String,
    /// How many lines of `document` come before the file's first (the fence's opening line).
    pub line_offset: u32,
    /// The lines of its text.
    pub lines: usize,
    pub bytes: usize,
    /// When the working copy's file last changed; none for a file read from a commit.
    pub modified_at: Option<Instant>,
    /// Whether git tracks it; none when git doesn't say.
    pub tracked: Option<bool>,
    /// The commit it is read at: the working copy's `HEAD`, or the commit asked for (none for a tree).
    pub commit: Option<ObjectId>,
    /// The commit or tree it was read from, when one was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<ObjectId>,
    /// For a file in a submodule, the innermost one it is in (T-408).
    pub submodule: Option<DocumentSubmodule>,
}

/// The submodule a file of the viewer is in, so the page can link to the file where the submodule is hosted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DocumentSubmodule {
    /// Its folder from the project's root, the folders of the submodules it is nested in first.
    pub path: ProjectPath,
    /// Its checkout's `HEAD`; none when git can't say.
    pub commit: Option<ObjectId>,
    /// The web address of its `origin`; none without one, or one that isn't a web host's.
    pub repository: Option<String>,
}

/// A submodule a repository records (mode 160000), and whether it is checked out here (its folder has a checkout of
/// its own): one that isn't has no files to list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListedSubmodule {
    /// Its folder: from the repository's root as git lists it, from the project's root in a [`DocumentList`].
    pub path: ProjectPath,
    pub checked_out: bool,
}

impl Document {
    /// The document as it is served.
    ///
    /// # Panics
    /// Never: a document holds texts, numbers and JSON values only, which always serialize.
    #[must_use]
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("a document of JSON values serializes")
    }
}

/// One document in the Documents page's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DocumentSummary {
    pub path: DocumentPath,
    /// Its first level-one heading, else its file's name.
    pub title: String,
    pub bytes: u64,
    pub modified_at: Instant,
    pub tracked: bool,
}

/// The project's documents as the Documents page lists them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DocumentList {
    /// Whether the project is in a git repository: without one there are no documents, and the page says why.
    pub git: bool,
    /// How many documents match beyond those listed.
    pub more: usize,
    /// The documents, by path.
    pub documents: Vec<DocumentSummary>,
    /// The project's submodules, nested ones too, by path.
    pub submodules: Vec<ListedSubmodule>,
}

impl DocumentList {
    /// The list of a project outside git.
    #[must_use]
    pub fn without_git() -> Self {
        Self {
            git: false,
            more: 0,
            documents: Vec::new(),
            submodules: Vec::new(),
        }
    }

    /// The list as it is served.
    ///
    /// # Panics
    /// Never: a list holds texts, numbers and JSON values only, which always serialize.
    #[must_use]
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("a list of JSON values serializes")
    }
}

#[cfg(test)]
mod tests;
