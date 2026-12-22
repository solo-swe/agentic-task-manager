//! An inbox item as a task of the `inbox` collection, and back (docs/inbox-as-tasks-design.md §3, ATM-1170).
//!
//! [`InboxItem::to_task`] is what `atm db migrate` writes for each item. [`InboxItem::of_task`] is the item the inbox's
//! commands and routes still show for a task of the collection, until the page shows tasks (ATM-1172).
//!
//! | Item | Task |
//! |---|---|
//! | `id` `IN-12` | `number` 12 (its key `ATM-IN-12`) |
//! | `text` | `description`; `name` its first line |
//! | `state` | `status`: `created`, `injected` (done), `discarded` (skipped) |
//! | `reason` | an `outcome` note, by who discarded it |
//! | `decided_*` | `completed_*` (injected), `skipped_at` and the outcome note's author (discarded) |
//! | a note | a thread of the conversation, a discussion (not ticked *Issue*) |
//! | a question | a thread of the conversation, ticked *Issue* |
//! | an answer | a reply in its question's thread, unticking *Issue*: the question is answered |
//! | `tasks` | not stored: the tasks whose `from` names the item |
//!
//! Every reply a comment keeps its number and its place: the comment `c3` is the reply `r3`. A task's own notes of
//! the kind note (`atm task note` on an item) show as notes too, numbered after the comments.

use super::{InboxItem, ReplyRecord};
use crate::inbox::{InboxState, ReplyKind};
use crate::json_record::Layout;
use crate::task::{CommentId, CommentText, NewComment, NoteKind, NoteText};
use crate::{Actor, Instant, ItemId, ReplyId, StatusId, Task, TaskHandle, TaskId};

/// What an item's text names its task: its first line that says something, trimmed.
#[must_use]
pub fn name_of(text: &str) -> &str {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
}

impl InboxItem {
    /// The task of the `inbox` collection this item is, with the UUID `id`: what `atm db migrate` writes for it.
    /// A reply without a time has the item's last change's, one of no kind is a note; one without a body, or a time
    /// where the item has none, or an answer to no question of the item, is left out.
    #[must_use]
    pub fn to_task(&self, id: &TaskId) -> Task {
        let mut task = Task::draft(name_of(self.text()));
        task.set_id(id);
        task.set_number(self.number());
        task.set_description(self.text());
        if let Ok(status) = StatusId::parse(self.state().as_str()) {
            task.set_status(&status);
        }
        if let Some(at) = self.created_at.or(self.updated_at) {
            task.mark_created(at, self.created_by.as_ref());
        }
        if let Some(from) = &self.from_project {
            task.record_from_project(from);
        }
        self.replies_onto(&mut task);
        let decided = self.decided_at.or(self.updated_at);
        match (self.state(), decided) {
            (InboxState::Injected, Some(at)) => task.complete(at, self.decided_by.as_ref(), None),
            (InboxState::Discarded, Some(at)) => {
                task.skip(at, None, None);
                let reason = self.reason().and_then(|r| NoteText::try_from(r).ok());
                if let Some(reason) = reason {
                    task.add_note(NoteKind::Outcome, &reason, self.decided_by.as_ref(), at);
                }
            }
            _ => {}
        }
        if let Some(at) = self.updated_at {
            task.touch(self.updated_by.as_ref(), at);
        }
        task
    }

    /// Its thread as the task's conversation: each note a discussion, each question a thread ticked *Issue*, each
    /// answer a reply in its question's thread that unticks it.
    fn replies_onto(&self, task: &mut Task) {
        let mut threads: Vec<(ReplyId, CommentId)> = Vec::new();
        for reply in self.replies() {
            // A reply without a time was written when the item last changed, at the latest
            let at = reply.at.or(self.updated_at).or(self.created_at);
            let (Some(body), Some(at)) = (&reply.body, at) else {
                continue;
            };
            // One of no kind (an older atm's) said something all the same
            let kind = reply.kind.unwrap_or(ReplyKind::Note);
            let by = reply.by.as_ref();
            let thread = match kind {
                ReplyKind::Answer => {
                    let asked = reply.answers.as_ref();
                    let Some((_, thread)) = threads.iter().find(|(q, _)| Some(q) == asked) else {
                        continue;
                    };
                    Some(thread.clone())
                }
                _ => None,
            };
            let Ok(text) = CommentText::try_from(body.as_str()) else {
                continue;
            };
            let added = task.add_comment(NewComment {
                text,
                issue: issue_of(kind),
                reply_to: thread,
                by,
                at,
                from_project: reply.from_project.clone(),
            });
            if let (Ok(comment), Some(question)) = (added, &reply.id)
                && kind == ReplyKind::Question
            {
                threads.push((question.clone(), comment));
            }
        }
    }

