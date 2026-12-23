//! A task's conversation (docs/inbox-as-tasks-design.md §4.1): threads, as a code review's chains without the code
//! anchor. Kept as one list of comments in the order they were written (`comments`): a thread's first comment has no
//! `reply_to`, a reply names its thread's first comment, and a resolution is an entry of its own (`resolved`, no text).
//! A thread is an **issue** when the latest of its comments that says (`issue`) says so, a discussion otherwise; an
//! issue is open until a resolution comes after that comment. Nothing is edited or deleted: a wrong comment is
//! corrected by the next.

use std::fmt;

use serde::{Deserialize, Serialize};

use super::Task;
use crate::error::{Error, Result};
use crate::json_record::{Layout, json_record, lenient};
use crate::{Actor, Instant, ProjectReference};

/// The longest comment, as a description or a note may be.
pub const MAX_COMMENT: usize = 20_000;

/// A comment's ID in its task's conversation, `c<n>`: a thread is named by its first comment's.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommentId(String);

/// Its TypeScript type: a text, as a code review's comment ID is (a type of its own would take that name).
impl specta::Type for CommentId {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        <String as specta::Type>::definition(types)
    }
}

impl CommentId {
    /// `id` as a comment's ID.
    ///
    /// # Errors
    /// `Invalid`: not `c` and a number from 1.
    pub fn parse(id: &str) -> Result<Self> {
        Self::number_of(id)
            .map(|_| Self(id.to_string()))
            .ok_or_else(|| {
                Error::Invalid(format!(
                    "{}: a comment's ID is c<number>",
                    crate::quote::quoted(id)
                ))
            })
    }

    /// The ID of comment number `number` (from 1).
    #[must_use]
    pub fn numbered(number: u64) -> Self {
        Self(format!("c{number}"))
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The number it names: 3 for `c3`.
    #[must_use]
    pub fn number(&self) -> u64 {
        Self::number_of(&self.0).unwrap_or_default()
    }

    /// The number `c<n>` names, written as atm writes it (no padding, from 1).
    fn number_of(id: &str) -> Option<u64> {
        let digits = id.strip_prefix('c')?;
        let number: u64 = digits.parse().ok()?;
        (number >= 1 && number.to_string() == digits).then_some(number)
    }
}

impl fmt::Display for CommentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

impl Serialize for CommentId {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for CommentId {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// What a new comment says: Markdown, not blank, at most [`MAX_COMMENT`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentText(String);

impl CommentText {
    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for CommentText {
    type Error = Error;

    /// # Errors
    /// A blank text, or one longer than [`MAX_COMMENT`] characters (exit code 2), with how many it has.
    fn try_from(text: &str) -> Result<Self> {
        if text.trim().is_empty() {
            return Err(Error::Invalid("a comment says something".into()));
        }
        let n = text.chars().count();
        if n > MAX_COMMENT {
            return Err(Error::Invalid(format!(
                "a comment is at most {MAX_COMMENT} characters (this one has {n})"
            )));
        }
        Ok(Self(text.to_string()))
    }
}

/// One entry of a conversation as the task file has it, each field read leniently: a thread's first comment, a reply,
/// or a resolution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self", rename = "TaskComment")]
pub struct Comment {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = CommentId)]
    id: Option<CommentId>,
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
    #[specta(type = String)]
    by: Option<String>,
    /// The thread it replies to, or resolves: its first comment's ID. None for a thread's first comment.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = CommentId)]
    reply_to: Option<CommentId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    text: Option<String>,
    /// Whether its thread needs an outcome, as of this comment: none when it says nothing of that.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = bool)]
    issue: Option<bool>,
    /// A resolution of its thread, not a comment.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = bool)]
    resolved: Option<bool>,
    /// The project whose agent wrote it, when another project's did.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ProjectReference)]
    from_project: Option<ProjectReference>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(Comment, Serialize);

impl Comment {
    /// Its ID; none when it has none that is one.
    #[must_use]
    pub fn id(&self) -> Option<&CommentId> {
        self.id.as_ref()
    }

