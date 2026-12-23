//! The inbox's rules (docs/inbox-design.md §3–§4, ATM-759): a project's raw input, `IN-<n>` items, each created by a
//! person, then discarded with a reason or injected into the tasks made from it. Who may move an item, from which
//! state, and what each move records; the front ends (`atm inbox`, the REST routes, the app's commands) only ask.
//!
//! The items are the tasks of the `inbox` collection (ADR-019, docs/inbox-as-tasks-design.md §3, ATM-1170): each move
//! is a change of the collection's task, and the front ends are given the item it is
//! ([`InboxItem::of_task`]) until the page shows tasks (ATM-1172).
//!
//! | Move | Who | From | The task |
//! |---|---|---|---|
//! | add | a person; from another project, an agent too (ATM-772: recorded as `from_project`) | — | created |
//! | edit | a person | created | its description (and its name, while it is the text's first line) |
//! | discard (a reason) | anyone (an agent on the user's word: the triage skill) | created | skipped, the reason an outcome note |
//! | inject (tasks that exist) | anyone | created; final | done; each task's `from` names it |
//! | restore | a person | discarded | back to created |
//!
//! Replies (docs/inbox-replies-design.md §3, ATM-810), a thread under each item, kept through every state:
//!
//! | Reply | Who | While | The task |
//! |---|---|---|---|
//! | note | anyone of the project (the triage skill: its proposals and decisions) | any state | a thread of its conversation, a discussion |
//! | question | anyone of the project | created | a thread of its conversation, ticked *Issue* |
//! | answer (to a question) | the requester (`created_by`); any person of the project; from the project the item came from (`from_project`), anyone there | any state | a reply in the question's thread, unticking it |
//!
//! Each move runs in one change of the inbox, under its lock. An injection writes the tasks' `from` first, then the
//! item: two stores, a lock each, and a task's `from` naming an item still open harms nothing (it is injected again).

use std::collections::BTreeMap;

use atm_common::archive::archive_settings;
use atm_common::inbox::{
    ChangedItem, InboxItem, InboxReply, InboxState, ItemReference, MAX_REPLIES, NewReply,
    ReplyKind, ShownItem, TaskState, checked_body, checked_reason, checked_text, issue_of,
    item_key, name_of,
};
use atm_common::keys::{key_of as task_key_of, next_task_number};
use atm_common::search::SearchText;
use atm_common::task::{CommentId, CommentText, NewComment, NoteKind, NoteText};
use atm_common::vocabulary::Kind;
use atm_common::{
    Actor, Collection, Error, ItemId, ProjectKey, ProjectReference, ProjectUid, ReplyId, Result,
    Source, StatusId, Task, TaskHandle, TaskId, Vocabulary,
};
use atm_db::Store;
use serde::{Deserialize, Serialize};

use crate::archive::{ArchiveRequest, archive_finished, unarchive_tasks};
use crate::project::Project;

const INBOX: Collection = Collection::Inbox;
const TASKS: Collection = Collection::Tasks;

/// Which items a listing gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listing {
    /// The open ones (created): the default.
    Open,
    /// Those in one state.
    In(InboxState),
    /// All of them.
    All,
}

/// An inbox's items as one listing gives them, newest first, and how many there are in each state (of the whole
/// inbox, or archive, whatever the listing).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InboxPage {
    pub items: Vec<ShownItem>,
    pub created: usize,
    pub discarded: usize,
    pub injected: usize,
}

/// The tasks made from each item of the project's inbox, by the item's number: its tasks, the archived too, whose
/// `from` names the item, each by its key (its ID without one), in the store's order.
pub(crate) fn made_from(project: &Project) -> Result<BTreeMap<u64, Vec<TaskHandle>>> {
    let store = project.collection_store(TASKS)?;
    let record = store.record()?;
    let mut made: BTreeMap<u64, Vec<TaskHandle>> = BTreeMap::new();
    for task in store
        .list_tasks()?
        .into_iter()
        .chain(store.list_archived()?)
    {
        let handle = task_key_of(record, task)
            .map(TaskHandle::Key)
            .or_else(|| task.id().cloned().map(TaskHandle::Id));
        let Some(handle) = handle else { continue };
        for source in task.sources() {
            if let Source::Item(item) = source {
                made.entry(item.number()).or_default().push(handle.clone());
            }
        }
    }
    Ok(made)
}

/// The item `task` of the inbox is, with the tasks made from it.
fn item_of(task: &Task, made: &BTreeMap<u64, Vec<TaskHandle>>) -> InboxItem {
    let tasks = task.number().and_then(|n| made.get(&n)).cloned();
    InboxItem::of_task(task, tasks.unwrap_or_default())
}

