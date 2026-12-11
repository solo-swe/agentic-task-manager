//! The inbox's rules (docs/inbox-design.md §3–§4, ATM-759): a project's raw input, `IN-<n>` items, each created by a
//! person, then discarded with a reason or injected into the tasks made from it. Who may move an item, from which
//! state, and what each move records; the front ends (`atm inbox`, the REST routes, the app's commands) only ask.
//!
//! | Move | Who | From |
//! |---|---|---|
//! | add | a person; from another project, an agent too (ATM-772: recorded as `from_project`) | — |
//! | edit | a person | created |
//! | discard (a reason) | anyone (an agent on the user's word: the triage skill) | created |
//! | inject (tasks that exist) | anyone | created; final |
//! | restore | a person | discarded |
//!
//! Replies (docs/inbox-replies-design.md §3, ATM-810), a thread under each item, kept through every state:
//!
//! | Reply | Who | While |
//! |---|---|---|
//! | note | anyone of the project (the triage skill: its proposals and decisions) | any state |
//! | question | anyone of the project | created |
//! | answer (to a question) | the requester (`created_by`); any person of the project; from the project the item came from (`from_project`), anyone there | any state |
//!
//! Each move runs in one change of the store, under its lock: an injection records the item's tasks and each task's
//! `from` together.

use atm_common::Task;
use atm_common::archive::recent_since;
use atm_common::inbox::{
    ChangedItem, Inbox, InboxItem, InboxReply, InboxState, ItemReference, MAX_REPLIES, NewReply,
    ReplyKind, ShownItem, TaskState, checked_body, checked_reason, checked_text, item_id, item_key,
};
use atm_common::vocabulary::Kind;
use atm_common::{
    Actor, Error, ItemId, ProjectKey, ProjectReference, ProjectUid, ReplyId, Result, TaskId,
};
use atm_db::working::ChangeData;
use serde::{Deserialize, Serialize};

use crate::project::Project;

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

/// What each task an injected item became is now (ATM-773), beside its `tasks` (kept as their keys): in the same
/// order, each `{key, found}` and, found, its `name`, `status`, `kind` and `archived` (an archived task is done,
/// unless skipped). A task of this project is read from its store, the archive too, with its `sprint` when it is in
/// one (ATM-798); a key of another registered project's task as ADR-007 §7 reads one (`foreign`), with its `project`
/// and no sprint (only those fields are read from another project). None for an item with no tasks.
fn task_states(project: &Project, item: &InboxItem) -> Result<Option<Vec<TaskState>>> {
    let keys: Vec<&str> = item.tasks().collect();
    if keys.is_empty() {
        return Ok(None);
    }
    let store = project.store();
    let vocabulary = store.vocabulary()?;
    let working = store.list_tasks()?;
    let archive = store.list_archived()?;
    let refs_of = |task: &Task| {
        [
            project.task_key(task),
            task.id().map(ToString::to_string).unwrap_or_default(),
        ]
    };
    let mut lookup = crate::foreign::Lookup::of(project);
    let states: Vec<TaskState> = keys
        .iter()
        .map(|key| {
            let named = |task: &&&Task| refs_of(task).iter().any(|n| n.eq_ignore_ascii_case(key));
            let own = working
                .iter()
                .find(named)
                .map(|t| (*t, false))
                .or_else(|| archive.iter().find(named).map(|t| (*t, true)));
            if let Some((task, archived)) = own {
                let kind = match (archived, task.kind(vocabulary)) {
                    (true, Some(Kind::Skipped)) => Some(Kind::Skipped),
                    (true, _) => Some(Kind::Done),
                    (false, kind) => kind,
                };
                return TaskState::Own {
                    key: (*key).to_string(),
                    found: true,
                    name: task.name().unwrap_or_default().to_string(),
                    status: task.status().map(ToString::to_string),
                    kind: kind.map(|k| k.as_str().to_string()),
                    archived,
                    // Its sprint, when it is in one: the inbox page tells planned work from work not planned yet
                    // (ATM-798)
                    sprint: task.sprint().map(ToString::to_string),
                };
            }
            // Another registered project's task, by its key
            let Ok(Some(reference)) = crate::foreign::resolve_in_other_project(project, key) else {
                return TaskState::missing(key);
            };
            let view = lookup.view(&reference);
            let Some((registration, facts)) = view.found() else {
                return TaskState::missing(key);
            };
            TaskState::Elsewhere {
                key: (*key).to_string(),
                found: true,
                project: registration.name.clone(),
                name: Some(facts.name.clone()),
                status: facts.status.as_ref().map(ToString::to_string),
                kind: facts.kind.map(|k| k.as_str().to_string()),
                archived: facts.archived,
            }
        })
        .collect();
    Ok(Some(states))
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
    let inbox = project.store().inbox(archived)?;
    let mut all: Vec<&InboxItem> = inbox.items().iter().collect();
    all.sort_by_key(|i| std::cmp::Reverse(i.number()));
    let count = |state| all.iter().filter(|i| i.state() == state).count();
    let (created, discarded, injected) = (
        count(InboxState::Created),
        count(InboxState::Discarded),
        count(InboxState::Injected),
    );
    let key = key_of(project)?;
    let items = all
        .into_iter()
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
    let (who, from) = (who.to_string(), from.map(ProjectReference::as_str));
    listed
        .items
        .retain(|i| i.item.created_by() == Some(who.as_str()) && i.item.from_project() == from);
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
        let inbox = project.store().inbox(archived)?;
        if let Some(item) = inbox.items().iter().find(|i| i.number() == number) {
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
    Ok(project.store().record()?.key().cloned())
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
fn person(project: &Project, doing: &str) -> Result<String> {
    let actor = project.review_actor();
    if actor.is_agent() {
        return Err(Error::Refused(format!(
            "only a person {doing} (the inbox is the user's input; {actor} is an agent)"
        )));
    }
    Ok(actor.to_string())
}

fn actor(project: &Project) -> String {
    project.review_actor().to_string()
}

/// The item numbered `number` (named `name`) in the change's inbox, in state `from` (one of them), to change in place
fn item_in<'w>(
    work: &'w mut ChangeData,
    (number, name): (u64, &str),
    from: &[InboxState],
    doing: &str,
) -> Result<&'w mut InboxItem> {
    let item = work
        .inbox()?
        .item_mut(number)
        .ok_or_else(|| no_item(name))?;
    let state = item.state();
    if !from.contains(&state) {
        return Err(Error::Refused(format!(
            "{name} is {}: only a {} item can be {doing}",
            state.as_str(),
            from.iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(" or "),
        )));
    }
    Ok(item)
}