    /// When it was written.
    #[must_use]
    pub fn at(&self) -> Option<Instant> {
        self.at
    }

    /// Who wrote it.
    #[must_use]
    pub fn by(&self) -> Option<&str> {
        self.by.as_deref()
    }

    /// The thread it belongs to: its first comment's ID, its own for a first comment.
    #[must_use]
    pub fn thread(&self) -> Option<&CommentId> {
        self.reply_to.as_ref().or(self.id.as_ref())
    }

    /// What it says; none for a resolution.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// Whether its thread needs an outcome as of this comment, when it says.
    #[must_use]
    pub fn issue(&self) -> Option<bool> {
        self.issue
    }

    /// Whether it resolves its thread rather than saying something.
    #[must_use]
    pub fn is_resolution(&self) -> bool {
        self.resolved == Some(true)
    }

    /// The project whose agent wrote it, when another project's did.
    #[must_use]
    pub fn from_project(&self) -> Option<&ProjectReference> {
        self.from_project.as_ref()
    }
}

/// Who an open issue waits on (derived, never stored).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "lowercase", rename = "ThreadWaitingOn")]
pub enum WaitingOn {
    /// The task's requester (its `created_by`): someone else started the issue.
    Requester,
    /// No one in particular: the requester started it, and the project owes the outcome.
    Project,
}

/// A thread, read from the comments: its first comment and replies in order, what it is now and who it waits on.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename = "TaskThread")]
pub struct Thread {
    /// Its first comment's ID.
    pub id: CommentId,
    /// Whether it needs an outcome: the latest comment that says decides.
    pub issue: bool,
    /// An issue not resolved since it became one.
    pub open: bool,
    /// Who started it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = String)]
    pub started_by: Option<String>,
    /// Who resolved it, and when: the latest resolution, while it isn't open.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = String)]
    pub resolved_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub resolved_at: Option<Instant>,
    /// Who an open issue waits on.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = WaitingOn)]
    pub waiting_on: Option<WaitingOn>,
    /// Its first comment and its replies, in the order written (resolutions apart).
    pub comments: Vec<Comment>,
}

/// A comment to add: to a new thread, or replying to one.
#[derive(Debug, Clone)]
pub struct NewComment<'a> {
    pub text: CommentText,
    /// The thread it replies to; none to start one.
    pub reply_to: Option<CommentId>,
    /// Ticks or unticks *Issue*; none says nothing (a new thread is then a discussion).
    pub issue: Option<bool>,
    pub by: Option<&'a Actor>,
    pub at: Instant,
    /// The project whose agent writes it, when another project's does.
    pub from_project: Option<ProjectReference>,
}

/// Whether `by` may resolve `thread`: whoever started it, or a person; an agent never resolves another's, a
/// person's least of all (I23's rule, as in reviews).
#[must_use]
pub fn may_resolve(thread: &Thread, by: Option<&Actor>) -> bool {
    match by {
        Some(actor) if actor.is_agent() => thread.started_by.as_deref() == Some(&actor.to_string()),
        _ => true,
    }
}

impl Task {
    /// Its conversation's entries, in the order written.
    pub fn comments(&self) -> std::slice::Iter<'_, Comment> {
        self.comments.as_deref().unwrap_or_default().iter()
    }

    /// Its threads, in the order they were started. An entry without an ID, or a reply to no thread, is left out.
    #[must_use]
    pub fn threads(&self) -> Vec<Thread> {
        let requester = self.created_by().map(ToString::to_string);
        let mut threads: Vec<Thread> = Vec::new();
        for comment in self.comments() {
            let Some(id) = comment.id() else { continue };
            let Some(thread) = (match &comment.reply_to {
                None if !comment.is_resolution() => {
                    threads.push(Thread {
                        id: id.clone(),
                        issue: false,
                        open: false,
                        started_by: comment.by.clone(),
                        resolved_by: None,
                        resolved_at: None,
                        waiting_on: None,
                        comments: Vec::new(),
                    });
                    threads.last_mut()
                }
                None => None,
                Some(first) => threads.iter_mut().find(|t| &t.id == first),
            }) else {
                continue;
            };
            if comment.is_resolution() {
                if thread.open {
                    thread.open = false;
                    thread.resolved_by.clone_from(&comment.by);
                    thread.resolved_at = comment.at;
                }
                continue;
            }
            if let Some(issue) = comment.issue {
                thread.issue = issue;
                thread.open = issue;
                if issue {
                    thread.resolved_by = None;
                    thread.resolved_at = None;
                }
            }
            thread.comments.push(comment.clone());
        }
        for thread in &mut threads {
            thread.waiting_on = thread.open.then(|| {
                if thread.started_by.is_some() && thread.started_by == requester {
                    WaitingOn::Project
                } else {
                    WaitingOn::Requester
                }
            });
        }
        threads
    }