/// The items `store` (an inbox collection's) holds, or its archive, without the tasks made from them: what a count,
/// or another project's inbox, reads.
fn inbox_items(store: &dyn Store, archived: bool) -> Result<Vec<InboxItem>> {
    let tasks = if archived {
        store.list_archived()?
    } else {
        store.list_tasks()?
    };
    Ok(tasks
        .into_iter()
        .map(|t| InboxItem::of_task(t, Vec::new()))
        .collect())
}

/// The project's items, or its archive's, each with the tasks made from it: those `search` finds, with one.
fn items(project: &Project, archived: bool, search: Option<&SearchText>) -> Result<Vec<InboxItem>> {
    let store = project.collection_store(INBOX)?;
    let made = made_from(project)?;
    let tasks = if archived {
        store.list_archived()?
    } else {
        store.list_tasks()?
    };
    let found = crate::query::SearchFilter::of(store, search, archived)?;
    Ok(tasks
        .into_iter()
        .filter(|t| found.keeps(t))
        .map(|t| item_of(t, &made))
        .collect())
}

/// Every item of the project's inbox, then of its archive, each with the tasks made from it: what its timeline reads
/// (ATM-815).
///
/// # Errors
/// When the inbox or the task data can't be read.
pub fn every_item(project: &Project) -> Result<Vec<InboxItem>> {
    let mut every = items(project, false, None)?;
    every.extend(items(project, true, None)?);
    Ok(every)
}

/// What each task an injected item became is now (ATM-773), beside its `tasks`: in the same order, each `{key, found}`
/// and, found, its `name`, `status`, `kind` and `archived` (an archived task is done, unless skipped), read from the
/// project's store, the archive too, with its `sprint` when it is in one (ATM-798). An item's tasks are those of this
/// project whose `from` names it, so each is found. None for an item with no tasks.
fn task_states(project: &Project, item: &InboxItem) -> Result<Option<Vec<TaskState>>> {
    let keys: Vec<&TaskHandle> = item.tasks().collect();
    if keys.is_empty() {
        return Ok(None);
    }
    let store = project.collection_store(TASKS)?;
    let vocabulary = store.vocabulary()?;
    let working = store.list_tasks()?;
    let archive = store.list_archived()?;
    let refs_of = |task: &Task| {
        [
            project.task_key(task),
            task.id().map(ToString::to_string).unwrap_or_default(),
        ]
    };
    let states: Vec<TaskState> = keys
        .iter()
        .map(|key| {
            let named = |task: &&&Task| refs_of(task).iter().any(|n| key.is_named(n));
            let own = working
                .iter()
                .find(named)
                .map(|t| (*t, false))
                .or_else(|| archive.iter().find(named).map(|t| (*t, true)));
            let Some((task, archived)) = own else {
                return TaskState::missing(key);
            };
            let kind = match (archived, task.kind(vocabulary)) {
                (true, Some(Kind::Skipped)) => Some(Kind::Skipped),
                (true, _) => Some(Kind::Done),
                (false, kind) => kind,
            };
            TaskState::Own {
                key: (*key).clone(),
                found: true,
                name: task.name().unwrap_or_default().to_string(),
                status: task.status().cloned(),
                kind,
                archived,
                // Its sprint, when it is in one: the inbox page tells planned work from work not planned yet
                // (ATM-798)
                sprint: task.sprint().cloned(),
            }
        })
        .collect();
    Ok(Some(states))
}

/// What the inbox's item `task` became (§4.2, read from the other end): each task `made` names for it, as it is now;
/// none for an item no task's `from` names. What its task view derives, for the Inbox page's cards and details.
///
/// # Errors
/// When the task data can't be read.
pub(crate) fn made_into(
    project: &Project,
    task: &Task,
    made: &BTreeMap<u64, Vec<TaskHandle>>,
) -> Result<Option<Vec<TaskState>>> {
    task_states(project, &item_of(task, made))
}

/// An item as the project lists and shows it: named with `key`, with what its tasks are now and where its thread
/// stands.
fn shown(project: &Project, key: Option<&ProjectKey>, item: &InboxItem) -> Result<ShownItem> {
    Ok(ShownItem {
        item: item.clone(),
        project_key: key.cloned(),
        task_states: task_states(project, item)?,
    })
}

/// The project's inbox (or its archive, `archived`) as `which` lists it, each injected item with what its tasks are
/// now (`task_states`, ATM-773).
///
/// # Errors
/// When the inbox or the task data can't be read.
pub fn list(project: &Project, which: Listing, archived: bool) -> Result<InboxPage> {
    page(project, which, archived, None)
}

/// [`list`] of only the items whose name or description match `text` (ATM-1166), the counts theirs: `atm inbox list
/// --search`.
///
/// # Errors
/// When the inbox or the task data can't be read or searched.
pub fn search(
    project: &Project,
    which: Listing,
    archived: bool,
    text: &SearchText,
) -> Result<InboxPage> {
    page(project, which, archived, Some(text))
}