/// How another project names `project` in an item it gets from it (`from_project`): its key, else its `meta.id`.
///
/// # Errors
/// `Invalid` for a project with neither; task data that can't be read.
pub fn project_name(project: &Project) -> Result<ProjectReference> {
    let record = project.store().record()?;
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
    let from = from.map(ProjectReference::as_str);
    let by = match from {
        None => person(project, "adds to its project's inbox")?,
        Some(_) => actor(project),
    };
    let text = checked_text(text)?;
    let key = key_of(project)?;
    let now = project.now();
    let item = project.change(|work| {
        // Past every item ever numbered, the archived ones too: a number is never given twice
        let past_archive = work.inbox_archive()?.next_number();
        let inbox = work.inbox()?;
        let number = inbox.next_number().max(past_archive);
        let item = InboxItem::new(number, &text, &by, now, from);
        inbox.add(item.clone());
        Ok(item)
    })?;
    Ok(ChangedItem {
        item,
        project_key: key,
    })
}

/// Change an open item's text, as the person acting.
///
/// # Errors
/// `Refused` for an agent or an item no longer open; `Invalid` text or ID; `NotFound`; the store's.
pub fn edit(project: &mut Project, id: &ItemReference, text: &str) -> Result<ChangedItem> {
    let (number, name) = parsed(project, id)?;
    let by = person(project, "edits an inbox item")?;
    let text = checked_text(text)?;
    let now = project.now();
    let item = project.change(|work| {
        let item = item_in(work, (number, &name), &[InboxState::Created], "edited")?;
        item.edit(&text, &by, now);
        Ok(item.clone())
    })?;
    named(project, item)
}

/// Discard an open item, saying why.
///
/// # Errors
/// `Refused` for an item no longer open; `Invalid` reason or ID; `NotFound`; the store's.
pub fn discard(project: &mut Project, id: &ItemReference, reason: &str) -> Result<ChangedItem> {
    let (number, name) = parsed(project, id)?;
    let reason = checked_reason(reason)?;
    let by = actor(project);
    let now = project.now();
    let item = project.change(|work| {
        let item = item_in(work, (number, &name), &[InboxState::Created], "discarded")?;
        item.discard(&reason, &by, now);
        Ok(item.clone())
    })?;
    named(project, item)
}

/// Bring a discarded item back to open, as the person acting: its reason and decision go.
///
/// # Errors
/// `Refused` for an agent or an item that isn't discarded; `Invalid` ID; `NotFound`; the store's.
pub fn restore(project: &mut Project, id: &ItemReference) -> Result<ChangedItem> {
    let (number, name) = parsed(project, id)?;
    let by = person(project, "restores an inbox item")?;
    let now = project.now();
    let item = project.change(|work| {
        let item = item_in(work, (number, &name), &[InboxState::Discarded], "restored")?;
        item.restore(&by, now);
        Ok(item.clone())
    })?;
    named(project, item)
}