    /// The item a task of the `inbox` collection is, as the inbox's commands and routes show one: `tasks` the keys of
    /// the tasks made from it (those whose `from` names it).
    #[must_use]
    pub fn of_task(task: &Task, tasks: Vec<TaskHandle>) -> Self {
        let state = task
            .status()
            .and_then(|s| InboxState::parse(s.as_str()))
            .unwrap_or(InboxState::Created);
        // The reason it was discarded: its latest outcome note, while it is discarded
        let outcome = task
            .notes()
            .rev()
            .find(|n| n.kind() == Some(NoteKind::Outcome))
            .filter(|_| state == InboxState::Discarded);
        let (decided_at, decided_by) = match state {
            InboxState::Created => (None, None),
            InboxState::Injected => (task.completed_at(), task.completed_by().cloned()),
            InboxState::Discarded => (
                task.skipped_at(),
                outcome.and_then(|n| n.by()).map(Actor::named),
            ),
        };
        Self {
            id: task.number().map(ItemId::numbered),
            text: Some(task.description().unwrap_or_default().to_string()),
            state: Some(state),
            created_at: task.created_at(),
            created_by: task.created_by().cloned(),
            updated_at: task.updated_at(),
            from_project: task.from_project().cloned(),
            updated_by: task.updated_by().cloned(),
            reason: outcome.and_then(|n| n.text()).map(ToString::to_string),
            tasks: (!tasks.is_empty()).then_some(tasks),
            decided_at,
            decided_by,
            replies: Some(replies_of(task)).filter(|r| !r.is_empty()),
            layout: Layout::default(),
        }
    }
}

/// What a reply of `kind` ticks as a comment: a question starts an issue, an answer unticks it (the question is
/// answered), a note says nothing of it (a discussion).
#[must_use]
pub fn issue_of(kind: ReplyKind) -> Option<bool> {
    match kind {
        ReplyKind::Note => None,
        ReplyKind::Question => Some(true),
        ReplyKind::Answer => Some(false),
    }
}

/// A task's conversation and notes as an item's thread, in the order written: a comment `c3` the reply `r3` (a
/// question when it starts a thread ticked *Issue*, an answer when it replies in one, a note otherwise), each of its
/// own notes of the kind note a note numbered after the comments.
fn replies_of(task: &Task) -> Vec<ReplyRecord> {
    // A question is a thread ticked Issue when it was started; its answer may untick it
    let questions: Vec<&CommentId> = task
        .comments()
        .filter(|c| c.issue() == Some(true) && c.thread() == c.id())
        .filter_map(|c| c.id())
        .collect();
    let issue = |id: &CommentId| questions.contains(&id);
    let mut replies: Vec<(Option<Instant>, ReplyRecord)> = task
        .comments()
        .filter(|c| !c.is_resolution())
        .filter_map(|comment| {
            let id = comment.id()?;
            let thread = comment.thread()?;
            let (kind, answers) = match (thread == id, issue(thread)) {
                (true, true) => (ReplyKind::Question, None),
                (false, true) => (ReplyKind::Answer, Some(ReplyId::numbered(thread.number()))),
                _ => (ReplyKind::Note, None),
            };
            let record = reply(
                ReplyId::numbered(id.number()),
                kind,
                (comment.by(), comment.at()),
                comment.text(),
            );
            Some((
                comment.at(),
                ReplyRecord {
                    answers,
                    from_project: comment.from_project().cloned(),
                    ..record
                },
            ))
        })
        .collect();
    let past = task
        .comments()
        .filter_map(|c| c.id().map(CommentId::number))
        .max()
        .unwrap_or(0);
    let notes = task.notes().filter(|n| n.kind() == Some(NoteKind::Note));
    for (n, note) in (past + 1..).zip(notes) {
        let record = reply(
            ReplyId::numbered(n),
            ReplyKind::Note,
            (note.by(), note.at()),
            note.text(),
        );
        replies.push((note.at(), record));
    }
    // In the order written; at the same moment, the conversation's first
    replies.sort_by_key(|(at, _)| *at);
    replies.into_iter().map(|(_, record)| record).collect()
}

/// A reply of the item shown: `id`, of `kind`, by whom and when, saying `body`.
fn reply(
    id: ReplyId,
    kind: ReplyKind,
    (by, at): (Option<&str>, Option<Instant>),
    body: Option<&str>,
) -> ReplyRecord {
    ReplyRecord {
        id: Some(id),
        kind: Some(kind),
        by: by.map(Actor::named),
        at,
        body: body.map(ToString::to_string),
        answers: None,
        from_project: None,
        open: None,
        layout: Layout::default(),
    }
}

#[cfg(test)]
mod tests;