/// The inbox's page, of the items `search` finds when it is given.
fn page(
    project: &Project,
    which: Listing,
    archived: bool,
    search: Option<&SearchText>,
) -> Result<InboxPage> {
    let mut all = items(project, archived, search)?;
    all.sort_by_key(|i| std::cmp::Reverse(i.number()));
    let count = |state| all.iter().filter(|i| i.state() == state).count();
    let (created, discarded, injected) = (
        count(InboxState::Created),
        count(InboxState::Discarded),
        count(InboxState::Injected),
    );
    let key = key_of(project)?;
    let items = all
        .iter()
        .filter(|i| match which {
            Listing::All => true,
            Listing::Open => i.state() == InboxState::Created,
            Listing::In(state) => i.state() == state,
        })
        .map(|i| shown(project, key.as_ref(), i))
        .collect::<Result<_>>()?;
    Ok(InboxPage {
        items,
        created,
        discarded,
        injected,
    })
}

/// The items of `listed` that `who` added from the project named `from` (ATM-773: `atm inbox list --project …
/// --mine`, an agent finding the notes it left in another project's inbox), or, with no `from`, the project's own items
/// `who` added. The counts stay the whole inbox's.
#[must_use]
pub fn added_by(mut listed: InboxPage, who: &Actor, from: Option<&ProjectReference>) -> InboxPage {
    listed.items.retain(|i| {
        i.item.created_by() == Some(who)
            && match (i.item.from_project(), from) {
                (Some(came), Some(asked)) => came == asked,
                (came, asked) => came.is_none() && asked.is_none(),
            }
    });
    listed
}

/// The item `id` names (`ATM-IN-3` or `IN-3`, any case), in the inbox or else its archive; injected, with what its
/// tasks are now (`task_states`, ATM-773).
///
/// # Errors
/// `Invalid` for no item ID or another project's; `NotFound` for no such item; an inbox or task data that can't be
/// read.
pub fn show(project: &Project, id: &ItemReference) -> Result<ShownItem> {
    let (number, name) = parsed(project, id)?;
    let key = key_of(project)?;
    for archived in [false, true] {
        if let Some(item) = items(project, archived, None)?
            .iter()
            .find(|i| i.number() == number)
        {
            return shown(project, key.as_ref(), item);
        }
    }
    Err(no_item(&name))
}

/// The project's key, when it has one: its items are named with it (ATM-831)
///
/// # Errors
/// Task data that can't be read.
pub fn key_of(project: &Project) -> Result<Option<ProjectKey>> {
    Ok(project.collection_store(TASKS)?.record()?.key().cloned())
}

/// An item given out by `project`, with its name
fn named(project: &Project, item: InboxItem) -> Result<ChangedItem> {
    Ok(ChangedItem {
        item,
        project_key: key_of(project)?,
    })
}

/// The inbox item `reference` names (`ATM-IN-3` or `IN-3`, any case): how a front end reads one given to it.
///
/// # Errors
/// `Invalid`, `"<reference>" is no inbox item (KEY-IN-<n>, or IN-<n>)`, for anything else.
pub fn item_reference(reference: &str) -> Result<ItemReference> {
    ItemReference::parse(reference).ok_or_else(|| {
        Error::Invalid(format!(
            "{reference:?} is no inbox item (KEY-IN-<n>, or IN-<n>)"
        ))
    })
}

/// The item `id` names in `project` and its name; another project's key is refused, naming that project
fn parsed(project: &Project, id: &ItemReference) -> Result<(u64, String)> {
    let ItemReference { key, number } = id;
    let own = key_of(project)?;
    if let Some(key) = key
        && !own.as_ref().is_some_and(|o| o.is_named(key.as_str()))
    {
        return Err(Error::Invalid(format!(
            "{} is an item of {key}'s inbox, not {}'s",
            item_key(Some(key), *number),
            own.as_ref().map_or("this project", ProjectKey::as_str)
        )));
    }
    Ok((*number, item_key(own.as_ref(), *number)))
}

fn no_item(name: &str) -> Error {
    Error::NotFound(format!("no inbox item {name}"))
}

/// Who is acting, refused if it is an agent, for the moves that are a person's
fn person(project: &Project, doing: &str) -> Result<Actor> {
    let actor = project.review_actor();
    if actor.is_agent() {
        return Err(Error::Refused(format!(
            "only a person {doing} (the inbox is the user's input; {actor} is an agent)"
        )));
    }
    Ok(actor)
}

fn actor(project: &Project) -> Actor {
    project.review_actor()
}

/// The status of the inbox's collection an item in `state` has.
fn status(state: InboxState) -> Result<StatusId> {
    StatusId::parse(state.as_str())
}

/// Refused unless `item` (named `name`) is in one of the states `from`, for what is being `doing`.
fn in_state(item: &InboxItem, name: &str, from: &[InboxState], doing: &str) -> Result<()> {
    let state = item.state();
    if from.contains(&state) {
        return Ok(());
    }
    Err(Error::Refused(format!(
        "{name} is {}: only a {} item can be {doing}",
        state.as_str(),
        from.iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(" or "),
    )))
}