/// A reply on item `id` (docs/inbox-replies-design.md §2–§3, ATM-810): a note, a question, or an answer to question
/// `answers`, as the one acting. `from`: the project the one acting is in, when it answers from the project the item
/// came from (`--project`, ATM-772's way back); none for this project's own. The reply, as stored.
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
    let from = from.map(ProjectReference::as_str);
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
    let now = project.now();
    project.change(|work| {
        let doing = if kind == ReplyKind::Question {
            "asked a question"
        } else {
            "replied to"
        };
        let item = item_in(work, (number, &name), states, doing)?;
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
        Ok(item.add_reply(&NewReply {
            kind,
            by: &by,
            at: now,
            body: &body,
            answers,
            from_project: from,
        }))
    })
}

/// Who answers a question: who, whether an agent, and from which project (none: this one); and the item's name
struct Answerer<'a> {
    by: &'a str,
    agent: bool,
    from: Option<&'a str>,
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
        Some(name) if came_from.is_some_and(|c| c.eq_ignore_ascii_case(name)) => Ok(()),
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

/// Record that an open item became `tasks` (at least one, each a working task of this project): the item injected
/// with their keys, and each task's `from` naming the item. Final. With `note`, the decision written in its thread
/// too (`--note`, docs/inbox-replies-design.md §3: the triage skill's), in the same change.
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
    for task in tasks {
        if project.store().get_task(task)?.is_none() {
            let archived = project.store().get_archived_task(task)?.is_some();
            return Err(crate::lookup::no_task(task, archived));
        }
        if !ids.contains(task) {
            ids.push(task.clone());
        }
    }
    let keys: Vec<String> = ids
        .iter()
        .map(|id| {
            project
                .store()
                .get_task(id)
                .ok()
                .flatten()
                .map_or_else(|| id.to_string(), |t| project.task_key(t))
        })
        .collect();
    let by = actor(project);
    // A task's `from` keeps the item's ID in its project (`IN-3`), as the file does
    let item_name = ItemId::parse(&item_id(number))?;
    let now = project.now();
    let item = project.change(|work| {
        // The item first: a refusal (not open) changes no task
        let item = item_in(work, (number, &name), &[InboxState::Created], "injected")?;
        if let Some(note) = &note {
            if item.reply_count() >= MAX_REPLIES {
                return Err(Error::Refused(format!(
                    "{name} has {MAX_REPLIES} replies, as many as an item takes: inject it without --note"
                )));
            }
            item.add_reply(&NewReply {
                kind: ReplyKind::Note,
                by: &by,
                at: now,
                body: note,
                answers: None,
                from_project: None,
            });
        }
        item.inject(&keys, &by, now);
        let item = item.clone();
        for task in work.tasks().iter_mut() {
            if task.id().is_some_and(|t| ids.contains(t)) {
                task.record_source(&item_name);
            }
        }
        Ok(item)
    })?;
    named(project, item)
}

/// Move the decided items (discarded or injected) decided more than `keep_days` ago (`meta.archive.keep_days`
/// without it, as `atm db archive` keeps finished tasks) into the inbox's archive; open items stay. The IDs moved.
///
/// # Errors
/// The store's.
pub fn archive(project: &mut Project, keep_days: Option<f64>) -> Result<Vec<ItemId>> {
    let before = recent_since(project.store().record()?, keep_days, project.now());
    project.change(|work| {
        let moving = work
            .inbox()?
            .take(|i| i.state().decided() && i.decided_at().is_some_and(|at| at <= before));
        if moving.is_empty() {
            return Ok(Vec::new());
        }
        let moved: Vec<ItemId> = moving
            .iter()
            .map(|i| ItemId::parse(&item_id(i.number())))
            .collect::<Result<_>>()?;
        work.moving_into_inbox_archive();
        let archive = work.inbox_archive()?;
        archive.mark_version();
        archive.take_in(moving);
        Ok(moved)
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
    let numbers: Vec<u64> = asked.iter().map(|(n, _)| *n).collect();
    project.change(|work| {
        let archive = work.inbox_archive()?;
        if let Some((_, missing)) = asked
            .iter()
            .find(|(n, _)| !archive.items().iter().any(|i| i.number() == *n))
        {
            return Err(Error::NotFound(format!("no archived inbox item {missing}")));
        }
        // The numbers given so far, the archive's included, before the items move
        let past_archive = archive.next_number();
        let back = archive.take(|i| numbers.contains(&i.number()));
        let names = back
            .iter()
            .map(|i| ItemId::parse(&item_id(i.number())))
            .collect::<Result<_>>()?;
        let inbox = work.inbox()?;
        inbox.take_in(back);
        let next = inbox.next_number().max(past_archive);
        inbox.set_next_number(next);
        Ok(names)
    })
}

/// `POST …/inbox` (ATM-761): an item's text.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NewItem {
    pub text: String,
}

/// `PATCH …/inbox/<IN>`: an open item's new text.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ItemEdit {
    pub text: String,
}