    /// The thread `id` names, if it has one.
    #[must_use]
    pub fn thread(&self, id: &CommentId) -> Option<Thread> {
        self.threads().into_iter().find(|t| &t.id == id)
    }

    /// `new` added to its conversation, with the next comment ID, which it returns.
    ///
    /// # Errors
    /// `NotFound` for a reply to a thread it doesn't have.
    pub fn add_comment(&mut self, new: NewComment) -> Result<CommentId> {
        if let Some(first) = &new.reply_to
            && self.thread(first).is_none()
        {
            return Err(Error::NotFound(format!("no thread {first} on this task")));
        }
        let id = self.next_comment_id();
        self.push_comment(Comment {
            id: Some(id.clone()),
            at: Some(new.at),
            by: new.by.map(ToString::to_string).filter(|b| !b.is_empty()),
            reply_to: new.reply_to,
            text: Some(new.text.as_str().to_string()),
            issue: new.issue,
            resolved: None,
            from_project: new.from_project,
            layout: Layout::default(),
        });
        Ok(id)
    }

    /// The issue `thread` resolved by `by` at `at`.
    ///
    /// # Errors
    /// `NotFound` for a thread it doesn't have; `Refused` for one that isn't an open issue, or that `by` may not resolve
    /// ([`may_resolve`]).
    pub fn resolve_thread(
        &mut self,
        id: &CommentId,
        by: Option<&Actor>,
        at: Instant,
    ) -> Result<()> {
        let thread = self
            .thread(id)
            .ok_or_else(|| Error::NotFound(format!("no thread {id} on this task")))?;
        if !thread.issue {
            return Err(Error::Refused(format!(
                "{id} is a discussion: it has nothing to resolve"
            )));
        }
        if !thread.open {
            return Err(Error::Refused(format!("{id} is resolved already")));
        }
        if !may_resolve(&thread, by) {
            return Err(Error::Refused(format!(
                "only whoever started {id} ({}) or a person resolves it",
                thread.started_by.as_deref().unwrap_or("no one named")
            )));
        }
        let next = self.next_comment_id();
        self.push_comment(Comment {
            id: Some(next),
            at: Some(at),
            by: by.map(ToString::to_string).filter(|b| !b.is_empty()),
            reply_to: Some(id.clone()),
            text: None,
            issue: None,
            resolved: Some(true),
            from_project: None,
            layout: Layout::default(),
        });
        Ok(())
    }

    /// Who its open issues wait on, one entry per issue, in the order they were started (a block's `waiting_on` is
    /// another thing: who a blocked task's questions wait on).
    #[must_use]
    pub fn issues_waiting_on(&self) -> Vec<WaitingOn> {
        self.threads().iter().filter_map(|t| t.waiting_on).collect()
    }

    /// The ID after the highest its conversation has.
    fn next_comment_id(&self) -> CommentId {
        let highest = self
            .comments()
            .filter_map(Comment::id)
            .map(CommentId::number)
            .max()
            .unwrap_or(0);
        CommentId::numbered(highest + 1)
    }

    /// An entry at the end of its conversation: its first when it has none, or none that is a list.
    fn push_comment(&mut self, comment: Comment) {
        self.comments.get_or_insert_with(Vec::new).push(comment);
        self.layout.place("comments");
    }
}

#[cfg(test)]
mod tests;