/// `change` made on the inbox's task numbered `number` (named `name`), when its item is in one of the states `from`
/// (else refused, as `doing` says), in one change of the inbox. `change` is given the task, its item as it was, and
/// the inbox's vocabulary. The item the task is then, with the tasks made from it, and what `change` gave.
fn change_item<T>(
    project: &mut Project,
    (number, name): (u64, &str),
    (from, doing): (&[InboxState], &str),
    mut change: impl FnMut(&mut Task, &InboxItem, &Vocabulary) -> Result<T>,
) -> Result<(InboxItem, T)> {
    let made = made_from(project)?;
    project.working_on(INBOX, |inbox| {
        inbox.change(|work| {
            let vocabulary = Vocabulary::of_record(&work.record)?;
            let task = work
                .tasks()
                .iter_mut()
                .find(|t| t.number() == Some(number))
                .ok_or_else(|| no_item(name))?;
            let before = item_of(task, &made);
            in_state(&before, name, from, doing)?;
            let given = change(task, &before, &vocabulary)?;
            Ok((item_of(task, &made), given))
        })
    })
}

/// How another project names `project` in an item it gets from it (`from_project`): its key, else its `meta.id`.
///
/// # Errors
/// `Invalid` for a project with neither; task data that can't be read.
pub fn project_name(project: &Project) -> Result<ProjectReference> {
    let record = project.collection_store(TASKS)?.record()?;
    record
        .key()
        .cloned()
        .map(ProjectReference::Key)
        .or_else(|| record.project_id().cloned().map(ProjectReference::Uid))
        .ok_or_else(|| Error::Invalid("this project has no key or ID to name it by".into()))
}

/// Add an item with `text` to the inbox, as the one acting. `from`: the project it comes from (its key, else its
/// ID), when it comes from another project's agent or person (ATM-772); none for the project's own.
///
/// To its own project's inbox only a person adds (the inbox is the user's input there); from another project, an agent
/// may too: a finding for this project's user to triage, recorded as `from_project`.
///
/// # Errors
/// `Refused` for an agent adding to its own project's inbox; `Invalid` text; the store's.
pub fn add(
    project: &mut Project,
    text: &str,
    from: Option<&ProjectReference>,
) -> Result<ChangedItem> {
    let by = match from {
        None => person(project, "adds to its project's inbox")?,
        Some(_) => actor(project),
    };
    let text = checked_text(text)?;
    let key = key_of(project)?;
    let now = project.now();
    let created = status(InboxState::Created)?;
    let task = project.working_on(INBOX, |inbox| {
        inbox.change(|work| {
            // Past every item ever numbered, the archived ones too: a number is never given twice
            let archive: Vec<Task> = work.archive()?.tasks().to_vec();
            let number = next_task_number(&work.record, &archive)?;
            let mut task = Task::draft(name_of(&text));
            task.set_id(&TaskId::new_uuid());
            task.set_number(number);
            task.set_description(&text);
            task.set_status(&created);
            task.mark_created(now, Some(&by));
            if let Some(from) = from {
                task.record_from_project(from);
            }
            work.record.set_next_number(number + 1);
            work.tasks().push(task.clone());
            Ok(task)
        })
    })?;
    Ok(ChangedItem {
        item: InboxItem::of_task(&task, Vec::new()),
        project_key: key,
    })
}

/// Change an open item's text, as the person acting: its name follows, while it is the text's first line.
///
/// # Errors
/// `Refused` for an agent or an item no longer open; `Invalid` text or ID; `NotFound`; the store's.
pub fn edit(project: &mut Project, id: &ItemReference, text: &str) -> Result<ChangedItem> {
    let (number, name) = parsed(project, id)?;
    let by = person(project, "edits an inbox item")?;
    let text = checked_text(text)?;
    let now = project.now();
    let open = [InboxState::Created];
    let (item, ()) = change_item(project, (number, &name), (&open, "edited"), |task, _, _| {
        let was = name_of(task.description().unwrap_or_default()).to_string();
        if task.name() == Some(was.as_str()) {
            task.set_name(name_of(&text));
        }
        task.set_description(&text);
        task.touch(Some(&by), now);
        Ok(())
    })?;
    named(project, item)
}

/// Discard an open item, saying why: its task skipped, the reason an outcome note.
///
/// # Errors
/// `Refused` for an item no longer open; `Invalid` reason or ID; `NotFound`; the store's.
pub fn discard(project: &mut Project, id: &ItemReference, reason: &str) -> Result<ChangedItem> {
    let (number, name) = parsed(project, id)?;
    let reason = NoteText::try_from(checked_reason(reason)?.as_str())?;
    let by = actor(project);
    let now = project.now();
    let discarded = status(InboxState::Discarded)?;
    let open = [InboxState::Created];
    let (item, ()) = change_item(
        project,
        (number, &name),
        (&open, "discarded"),
        |task, _, _| {
            task.skip(now, None, None);
            task.set_status(&discarded);
            task.add_note(NoteKind::Outcome, &reason, Some(&by), now);
            task.touch(Some(&by), now);
            Ok(())
        },
    )?;
    named(project, item)
}