/// What a person decides about an item on the page: discard it (with why), or bring a discarded one back. Inject isn't
/// one: an agent records it, with the tasks it made (docs/inbox-design.md §7).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ItemDecisionKind {
    Discarded,
    Restored,
}

/// `POST …/inbox/<IN>/decisions`: a decision, and for a discard its reason.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ItemDecision {
    pub decision: ItemDecisionKind,
    #[serde(default)]
    pub reason: Option<String>,
}

/// A person's decision on item `id`: discarded with its reason, or restored (no reason).
///
/// # Errors
/// `Invalid` for a discard without a reason or a restore with one; what [`discard`] and [`restore`] refuse.
pub fn decide(
    project: &mut Project,
    id: &ItemReference,
    decision: &ItemDecision,
) -> Result<ChangedItem> {
    match (decision.decision, decision.reason.as_deref()) {
        (ItemDecisionKind::Discarded, Some(reason)) => discard(project, id, reason),
        (ItemDecisionKind::Discarded, None) => {
            Err(Error::Invalid("a discard says why (reason)".into()))
        }
        (ItemDecisionKind::Restored, None) => restore(project, id),
        (ItemDecisionKind::Restored, Some(_)) => {
            Err(Error::Invalid("a restore takes no reason".into()))
        }
    }
}

/// `POST …/inbox/<IN>/replies` (docs/inbox-replies-design.md §5, ATM-811): what the reply is, its text, and for an
/// answer the question it answers.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ItemReply {
    pub kind: String,
    pub body: String,
    #[serde(default)]
    pub answers: Option<String>,
}

/// The page's reply on item `id`, as the one acting in this project (never from another: that is the CLI's
/// `--project`): [`reply`] with the kind `new.kind` names.
///
/// # Errors
/// `Invalid` for a kind that isn't one; what [`reply`] refuses.
pub fn reply_to(project: &mut Project, id: &ItemReference, new: &ItemReply) -> Result<InboxReply> {
    let kind = ReplyKind::parse(&new.kind).ok_or_else(|| {
        Error::Invalid(format!(
            "a reply is a note, a question or an answer, not '{}'",
            new.kind
        ))
    })?;
    let answers = answered_question(new.answers.as_deref())?;
    reply(project, id, kind, answers.as_ref(), &new.body, None)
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
    Ok(project
        .store()
        .inbox(false)?
        .items()
        .iter()
        .filter(|i| i.from_project().is_none() && i.waits_on_requester())
        .count())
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
            let waiting = other
                .store()
                .inbox(false)
                .ok()?
                .items()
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
    item.from_project()
        .is_some_and(|f| f.eq_ignore_ascii_case(name.as_str()))
        && item.waits_on_requester()
}

/// An item this project left in another's inbox, with a question waiting on it (ATM-814, the requester's *Asked of
/// you*).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AskedItem {
    /// The ID of the project whose inbox it is in.
    pub project: ProjectUid,
    /// What that project is called: its key, else its ID.
    pub project_name: String,
    /// The item, with its thread and its name there (ATM-831); what its tasks are isn't read.
    pub item: ShownItem,
}

/// The items `inbox` (another project's, `there`: its ID and name, and its key) holds that the project named `name`
/// left, with a question waiting on it, oldest question first as the inbox lists them.
#[must_use]
pub fn asked_in(
    name: &ProjectReference,
    there: (&ProjectUid, &ProjectReference),
    there_key: Option<&ProjectKey>,
    inbox: &Inbox,
) -> Vec<AskedItem> {
    inbox
        .items()
        .iter()
        .filter(|i| asked_of_requester(i, name))
        .map(|i| AskedItem {
            project: there.0.clone(),
            project_name: there.1.to_string(),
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
            let Ok(record) = other.store().record() else {
                return Vec::new();
            };
            // One without an ID isn't listed: an answer there names the project by it
            let Some(id) = record.project_id().cloned() else {
                return Vec::new();
            };
            let shown = project_name(other).unwrap_or_else(|_| ProjectReference::Uid(id.clone()));
            let key = key_of(other).ok().flatten();
            match other.store().inbox(false) {
                Ok(inbox) => asked_in(&name, (&id, &shown), key.as_ref(), &inbox),
                Err(_) => Vec::new(),
            }
        })
        .collect())
}

/// How many items wait in the inbox (created): the status line's and the dashboard's badge.
///
/// # Errors
/// When the inbox can't be read.
pub fn open_count(project: &Project) -> Result<usize> {
    Ok(project
        .store()
        .inbox(false)?
        .items()
        .iter()
        .filter(|i| i.state() == InboxState::Created)
        .count())
}

#[cfg(test)]
mod tests;
