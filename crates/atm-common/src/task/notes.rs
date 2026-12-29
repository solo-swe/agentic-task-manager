use std::fmt;

use serde::{Deserialize, Serialize};

use super::Task;
use crate::error::{Error, Result};
use crate::json_record::lenient;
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

fn within_a_note(text: String) -> Result<String> {
    let n = text.chars().count();
    if n > MAX_NOTE {
        return Err(Error::Invalid(format!(
            "a note is at most {MAX_NOTE} characters (this one has {n}); put longer text in a file in the repository and mention it in the note"
        )));
    }
    Ok(text)
}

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

/// A note's identity on its task: a UUID v7 made of when it was written and a digest of what it says, by whom and of
/// which kind. The same note written again has the same identity, so a write repeated finds it there.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(transparent)]
#[specta(transparent)]
pub struct NoteId(String);

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a(seed: u64, parts: &[&str]) -> u64 {
    parts.iter().fold(seed, |hash, part| {
        part.bytes()
            .chain(std::iter::once(0))
            .fold(hash, |h, byte| {
                (h ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
            })
    })
}

impl NoteId {
    /// The identity of the note of `kind` saying `text`, by `by` when someone is named, written at `at`.
    #[must_use]
    pub fn of(kind: NoteKind, text: &str, by: Option<&str>, at: Instant) -> Self {
        let parts = [kind.as_str(), text, by.unwrap_or_default()];
        let mut digest = [0u8; 10];
        digest[..8].copy_from_slice(&fnv1a(FNV_OFFSET, &parts).to_be_bytes());
        digest[8..].copy_from_slice(&fnv1a(!FNV_OFFSET, &parts).to_be_bytes()[..2]);
        let millis = u64::try_from(at.unix_millis()).unwrap_or_default();
        Self(
            uuid::Builder::from_unix_timestamp_millis(millis, &digest)
                .into_uuid()
                .to_string(),
        )
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for NoteId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A note as the task file has it, each field read leniently: a note written elsewhere may lack any of them, or say
/// more than [`MAX_NOTE`] characters (a block's answers do). A note from before notes had IDs has none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct Note {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = NoteId)]
    id: Option<NoteId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    at: Option<Instant>,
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
}

impl Note {
    fn new(kind: NoteKind, text: String, by: Option<&Actor>, at: Instant) -> Self {
        let by = by.map(ToString::to_string).filter(|b| !b.is_empty());
        Self {
            id: Some(NoteId::of(kind, &text, by.as_deref(), at)),
            at: Some(at),
            kind: Some(kind),
            text: Some(text),
            by,
        }
    }

    /// Its identity; none for a note from before notes had IDs.
    #[must_use]
    pub fn id(&self) -> Option<&NoteId> {
        self.id.as_ref()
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
    /// A note of `kind` saying `text`, at `at`, by `by` when someone is named; the same note added again is kept once.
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

    fn push_note(&mut self, note: Note) {
        let notes = self.notes.get_or_insert_with(Vec::new);
        if !notes
            .iter()
            .any(|kept| kept.id.is_some() && kept.id == note.id)
        {
            notes.push(note);
        }
    }
}

#[cfg(test)]
mod tests;