/// Bring a discarded item back to open, as the person acting: its reason and decision go (its task keeps the note).
///
/// # Errors
/// `Refused` for an agent or an item that isn't discarded; `Invalid` ID; `NotFound`; the store's.
pub fn restore(project: &mut Project, id: &ItemReference) -> Result<ChangedItem> {
    let (number, name) = parsed(project, id)?;
    let by = person(project, "restores an inbox item")?;
    let now = project.now();
    let discarded = [InboxState::Discarded];
    let (item, ()) = change_item(
        project,
        (number, &name),
        (&discarded, "restored"),
        |task, _, vocabulary| {
            task.back_to_todo(vocabulary, Some(&by), now, false);
            Ok(())
        },
    )?;
    named(project, item)
}

/// `reply` written on `task` as a comment of its conversation, `c3` the reply `r3` ([`InboxItem::of_task`]): a note a
/// discussion, a question a thread ticked *Issue*, an answer a reply in its question's thread that unticks it.
fn add_reply(task: &mut Task, reply: &NewReply) -> Result<InboxReply> {
    let comment = task.add_comment(NewComment {
        text: CommentText::try_from(reply.body)?,
        issue: issue_of(reply.kind),
        reply_to: reply.answers.map(|q| CommentId::numbered(q.number())),
        by: Some(reply.by),
        at: reply.at,
        from_project: reply.from_project.cloned(),
    })?;
    Ok(InboxReply {
        id: ReplyId::numbered(comment.number()),
        kind: reply.kind,
        by: reply.by.clone(),
        at: reply.at,
        body: reply.body.to_string(),
        answers: reply.answers.cloned(),
        from_project: reply.from_project.cloned(),
    })
}

/// A reply on item `id` (docs/inbox-replies-design.md §2–§3, ATM-810): a note, a question, or an answer to question
/// `answers`, as the one acting. `from`: the project the one acting is in, when it answers from the project the item
/// came from (`--project`, ATM-772's way back); none for this project's own. The reply, as the item shows it.
///
/// - A note: anyone of the project, in any state. A question: anyone of the project, while the item is open.
/// - An answer: to a question the item has; by its requester (`created_by`), any person of the project, or, from the
///   project the item came from (`from_project`), anyone there. Another project only answers.
/// - At most [`MAX_REPLIES`] an item; never edited or removed (a wrong one is corrected by another note).
///
/// # Errors
/// `Invalid` for an empty or too long body, an answer without its question or another kind with one, no item ID;
/// `Refused` for who or when §3 doesn't allow, a full thread; `NotFound` for no such item or question; the store's.
pub fn reply(
    project: &mut Project,
    id: &ItemReference,
    kind: ReplyKind,
    answers: Option<&ReplyId>,
    body: &str,
    from: Option<&ProjectReference>,
) -> Result<InboxReply> {
    let (number, name) = parsed(project, id)?;
    let body = checked_body(body)?;
    match (kind, answers) {
        (ReplyKind::Answer, None) => {
            return Err(Error::Invalid(
                "an answer names the question it answers (--answer r<n>)".into(),
            ));
        }
        (ReplyKind::Note | ReplyKind::Question, Some(_)) => {
            return Err(Error::Invalid(format!(
                "a {} answers no question",
                kind.as_str()
            )));
        }
        _ => {}
    }
    if from.is_some() && kind != ReplyKind::Answer {
        return Err(Error::Refused(format!(
            "from another project a reply only answers a question (a {} is this project's)",
            kind.as_str()
        )));
    }
    let by = actor(project);
    let agent = project.by_agent();
    let states: &[InboxState] = if kind == ReplyKind::Question {
        &[InboxState::Created]
    } else {
        &[
            InboxState::Created,
            InboxState::Discarded,
            InboxState::Injected,
        ]
    };
    let doing = if kind == ReplyKind::Question {
        "asked a question"
    } else {
        "replied to"
    };
    let now = project.now();
    let (_, added) = change_item(
        project,
        (number, &name),
        (states, doing),
        |task, item, _| {
            if let Some(question) = answers {
                may_answer(
                    item,
                    question,
                    &Answerer {
                        by: &by,
                        agent,
                        from,
                        name: &name,
                    },
                )?;
            }
            if item.reply_count() >= MAX_REPLIES {
                return Err(Error::Refused(format!(
                    "{name} has {MAX_REPLIES} replies, as many as an item takes"
                )));
            }
            let added = add_reply(
                task,
                &NewReply {
                    kind,
                    by: &by,
                    at: now,
                    body: &body,
                    answers,
                    from_project: from,
                },
            )?;
            task.touch(Some(&by), now);
            Ok(added)
        },
    )?;
    Ok(added)
}

