//! `atm task comment` and `atm task resolve` (docs/inbox-as-tasks-design.md §4.1): a task's conversation, threads as a
//! review's chains without the code anchor, on any task whatever its status. Who may write is the collection's policy;
//! who may resolve an issue is atm-common's rule ([`atm_common::task::may_resolve`]).

use atm_common::task::{CommentId, CommentText, NewComment, Thread};
use atm_common::{ProjectReference, Result, Task, TaskId, Vocabulary};
use atm_db::working::ChangeData;

use super::{archived_tasks, snapshot};
use crate::project::Project;

/// A comment as a command or a route asks for it. A page's body (the REST route, the app's command) is read into it
/// with only `text`, `reply_to` and `issue`: a page writes as its project's user, never as another project.
#[derive(Debug, Clone, Default, serde::Deserialize, specta::Type)]
#[serde(deny_unknown_fields)]
pub struct CommentRequest {
    pub text: String,
    /// The thread it replies to (`c3`); none starts one.
    #[serde(default)]
    #[specta(optional)]
    pub reply_to: Option<String>,
    /// `--issue` (true) or `--no-issue` (false); none says nothing.
    #[serde(default)]
    #[specta(optional)]
    pub issue: Option<bool>,
    /// The project whose agent writes it, when another project's does.
    #[serde(skip)]
    pub from_project: Option<ProjectReference>,
}

/// A conversation's change from the page: the thread as it is now, the routes' and the commands' answer.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
pub struct ThreadAnswer {
    pub thread: Option<Thread>,
}

/// What a comment made: the task as written, and the comment's ID.
#[derive(Debug, Clone)]
pub struct CommentReceipt {
    pub task: Task,
    pub comment: CommentId,
}

impl CommentReceipt {
    /// The thread the comment is in, as it is now.
    #[must_use]
    pub fn thread(&self) -> Option<Thread> {
        thread_of(&self.task, &self.comment)
    }
}

/// The thread of `task` that `comment` is in (its first comment or a reply), as it is now.
#[must_use]
pub fn thread_of(task: &Task, comment: &CommentId) -> Option<Thread> {
    task.threads()
        .into_iter()
        .find(|t| t.comments.iter().any(|c| c.id() == Some(comment)))
}

/// The working task `task_id` with `change` made on it, as the project's actor, in one change of the store: refused
/// for an unknown or archived task, or when its collection's policy doesn't let the actor write in a conversation.
fn change_conversation<T>(
    project: &mut Project,
    task_id: &TaskId,
    mut change: impl FnMut(&mut Task) -> Result<T>,
) -> Result<(Task, T)> {
    let actor = project.actor().cloned();
    let stamp = project.now();
    project.change(|work: &mut ChangeData| {
        let collection = Vocabulary::of_record(&work.record)?.collection;
        collection.require_person(
            collection.policy().comment,
            actor.as_ref(),
            "write in a task's conversation",
        )?;
        let (tasks, at) = snapshot(&work.record, task_id);
        let Some(at) = at else {
            let archived = archived_tasks(work)?
                .iter()
                .any(|t| t.id() == Some(task_id));
            return Err(crate::lookup::no_task(task_id, archived));
        };
        let mut task = tasks[at].clone();
        let made = change(&mut task)?;
        task.touch(actor.as_ref(), stamp);
        work.tasks()[at] = task.clone();
        Ok((task, made))
    })
}

/// A comment on a task: a new thread, or a reply to one, ticking or unticking *Issue* when asked. Returns the task and
/// the comment's ID.
///
/// # Errors
/// An unknown or archived task, a thread it doesn't have, a blank comment or one too long, the policy's refusal, a
/// store error.
pub fn comment_on_task(
    project: &mut Project,
    task_id: &TaskId,
    request: &CommentRequest,
) -> Result<CommentReceipt> {
    let text = CommentText::try_from(request.text.as_str())?;
    let reply_to = request
        .reply_to
        .as_deref()
        .map(CommentId::parse)
        .transpose()?;
    let actor = project.actor().cloned();
    let at = project.now();
    let (task, comment) = change_conversation(project, task_id, |task| {
        task.add_comment(NewComment {
            text: text.clone(),
            reply_to: reply_to.clone(),
            issue: request.issue,
            by: actor.as_ref(),
            at,
            from_project: request.from_project.clone(),
        })
    })?;
    Ok(CommentReceipt { task, comment })
}

/// The issue `thread` of a task resolved, as the project's actor. Returns the task.
///
/// # Errors
/// An unknown or archived task, a thread it doesn't have or that isn't an open issue, an agent resolving an issue it
/// didn't start, the policy's refusal, a store error.
pub fn resolve_task_thread(project: &mut Project, task_id: &TaskId, thread: &str) -> Result<Task> {
    let thread = CommentId::parse(thread)?;
    let actor = project.actor().cloned();
    let at = project.now();
    let (task, ()) = change_conversation(project, task_id, |task| {
        task.resolve_thread(&thread, actor.as_ref(), at)
    })?;
    Ok(task)
}

#[cfg(test)]
mod tests;
