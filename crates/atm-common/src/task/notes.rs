//! A task's notes (DM-4): what a person or an agent says about it as its status changes, or at any time. Each is
//! `{at, kind, text[, by]}`, appended to `notes` in the order the task file has always had them.

use serde_json::{Map, Value, json};

use super::Task;
use crate::error::{Error, Result};
use crate::{Actor, Instant};

/// The longest note: anything longer belongs in a file in the repository.
pub const MAX_NOTE: usize = 500;

/// What a note says of the task, as the task file's schema lists them (`notes[].kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// A note's text, checked: at most [`MAX_NOTE`] characters.
///
/// # Errors
/// A longer one (exit code 2), with how many characters it has.
pub fn check_note(text: &str) -> Result<&str> {
    let n = text.chars().count();
    if n > MAX_NOTE {
        return Err(Error::Invalid(format!(
            "a note is at most {MAX_NOTE} characters (this one has {n}); put longer text in a file in the repository and mention it in the note"
        )));
    }
    Ok(text)
}

/// One note for an unblocked task: each question with its answer, `; ` between them.
fn answer_note(questions: &[String], answers: &[String]) -> String {
    (0..questions.len().max(answers.len()))
        .map(|i| {
            match (
                questions.get(i).filter(|q| !q.is_empty()),
                answers.get(i).filter(|a| !a.is_empty()),
            ) {
                (Some(q), Some(a)) => format!("{q} → {a}"),
                (Some(q), None) => format!("{q} → (no answer)"),
                (None, Some(a)) => a.clone(),
                (None, None) => answers.get(i).cloned().unwrap_or_default(),
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

impl Task {
    /// A note of `kind` saying `text`, at `at`, by `by` when someone is named.
    ///
    /// # Errors
    /// A text longer than [`MAX_NOTE`] characters; nothing is written then.
    pub fn add_note(
        &mut self,
        kind: NoteKind,
        text: &str,
        by: Option<&Actor>,
        at: Instant,
    ) -> Result<()> {
        check_note(text)?;
        self.push_note(kind, text, by, at);
        Ok(())
    }

    /// The answers to its block's `questions`, in one note, at `at`, by `by` when someone is named; none when there is
    /// nothing to say. Each question was checked when the task was blocked, each answer when it is given: together they
    /// may be longer than one note, and are recorded still, or the task could never be unblocked.
    pub fn add_answers(
        &mut self,
        questions: &[String],
        answers: &[String],
        by: Option<&Actor>,
        at: Instant,
    ) {
        let text = answer_note(questions, answers);
        if !text.is_empty() {
            self.push_note(NoteKind::Answer, &text, by, at);
        }
    }

    fn push_note(&mut self, kind: NoteKind, text: &str, by: Option<&Actor>, at: Instant) {
        let mut note = Map::new();
        note.insert("at".into(), json!(at));
        note.insert("kind".into(), json!(kind.as_str()));
        note.insert("text".into(), json!(text));
        if let Some(by) = by.map(ToString::to_string).filter(|b| !b.is_empty()) {
            note.insert("by".into(), json!(by));
        }
        let notes = self.entry("notes").or_insert_with(|| json!([]));
        if !notes.is_array() {
            *notes = json!([]);
        }
        if let Value::Array(list) = notes {
            list.push(Value::Object(note));
        }
    }
}

#[cfg(test)]
mod tests;