/// Who answers a question: who, whether an agent, and from which project (none: this one); and the item's name
struct Answerer<'a> {
    by: &'a Actor,
    agent: bool,
    from: Option<&'a ProjectReference>,
    name: &'a str,
}

/// Whether `who` may answer question `question` of `item` (docs/inbox-replies-design.md §3): the question exists;
/// here, the requester or a person answers; from the project the item came from, anyone there.
fn may_answer(item: &InboxItem, question: &ReplyId, who: &Answerer) -> Result<()> {
    let id = who.name;
    if !item.asks(question) {
        return Err(Error::NotFound(format!("{id} has no question {question}")));
    }
    let requester = item.created_by() == Some(who.by);
    let came_from = item.from_project();
    match who.from {
        // From the project the item came from: anyone there (as anyone there may add to it)
        Some(name) if came_from.is_some_and(|c| c.is(name)) => Ok(()),
        Some(name) => Err(Error::Refused(format!(
            "{id} didn't come from {name}: only its requester's project answers from there"
        ))),
        // Here: the requester, or a person
        None if requester || !who.agent => Ok(()),
        None => Err(Error::Refused(format!(
            "only {id}'s requester or a person of the project answers its questions ({} is an agent)",
            who.by
        ))),
    }
}

/// Record that an open item became `tasks` (at least one, each a working task of this project): each task's `from`
/// naming the item, then the item injected. Final. With `note`, the decision written in its thread too (`--note`,
/// docs/inbox-replies-design.md §3: the triage skill's), in the item's change.
///
/// # Errors
/// `Invalid` with no task, or a note that is empty or too long; `NotFound` for a task that isn't a working one;
/// `Refused` for an item no longer open or a full thread; the store's.
pub fn inject(
    project: &mut Project,
    id: &ItemReference,
    tasks: &[TaskId],
    note: Option<&str>,
) -> Result<ChangedItem> {
    let note = note.map(checked_body).transpose()?;
    let (number, name) = parsed(project, id)?;
    if tasks.is_empty() {
        return Err(Error::Invalid(format!(
            "an injection names the tasks {name} became (--task, at least one)"
        )));
    }
    let mut ids: Vec<TaskId> = Vec::new();
    {
        let store = project.collection_store(TASKS)?;
        for task in tasks {
            if store.get_task(task)?.is_none() {
                let archived = store.get_archived_task(task)?.is_some();
                return Err(crate::lookup::no_task(task, archived));
            }
            if !ids.contains(task) {
                ids.push(task.clone());
            }
        }
    }
    let open = [InboxState::Created];
    // The item first: a refusal (not open, a full thread) changes no task
    let item = items(project, false, None)?
        .into_iter()
        .find(|i| i.number() == number)
        .ok_or_else(|| no_item(&name))?;
    in_state(&item, &name, &open, "injected")?;
    let full = |item: &InboxItem| {
        if note.is_some() && item.reply_count() >= MAX_REPLIES {
            return Err(Error::Refused(format!(
                "{name} has {MAX_REPLIES} replies, as many as an item takes: inject it without --note"
            )));
        }
        Ok(())
    };
    full(&item)?;
    let by = actor(project);
    // A task's `from` keeps the item's ID in its project (`IN-3`), as the file does
    let source = Source::Item(ItemId::numbered(number));
    project.working_on(TASKS, |own| {
        own.change(|work| {
            for task in work.tasks().iter_mut() {
                if task.id().is_some_and(|t| ids.contains(t)) {
                    task.record_source(&source);
                }
            }
            Ok(())
        })
    })?;
    let now = project.now();
    let injected = status(InboxState::Injected)?;
    let (item, ()) = change_item(
        project,
        (number, &name),
        (&open, "injected"),
        |task, item, _| {
            full(item)?;
            if let Some(note) = &note {
                add_reply(
                    task,
                    &NewReply {
                        kind: ReplyKind::Note,
                        by: &by,
                        at: now,
                        body: note,
                        answers: None,
                        from_project: None,
                    },
                )?;
            }
            task.complete(now, Some(&by), None);
            task.set_status(&injected);
            task.touch(Some(&by), now);
            Ok(())
        },
    )?;
    named(project, item)
}

