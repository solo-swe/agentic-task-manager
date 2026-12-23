//! A task's notes (DM-4): what a person or an agent says about it as its status changes, or at any time. Each is
//! `{at, kind, text[, by]}`, appended to `notes` in the order the task file has always had them. What is said is at
//! most [`MAX_NOTE`] characters ([`NoteText`]), as is each question a block asks ([`Question`]) and each answer to one
//! ([`Answer`]); a block's answers are recorded together in one note, however long.

use std::fmt;

use serde::{Deserialize, Serialize};

use super::Task;
use crate::error::{Error, Result};
use crate::json_record::{Layout, json_record, lenient};
use crate::{Actor, Instant};

/// The longest note, as a description or a comment may be (docs/inbox-as-tasks-design.md §4.1: it was 500, which cut
/// handoffs short): anything longer belongs in a file in the repository.
pub const MAX_NOTE: usize = 20_000;

/// What a note says of the task, as the task file's schema lists them (`notes[].kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum NoteKind {
    /// What is done and what is left, for whoever takes the task next.
    Handoff,
    /// How the work ended.
    Outcome,
    /// What a reviewer should check.
    Review,
    /// What a reviewer wants changed.
    Rejection,
    /// Why an attempt failed.
    Failure,
    /// A block's questions with their answers.
    Answer,
    Note,
}

impl NoteKind {
    /// Its name in the task file.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Handoff => "handoff",
            Self::Outcome => "outcome",
            Self::Review => "review",
            Self::Rejection => "rejection",
            Self::Failure => "failure",
            Self::Answer => "answer",
            Self::Note => "note",
        }
    }
}

/// `text`, when it is at most [`MAX_NOTE`] characters.
///
/// # Errors
/// A longer one (exit code 2), with how many characters it has.
fn within_a_note(text: String) -> Result<String> {
    let n = text.chars().count();
    if n > MAX_NOTE {
        return Err(Error::Invalid(format!(
            "a note is at most {MAX_NOTE} characters (this one has {n}); put longer text in a file in the repository and mention it in the note"
        )));
    }
    Ok(text)
}

/// A text of at most [`MAX_NOTE`] characters, checked where it comes in: what a note says, a block's question, an
/// answer to one. Written as its text.
macro_rules! note_sized_text {
    ($text:ident) => {
        impl $text {
            /// Its text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $text {
            type Error = Error;

            /// # Errors
            /// A text longer than [`MAX_NOTE`] characters (exit code 2), with how many characters it has.
            fn try_from(text: String) -> Result<Self> {
                within_a_note(text).map(Self)
            }
        }

        impl TryFrom<&str> for $text {
            type Error = Error;

            /// # Errors
            /// A text longer than [`MAX_NOTE`] characters (exit code 2), with how many characters it has.
            fn try_from(text: &str) -> Result<Self> {
                Self::try_from(text.to_string())
            }
        }

        impl fmt::Display for $text {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl Serialize for $text {
            fn serialize<S: serde::Serializer>(
                &self,
                serializer: S,
            ) -> std::result::Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $text {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> std::result::Result<Self, D::Error> {
                Self::try_from(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
            }
        }
    };
}

/// What a new note says: at most [`MAX_NOTE`] characters.
#[derive(Debug, Clone, PartialEq, Eq, specta::Type)]
#[specta(transparent)]
pub struct NoteText(String);

/// A question a blocked task asks: at most [`MAX_NOTE`] characters.
#[derive(Debug, Clone, PartialEq, Eq, specta::Type)]
#[specta(transparent)]
pub struct Question(String);

/// An answer to a blocked task's question: at most [`MAX_NOTE`] characters.
#[derive(Debug, Clone, PartialEq, Eq, specta::Type)]
#[specta(transparent)]
pub struct Answer(String);

note_sized_text!(NoteText);
note_sized_text!(Question);
note_sized_text!(Answer);

/// A note as the task file has it, each field read leniently: a note written elsewhere may lack any of them, or say
/// more than [`MAX_NOTE`] characters (a block's answers do).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct Note {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    at: Option<Instant>,
    /// None for a kind this atm doesn't know.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = NoteKind)]
    kind: Option<NoteKind>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    text: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    by: Option<String>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(Note, Serialize);

impl Note {
    fn new(kind: NoteKind, text: String, by: Option<&Actor>, at: Instant) -> Self {
        Self {
            at: Some(at),
            kind: Some(kind),
            text: Some(text),
            by: by.map(ToString::to_string).filter(|b| !b.is_empty()),
            layout: Layout::default(),
        }
    }

    /// When it was written; none when that isn't a time.
    #[must_use]
    pub fn at(&self) -> Option<Instant> {
        self.at
    }

    /// What it says of the task; none for a kind this atm doesn't know.
    #[must_use]
    pub fn kind(&self) -> Option<NoteKind> {
        self.kind
    }

    /// What it says.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// Who wrote it, when someone was named.
    #[must_use]
    pub fn by(&self) -> Option<&str> {
        self.by.as_deref()
    }
}

/// One note for an unblocked task: each question with its answer, `; ` between them.
fn answer_note(questions: &[Question], answers: &[Answer]) -> String {
    (0..questions.len().max(answers.len()))
        .map(|i| {
            let question = questions.get(i).map(Question::as_str);
            let answer = answers.get(i).map(Answer::as_str);
            match (
                question.filter(|q| !q.is_empty()),
                answer.filter(|a| !a.is_empty()),
            ) {
                (Some(q), Some(a)) => format!("{q} → {a}"),
                (Some(q), None) => format!("{q} → (no answer)"),
                (None, Some(a)) => a.to_string(),
                (None, None) => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

impl Task {
    /// A note of `kind` saying `text`, at `at`, by `by` when someone is named.
    pub fn add_note(&mut self, kind: NoteKind, text: &NoteText, by: Option<&Actor>, at: Instant) {
        self.push_note(Note::new(kind, text.as_str().to_string(), by, at));
    }

    /// The answers to its block's `questions`, in one note, at `at`, by `by` when someone is named; none when there is
    /// nothing to say. Each question was checked when the task was blocked, each answer when it is given: together they
    /// may be longer than one note, and are recorded still, or the task could never be unblocked.
    pub fn add_answers(
        &mut self,
        questions: &[Question],
        answers: &[Answer],
        by: Option<&Actor>,
        at: Instant,
    ) {
        let text = answer_note(questions, answers);
        if !text.is_empty() {
            self.push_note(Note::new(NoteKind::Answer, text, by, at));
        }
    }

    /// A note at the end of its notes: their first when it has none, or none that are a list.
    fn push_note(&mut self, note: Note) {
        self.notes.get_or_insert_with(Vec::new).push(note);
        self.layout.place("notes");
    }
}

#[cfg(test)]
mod tests;