/// Move the decided items (discarded or injected) decided more than `keep_days` ago (the project's
/// `meta.archive.keep_days` without it, as `atm db archive` keeps finished tasks) into the inbox's archive; open items
/// stay. The IDs moved.
///
/// # Errors
/// The store's.
pub fn archive(project: &mut Project, keep_days: Option<f64>) -> Result<Vec<ItemId>> {
    let keep_days = match keep_days {
        Some(days) => days,
        None => archive_settings(project.collection_store(TASKS)?.record()?).keep_days,
    };
    let request = ArchiveRequest {
        keep_days: Some(keep_days),
        ..ArchiveRequest::default()
    };
    project.working_on(INBOX, |inbox| {
        let moved = archive_finished(inbox, &request)?.moved;
        Ok(inbox
            .store()
            .list_archived()?
            .into_iter()
            .filter(|t| moved.iter().flatten().any(|id| t.id() == Some(id)))
            .filter_map(Task::number)
            .map(ItemId::numbered)
            .collect())
    })
}

/// Bring archived items back into the inbox, as they were. The IDs brought back.
///
/// # Errors
/// `Invalid` for no item ID; `NotFound` for one the archive doesn't hold; the store's.
pub fn unarchive(project: &mut Project, ids: &[ItemReference]) -> Result<Vec<ItemId>> {
    let asked: Vec<(u64, String)> = ids
        .iter()
        .map(|id| parsed(project, id))
        .collect::<Result<_>>()?;
    project.working_on(INBOX, |inbox| {
        let archived = inbox.store().list_archived()?;
        let mut tasks: Vec<TaskId> = Vec::new();
        let mut names: Vec<ItemId> = Vec::new();
        for (number, name) in &asked {
            let found = archived
                .iter()
                .find(|t| t.number() == Some(*number))
                .and_then(|t| t.id());
            let Some(task) = found else {
                return Err(Error::NotFound(format!("no archived inbox item {name}")));
            };
            if !tasks.contains(task) {
                tasks.push(task.clone());
                names.push(ItemId::numbered(*number));
            }
        }
        unarchive_tasks(inbox, &tasks)?;
        Ok(names)
    })
}

/// `POST …/tasks` (ATM-1182): a task added from the page, of `collection`, its text. The page adds the inbox's items
/// only: a task of the tasks is added by `atm task add`.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq, specta::Type)]
#[serde(deny_unknown_fields)]
pub struct NewTask {
    pub collection: Collection,
    pub text: String,
}

/// The task `new` asks for added from the page, as the one acting: an inbox item, by [`add`]'s rules (a person adds to
/// their own project's inbox).
///
/// # Errors
/// `Invalid` for the tasks' collection; what [`add`] refuses.
pub fn add_from_page(project: &mut Project, new: &NewTask) -> Result<ChangedItem> {
    match new.collection {
        Collection::Inbox => add(project, &new.text, None),
        Collection::Tasks => Err(Error::Invalid(
            "only an inbox item is added here: a task is added with atm task add".into(),
        )),
    }
}

/// `PUT …/tasks/<key>/status` (ATM-1182): an inbox item's status moved from the page: `discarded`, with why, or
/// `created` again. Injected isn't one: an agent records it, with the tasks it made (docs/inbox-design.md §7).
#[derive(Debug, Clone, Deserialize, PartialEq, Eq, specta::Type)]
#[serde(deny_unknown_fields)]
pub struct StatusMove {
    pub status: InboxState,
    #[serde(default)]
    #[specta(optional)]
    pub reason: Option<String>,
}

/// Item `key`'s status moved as `move_to` asks, as the one acting: discarded with its reason ([`discard`]), or
/// restored with none ([`restore`]: a person restores).
///
/// # Errors
/// `Invalid` for a key that names no inbox item, a discard without a reason, a restore with one, or `injected`; what
/// [`discard`] and [`restore`] refuse.
pub fn move_status(project: &mut Project, key: &str, move_to: &StatusMove) -> Result<ChangedItem> {
    let id = item_reference(key)?;
    match (move_to.status, move_to.reason.as_deref()) {
        (InboxState::Discarded, Some(reason)) => discard(project, &id, reason),
        (InboxState::Discarded, None) => Err(Error::Invalid("a discard says why (reason)".into())),
        (InboxState::Created, None) => restore(project, &id),
        (InboxState::Created, Some(_)) => Err(Error::Invalid("a restore takes no reason".into())),
        (InboxState::Injected, _) => Err(Error::Invalid(
            "an item is injected by the triage skill (atm inbox inject), with the tasks it made"
                .into(),
        )),
    }
}

/// The question an answer names, as given (`--answer`, a reply's `answers`): trimmed, none when empty.
///
/// # Errors
/// `Invalid` for a text that can't be a reply's ID.
pub fn answered_question(given: Option<&str>) -> Result<Option<ReplyId>> {
    given
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ReplyId::parse)
        .transpose()
}

/// The listing a `state` names (`created`, the open ones, when none; `discarded`, `injected`, `all`).
///
/// # Errors
/// `Invalid` for a state that isn't one.
pub fn listing_of(state: Option<&str>) -> Result<Listing> {
    match state {
        None | Some("created") => Ok(Listing::Open),
        Some("all") => Ok(Listing::All),
        Some(other) => InboxState::parse(other)
            .map(Listing::In)
            .ok_or_else(|| Error::Invalid(format!("no inbox state {other:?}"))),
    }
}

/// How many of the project's own open items (no `from_project`) have a question waiting on their requester, a person
/// here (ATM-810): the status line's *1 question waiting on you*.
///
/// # Errors
/// When the inbox can't be read.
pub fn questions_waiting(project: &Project) -> Result<usize> {
    Ok(inbox_items(project.collection_store(INBOX)?, false)?
        .iter()
        .filter(|i| i.from_project().is_none() && i.waits_on_requester())
        .count())
}

/// The items of `project`'s inbox, read as another project reads them: none when it can't be read.
fn items_elsewhere(project: &Project) -> Option<Vec<InboxItem>> {
    inbox_items(project.collection_store(INBOX).ok()?, false).ok()
}

/// The other registered projects whose inbox has a question about an item this project left there (ATM-810,
/// docs/inbox-replies-design.md §4): each one's name and how many such items wait, those with any. A project that
/// can't be read is left out.
///
/// # Errors
/// When this project has no name to be known by elsewhere.
pub fn asked_elsewhere(project: &Project) -> Result<Vec<(ProjectReference, usize)>> {
    let name = project_name(project)?;
    Ok(crate::foreign::other_projects(project)
        .iter()
        .filter_map(|other| {
            let waiting = items_elsewhere(other)?
                .iter()
                .filter(|i| asked_of_requester(i, &name))
                .count();
            // One with no key or ID to name it by isn't counted: it can't be named to answer there
            (waiting > 0).then(|| Some((project_name(other).ok()?, waiting)))?
        })
        .collect())
}

/// Whether `item` is one the project named `name` left there, with a question waiting on it
fn asked_of_requester(item: &InboxItem, name: &ProjectReference) -> bool {
    item.from_project().is_some_and(|f| f.is(name)) && item.waits_on_requester()
}

/// An item this project left in another's inbox, with a question waiting on it (ATM-814, the requester's *Asked of
/// you*).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct AskedItem {
    /// The ID of the project whose inbox it is in.
    pub project: ProjectUid,
    /// What that project is called: its key, else its ID.
    pub project_name: ProjectReference,
    /// The item, with its thread and its name there (ATM-831); what its tasks are isn't read.
    pub item: ShownItem,
}

/// *Asked of you*: `GET …/inbox/asked`'s and the `inbox_asked` command's answer.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct AskedList {
    pub asked: Vec<AskedItem>,
}

/// An inbox item added or moved from the page: the routes' and the commands' answer.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct ItemAnswer {
    pub item: ChangedItem,
}

/// The items of another project's inbox (`there`: its ID and name, and its key) that the project named `name` left,
/// with a question waiting on it, oldest first as the inbox lists them.
#[must_use]
pub fn asked_in(
    name: &ProjectReference,
    there: (&ProjectUid, &ProjectReference),
    there_key: Option<&ProjectKey>,
    items: &[InboxItem],
) -> Vec<AskedItem> {
    items
        .iter()
        .filter(|i| asked_of_requester(i, name))
        .map(|i| AskedItem {
            project: there.0.clone(),
            project_name: there.1.clone(),
            item: ShownItem {
                item: i.clone(),
                project_key: there_key.cloned(),
                task_states: None,
            },
        })
        .collect()
}

/// *Asked of you* (docs/inbox-replies-design.md §4, ATM-814): across the user's registered projects, the open items
/// this project left there (`from_project`) with a question waiting on it, each with the project it is in. Read only,
/// as `asked_elsewhere` counts them; a project that can't be read is left out.
///
/// # Errors
/// When this project has no name to be known by elsewhere.
pub fn asked_of(project: &Project) -> Result<Vec<AskedItem>> {
    let name = project_name(project)?;
    Ok(crate::foreign::other_projects(project)
        .iter()
        .flat_map(|other| {
            // One without an ID isn't listed: an answer there names the project by it
            let id = other
                .collection_store(TASKS)
                .and_then(|s| s.record().map(|r| r.project_id().cloned()))
                .ok()
                .flatten();
            let Some(id) = id else {
                return Vec::new();
            };
            let shown = project_name(other).unwrap_or_else(|_| ProjectReference::Uid(id.clone()));
            let key = key_of(other).ok().flatten();
            // An inbox that can't be read asks nothing
            items_elsewhere(other)
                .map(|items| asked_in(&name, (&id, &shown), key.as_ref(), &items))
                .unwrap_or_default()
        })
        .collect())
}

/// How many items wait in the inbox (created): the status line's and the dashboard's badge.
///
/// # Errors
/// When the inbox can't be read.
pub fn open_count(project: &Project) -> Result<usize> {
    Ok(inbox_items(project.collection_store(INBOX)?, false)?
        .iter()
        .filter(|i| i.state() == InboxState::Created)
        .count())
}

#[cfg(test)]
mod tests;
