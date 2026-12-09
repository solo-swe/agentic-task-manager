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
use atm_common::edits::is_agent;
use atm_common::inbox::{
    InboxState, MAX_REPLIES, ReplyKind, checked_body, checked_reason, checked_text, item_id,
    item_key, item_number, item_reference, next_number, next_reply_number, open_questions,
    replies_of, reply_id, state_of, waits_on_requester,
};
use atm_common::time::parse_iso;
use atm_common::vocabulary::Kind;
use atm_common::{Error, Result};
use atm_db::working::ChangeData;
use serde::Deserialize;
use serde_json::{Map, Value, json};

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
#[derive(Debug, Clone, PartialEq)]
pub struct InboxPage {
    pub items: Vec<Value>,
    pub created: usize,
    pub discarded: usize,
    pub injected: usize,
}

fn items(doc: &Value) -> Vec<Value> {
    doc.get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// A document's items, to change: made a list first when they aren't one
fn items_mut(doc: &mut Value) -> &mut Vec<Value> {
    if !doc["items"].is_array() {
        doc["items"] = json!([]);
    }
    doc["items"].as_array_mut().expect("made a list just above")
}

fn number_of(item: &Value) -> u64 {
    item.get("id")
        .and_then(Value::as_str)
        .and_then(item_number)
        .unwrap_or(0)
}

/// What each task an injected item became is now (ATM-773), beside its `tasks` (kept as their keys): `task_states`, in
/// the same order, each `{key, found}` and, found, its `name`, `status`, `kind` and `archived` (an archived task is
/// done, unless skipped). A task of this project is read from its store, the archive too, with its `sprint` when it is
/// in one (ATM-798); a key of another registered project's task as ADR-007 §7 reads one (`foreign`), with its
/// `project` and no sprint (only those fields are read from another project). Items with no tasks are as they are.
fn with_task_states(project: &Project, mut item: Value) -> Result<Value> {
    let keys: Vec<String> = item
        .get("tasks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect();
    if keys.is_empty() {
        return Ok(item);
    }
    let store = project.store();
    let vocabulary = store.vocabulary()?;
    let working = store.list_tasks()?;
    let archive = store.list_archived()?;
    let refs_of = |task: &Task| {
        [
            project.task_key(task),
            task.get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        ]
    };
    let mut lookup = crate::foreign::Lookup::default();
    let states: Vec<Value> = keys
        .iter()
        .map(|key| {
            let named = |task: &&&Task| refs_of(task).iter().any(|n| n.eq_ignore_ascii_case(key));
            let own = working
                .iter()
                .find(named)
                .map(|t| (*t, false))
                .or_else(|| archive.iter().find(named).map(|t| (*t, true)));
            if let Some((task, archived)) = own {
                let kind = match (archived, vocabulary.kind_of(task.get("status"))) {
                    (true, Some(Kind::Skipped)) => Some(Kind::Skipped),
                    (true, _) => Some(Kind::Done),
                    (false, kind) => kind,
                };
                let mut state = json!({
                    "key": key, "found": true,
                    "name": task.get("name").cloned().unwrap_or_else(|| json!("")),
                    "status": task.get("status").cloned().unwrap_or(Value::Null),
                    "kind": kind.map(Kind::as_str),
                    "archived": archived,
                });
                // Its sprint, when it is in one: the inbox page tells planned work from work not planned yet (ATM-798)
                if let Some(sprint) = task
                    .get("sprint")
                    .filter(|s| s.as_str().is_some_and(|s| !s.is_empty()))
                {
                    state["sprint"] = sprint.clone();
                }
                return state;
            }
            // Another registered project's task, by its key
            match crate::foreign::resolve_in_other_project(key, project.root()) {
                Ok(Some(reference)) => {
                    let view = lookup.view(&reference);
                    if view["found"] == json!(true) {
                        return json!({
                            "key": key, "found": true, "project": view["project_name"],
                            "name": view["name"], "status": view["status"],
                            "kind": view.get("kind").cloned().unwrap_or(Value::Null),
                            "archived": view["archived"],
                        });
                    }
                    json!({"key": key, "found": false})
                }
                _ => json!({"key": key, "found": false}),
            }
        })
        .collect();
    item["task_states"] = Value::Array(states);
    Ok(item)
}

/// The project's inbox (or its archive, `archived`) as `which` lists it, each injected item with what its tasks are
/// now (`task_states`, ATM-773).
///
/// # Errors
/// When the inbox or the task data can't be read.
pub fn list(project: &Project, which: Listing, archived: bool) -> Result<InboxPage> {
    let mut all = items(&project.store().inbox(archived)?);
    all.sort_by_key(|i| std::cmp::Reverse(number_of(i)));
    let count = |state| all.iter().filter(|i| state_of(i) == Some(state)).count();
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
            Listing::Open => state_of(i) == Some(InboxState::Created),
            Listing::In(state) => state_of(i) == Some(state),
        })
        .map(|i| with_task_states(project, keyed(key.as_deref(), i)).map(with_thread))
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
pub fn added_by(mut listed: InboxPage, who: &str, from: Option<&str>) -> InboxPage {
    listed.items.retain(|i| {
        i.get("created_by").and_then(Value::as_str) == Some(who)
            && i.get("from_project").and_then(Value::as_str) == from
    });
    listed
}

/// The item `id` names (`ATM-IN-3` or `IN-3`, any case), in the inbox or else its archive; injected, with what its
/// tasks are now (`task_states`, ATM-773).
///
/// # Errors
/// `Invalid` for no item ID or another project's; `NotFound` for no such item; an inbox or task data that can't be
/// read.
pub fn show(project: &Project, id: &str) -> Result<Value> {
    let (number, name) = parsed(project, id)?;
    for archived in [false, true] {
        if let Some(item) = items(&project.store().inbox(archived)?)
            .into_iter()
            .find(|i| number_of(i) == number)
        {
            return with_task_states(project, named(project, item)?).map(with_thread);
        }
    }
    Err(no_item(&name))
}

/// An item as read, with where its thread stands (ATM-810), derived, never stored: each question's `open` (no answer
/// names it yet), the item's `open_questions` (their IDs) and `waiting_on_requester` (open, with one).
#[must_use]
pub fn with_thread(mut item: Value) -> Value {
    let open = open_questions(&item);
    if let Some(replies) = item.get_mut("replies").and_then(Value::as_array_mut) {
        for reply in replies.iter_mut() {
            if reply.get("kind").and_then(Value::as_str) == Some(ReplyKind::Question.as_str()) {
                let id = reply.get("id").and_then(Value::as_str).unwrap_or_default();
                reply["open"] = json!(open.iter().any(|o| o == id));
            }
        }
    }
    item["waiting_on_requester"] = json!(waits_on_requester(&item));
    item["open_questions"] = json!(open);
    item
}

/// The project's key, when it has one: its items are named with it (ATM-831)
///
/// # Errors
/// Task data that can't be read.
pub fn key_of(project: &Project) -> Result<Option<String>> {
    Ok(atm_common::keys::project_key(project.store().document()?)
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(String::from))
}

/// An item as given out, with its name (`key`, ATM-831): `ATM-IN-15`, derived from the project's key and its `id`
#[must_use]
pub fn keyed(project_key: Option<&str>, mut item: Value) -> Value {
    let number = number_of(&item);
    if number > 0 {
        item["key"] = json!(item_key(project_key, number));
    }
    item
}

/// An item given out by `project`, with its name
fn named(project: &Project, item: Value) -> Result<Value> {
    Ok(keyed(key_of(project)?.as_deref(), item))
}

/// The item `id` names in `project` (`ATM-IN-3` or `IN-3`, any case) and its name; another project's key is refused,
/// naming that project
fn parsed(project: &Project, id: &str) -> Result<(u64, String)> {
    let (key, number) = item_reference(id).ok_or_else(|| {
        Error::Invalid(format!("{id:?} is no inbox item (KEY-IN-<n>, or IN-<n>)"))
    })?;
    let own = key_of(project)?;
    if let Some(key) = key
        && !own.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(key))
    {
        return Err(Error::Invalid(format!(
            "{} is an item of {key}'s inbox, not {}'s",
            id.trim(),
            own.as_deref().unwrap_or("this project")
        )));
    }
    Ok((number, item_key(own.as_deref(), number)))
}

fn no_item(name: &str) -> Error {
    Error::NotFound(format!("no inbox item {name}"))
}

/// Who is acting, refused if it is an agent, for the moves that are a person's
fn person(project: &Project, doing: &str) -> Result<String> {
    let actor = project.actor();
    if is_agent(actor) {
        return Err(Error::Refused(format!(
            "only a person {doing} (the inbox is the user's input; {} is an agent)",
            actor.unwrap_or_default()
        )));
    }
    Ok(actor.unwrap_or("someone").to_string())
}

fn actor(project: &Project) -> String {
    project.actor().unwrap_or("someone").to_string()
}

/// The item numbered `number` (named `name`) in the change's inbox, in state `from` (one of them), to change in place
fn item_in<'w>(
    work: &'w mut ChangeData,
    (number, name): (u64, &str),
    from: &[InboxState],
    doing: &str,
) -> Result<&'w mut Value> {
    let inbox = work.inbox()?;
    let item = inbox
        .get_mut("items")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .find(|i| number_of(i) == number)
        .ok_or_else(|| no_item(name))?;
    let state = state_of(item);
    if !state.is_some_and(|s| from.contains(&s)) {
        let is = state.map_or("of no known state", InboxState::as_str);
        return Err(Error::Refused(format!(
            "{name} is {is}: only a {} item can be {doing}",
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
pub fn project_name(project: &Project) -> Result<String> {
    let document = project.store().document()?;
    atm_common::keys::project_key(document)
        .filter(|k| !k.is_empty())
        .or_else(|| {
            document
                .get("meta")
                .and_then(|m| m.get("id"))
                .and_then(Value::as_str)
        })
        .map(String::from)
        .ok_or_else(|| Error::Invalid("this project has no key or ID to name it by".into()))
}

/// Add an item with `text` to the inbox, as the one acting. `from`: the project it comes from (its key, else its
/// ID), when it comes from another project's agent or person (ATM-772); none for the project's own.
///
/// To its own project's inbox only a person adds (the inbox is the user's input there); from another project, an agent
/// may too: a finding for this project's user to triage, recorded as `from_project`.
///
/// # Errors
/// `Refused` for an agent adding to its own project's inbox; `Invalid` text or origin; the store's.
pub fn add(project: &mut Project, text: &str, from: Option<&str>) -> Result<Value> {
    let from = from.map(str::trim);
    let by = match from {
        None => person(project, "adds to its project's inbox")?,
        Some("") => {
            return Err(Error::Invalid(
                "the project an item comes from has no name".into(),
            ));
        }
        Some(_) => actor(project),
    };
    let text = checked_text(text)?;
    let key = key_of(project)?;
    let now = project.now_iso();
    let item = project.change(|work| {
        // Past every item ever numbered, the archived ones too: a number is never given twice
        let past_archive = next_number(work.inbox_archive()?);
        let inbox = work.inbox()?;
        let number = next_number(inbox).max(past_archive);
        let mut item = json!({
            "id": item_id(number), "text": text, "state": InboxState::Created.as_str(),
            "created_at": now, "created_by": by, "updated_at": now,
        });
        if let Some(from) = from {
            item["from_project"] = json!(from);
        }
        inbox["version"] = json!(atm_common::inbox::INBOX_VERSION);
        inbox["next"] = json!(number + 1);
        items_mut(inbox).push(item.clone());
        Ok(item)
    })?;
    Ok(keyed(key.as_deref(), item))
}

/// Change an open item's text, as the person acting.
///
/// # Errors
/// `Refused` for an agent or an item no longer open; `Invalid` text or ID; `NotFound`; the store's.
pub fn edit(project: &mut Project, id: &str, text: &str) -> Result<Value> {
    let (number, name) = parsed(project, id)?;
    let by = person(project, "edits an inbox item")?;
    let text = checked_text(text)?;
    let now = project.now_iso();
    let item = project.change(|work| {
        let item = item_in(work, (number, &name), &[InboxState::Created], "edited")?;
        item["text"] = json!(text);
        item["updated_at"] = json!(now);
        item["updated_by"] = json!(by);
        Ok(item.clone())
    })?;
    named(project, item)
}

/// Discard an open item, saying why.
///
/// # Errors
/// `Refused` for an item no longer open; `Invalid` reason or ID; `NotFound`; the store's.
pub fn discard(project: &mut Project, id: &str, reason: &str) -> Result<Value> {
    let (number, name) = parsed(project, id)?;
    let reason = checked_reason(reason)?;
    let by = actor(project);
    let now = project.now_iso();
    let item = project.change(|work| {
        let item = item_in(work, (number, &name), &[InboxState::Created], "discarded")?;
        item["state"] = json!(InboxState::Discarded.as_str());
        item["reason"] = json!(reason);
        item["decided_at"] = json!(now);
        item["decided_by"] = json!(by);
        item["updated_at"] = json!(now);
        Ok(item.clone())
    })?;
    named(project, item)
}

/// Bring a discarded item back to open, as the person acting: its reason and decision go.
///
/// # Errors
/// `Refused` for an agent or an item that isn't discarded; `Invalid` ID; `NotFound`; the store's.
pub fn restore(project: &mut Project, id: &str) -> Result<Value> {
    let (number, name) = parsed(project, id)?;
    let by = person(project, "restores an inbox item")?;
    let now = project.now_iso();
    let item = project.change(|work| {
        let item = item_in(work, (number, &name), &[InboxState::Discarded], "restored")?;
        if let Some(fields) = item.as_object_mut() {
            for key in ["reason", "decided_at", "decided_by"] {
                fields.shift_remove(key);
            }
        }
        item["state"] = json!(InboxState::Created.as_str());
        item["updated_at"] = json!(now);
        item["updated_by"] = json!(by);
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
    id: &str,
    kind: ReplyKind,
    answers: Option<&str>,
    body: &str,
    from: Option<&str>,
) -> Result<Value> {
    let (number, name) = parsed(project, id)?;
    let body = checked_body(body)?;
    let answers = answers.map(str::trim);
    match (kind, answers) {
        (ReplyKind::Answer, None | Some("")) => {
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
    let from = from.map(str::trim);
    if from == Some("") {
        return Err(Error::Invalid(
            "the project a reply comes from has no name".into(),
        ));
    }
    if from.is_some() && kind != ReplyKind::Answer {
        return Err(Error::Refused(format!(
            "from another project a reply only answers a question (a {} is this project's)",
            kind.as_str()
        )));
    }
    let by = actor(project);
    let agent = is_agent(project.actor());
    let states: &[InboxState] = if kind == ReplyKind::Question {
        &[InboxState::Created]
    } else {
        &[
            InboxState::Created,
            InboxState::Discarded,
            InboxState::Injected,
        ]
    };
    let now = project.now_iso();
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
        if replies_of(item).len() >= MAX_REPLIES {
            return Err(Error::Refused(format!(
                "{name} has {MAX_REPLIES} replies, as many as an item takes"
            )));
        }
        let mut reply = json!({
            "id": reply_id(next_reply_number(item)), "kind": kind.as_str(),
            "by": by, "at": now, "body": body,
        });
        if let Some(question) = answers {
            reply["answers"] = json!(question);
        }
        if let Some(name) = from {
            reply["from_project"] = json!(name);
        }
        push_reply(item, reply.clone());
        item["updated_at"] = json!(now);
        Ok(reply)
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
fn may_answer(item: &Value, question: &str, who: &Answerer) -> Result<()> {
    let id = who.name;
    let asked = replies_of(item).iter().any(|r| {
        r.get("id").and_then(Value::as_str) == Some(question)
            && r.get("kind").and_then(Value::as_str) == Some(ReplyKind::Question.as_str())
    });
    if !asked {
        return Err(Error::NotFound(format!("{id} has no question {question}")));
    }
    let requester = item.get("created_by").and_then(Value::as_str) == Some(who.by);
    let came_from = item.get("from_project").and_then(Value::as_str);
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

/// `reply` added at the end of `item`'s thread (its first, when it has none)
fn push_reply(item: &mut Value, reply: Value) {
    match item.get_mut("replies").and_then(Value::as_array_mut) {
        Some(list) => list.push(reply),
        None => item["replies"] = json!([reply]),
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
    id: &str,
    tasks: &[String],
    note: Option<&str>,
) -> Result<Value> {
    let note = note.map(checked_body).transpose()?;
    let (number, name) = parsed(project, id)?;
    if tasks.is_empty() {
        return Err(Error::Invalid(format!(
            "an injection names the tasks {name} became (--task, at least one)"
        )));
    }
    let mut ids: Vec<String> = Vec::new();
    for reference in tasks {
        let task = project.working_task(reference)?;
        if !ids.contains(&task) {
            ids.push(task);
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
                .map_or_else(|| id.clone(), |t| project.task_key(t))
        })
        .collect();
    let by = actor(project);
    // A task's `from` keeps the item's ID in its project (`IN-3`), as the file does
    let item_name = item_id(number);
    let now = project.now_iso();
    let item = project.change(|work| {
        // The item first: a refusal (not open) changes no task
        let item = item_in(work, (number, &name), &[InboxState::Created], "injected")?;
        if let Some(note) = &note {
            if replies_of(item).len() >= MAX_REPLIES {
                return Err(Error::Refused(format!(
                    "{name} has {MAX_REPLIES} replies, as many as an item takes: inject it without --note"
                )));
            }
            let reply = json!({
                "id": reply_id(next_reply_number(item)), "kind": ReplyKind::Note.as_str(),
                "by": by, "at": now, "body": note,
            });
            push_reply(item, reply);
        }
        item["state"] = json!(InboxState::Injected.as_str());
        item["tasks"] = json!(keys);
        item["decided_at"] = json!(now);
        item["decided_by"] = json!(by);
        item["updated_at"] = json!(now);
        let item = item.clone();
        for task in work.tasks().iter_mut().filter_map(Value::as_object_mut) {
            if task
                .get("id")
                .and_then(Value::as_str)
                .is_some_and(|t| ids.iter().any(|i| i == t))
            {
                add_from(task, &item_name);
            }
        }
        Ok(item)
    })?;
    named(project, item)
}

fn add_from(task: &mut Map<String, Value>, item: &str) {
    let from = task.entry("from").or_insert_with(|| json!([]));
    if !from.is_array() {
        *from = json!([]);
    }
    let list = from.as_array_mut().expect("made a list just above");
    if !list.iter().any(|v| v.as_str() == Some(item)) {
        list.push(json!(item));
    }
}

/// Move the decided items (discarded or injected) decided more than `keep_days` ago (`meta.archive.keep_days`
/// without it, as `atm db archive` keeps finished tasks) into the inbox's archive; open items stay. The IDs moved.
///
/// # Errors
/// The store's.
pub fn archive(project: &mut Project, keep_days: Option<f64>) -> Result<Vec<String>> {
    let before = recent_since(project.store().document()?, keep_days, project.now());
    project.change(|work| {
        let inbox = work.inbox()?;
        let (moving, staying): (Vec<Value>, Vec<Value>) = items(inbox).into_iter().partition(|i| {
            state_of(i).is_some_and(InboxState::decided)
                && i.get("decided_at")
                    .and_then(Value::as_str)
                    .and_then(parse_iso)
                    .is_some_and(|at| at <= before)
        });
        if moving.is_empty() {
            return Ok(Vec::new());
        }
        inbox["items"] = Value::Array(staying);
        let moved: Vec<String> = moving
            .iter()
            .filter_map(|i| i.get("id").and_then(Value::as_str).map(String::from))
            .collect();
        work.moving_into_inbox_archive();
        let archive = work.inbox_archive()?;
        archive["version"] = json!(atm_common::inbox::INBOX_VERSION);
        items_mut(archive).extend(moving);
        Ok(moved)
    })
}

/// Bring archived items back into the inbox, as they were. The IDs brought back.
///
/// # Errors
/// `Invalid` for no item ID; `NotFound` for one the archive doesn't hold; the store's.
pub fn unarchive(project: &mut Project, ids: &[String]) -> Result<Vec<String>> {
    let asked: Vec<(u64, String)> = ids
        .iter()
        .map(|id| parsed(project, id))
        .collect::<Result<_>>()?;
    let numbers: Vec<u64> = asked.iter().map(|(n, _)| *n).collect();
    project.change(|work| {
        let archive = work.inbox_archive()?;
        let (back, staying): (Vec<Value>, Vec<Value>) = items(archive)
            .into_iter()
            .partition(|i| numbers.contains(&number_of(i)));
        if let Some((_, missing)) = asked
            .iter()
            .find(|(n, _)| !back.iter().any(|i| number_of(i) == *n))
        {
            return Err(Error::NotFound(format!("no archived inbox item {missing}")));
        }
        // The numbers given so far, the archive's included, before the items move
        let past_archive = next_number(archive);
        archive["items"] = Value::Array(staying);
        let names = back
            .iter()
            .filter_map(|i| i.get("id").and_then(Value::as_str).map(String::from))
            .collect();
        let inbox = work.inbox()?;
        items_mut(inbox).extend(back);
        let next = next_number(inbox).max(past_archive);
        inbox["next"] = json!(next);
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
pub fn decide(project: &mut Project, id: &str, decision: &ItemDecision) -> Result<Value> {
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
pub fn reply_to(project: &mut Project, id: &str, new: &ItemReply) -> Result<Value> {
    let kind = ReplyKind::parse(&new.kind).ok_or_else(|| {
        Error::Invalid(format!(
            "a reply is a note, a question or an answer, not '{}'",
            new.kind
        ))
    })?;
    reply(project, id, kind, new.answers.as_deref(), &new.body, None)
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
    Ok(items(&project.store().inbox(false)?)
        .iter()
        .filter(|i| i.get("from_project").is_none() && waits_on_requester(i))
        .count())
}

/// The other registered projects whose inbox has a question about an item this project left there (ATM-810,
/// docs/inbox-replies-design.md §4): each one's name and how many such items wait, those with any. A project that
/// can't be read is left out.
///
/// # Errors
/// When this project has no name to be known by elsewhere.
pub fn asked_elsewhere(project: &Project) -> Result<Vec<(String, usize)>> {
    let name = project_name(project)?;
    Ok(crate::foreign::other_projects(project.root())
        .iter()
        .filter_map(|other| {
            let waiting = items(&other.store().inbox(false).ok()?)
                .iter()
                .filter(|i| asked_of_requester(i, &name))
                .count();
            (waiting > 0).then(|| (project_name(other).unwrap_or_default(), waiting))
        })
        .collect())
}

/// Whether `item` is one the project named `name` left there, with a question waiting on it
fn asked_of_requester(item: &Value, name: &str) -> bool {
    item.get("from_project")
        .and_then(Value::as_str)
        .is_some_and(|f| f.eq_ignore_ascii_case(name))
        && waits_on_requester(item)
}

/// The items `inbox` (another project's, `there`: `{id, name}`, and its key) holds that the project named `name` left,
/// with a question waiting on it: each `{project, project_name, item}`, the item with its thread (ATM-814, the
/// requester's *Asked of you*) and its name there (`key`, ATM-831), oldest question first as the inbox lists them.
#[must_use]
pub fn asked_in(
    name: &str,
    there: (&str, &str),
    there_key: Option<&str>,
    inbox: &Value,
) -> Vec<Value> {
    items(inbox)
        .iter()
        .filter(|i| asked_of_requester(i, name))
        .map(|i| {
            json!({
                "project": there.0,
                "project_name": there.1,
                "item": with_thread(keyed(there_key, i.clone())),
            })
        })
        .collect()
}

/// *Asked of you* (docs/inbox-replies-design.md §4, ATM-814): across the user's registered projects, the open items
/// this project left there (`from_project`) with a question waiting on it, each with the project it is in. Read only,
/// as `asked_elsewhere` counts them; a project that can't be read is left out.
///
/// # Errors
/// When this project has no name to be known by elsewhere.
pub fn asked_of(project: &Project) -> Result<Vec<Value>> {
    let name = project_name(project)?;
    Ok(crate::foreign::other_projects(project.root())
        .iter()
        .flat_map(|other| {
            let Ok(document) = other.store().document() else {
                return Vec::new();
            };
            let id = document
                .get("meta")
                .and_then(|m| m.get("id"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let shown = project_name(other).unwrap_or_else(|_| id.clone());
            let key = key_of(other).ok().flatten();
            match other.store().inbox(false) {
                Ok(inbox) => asked_in(&name, (&id, &shown), key.as_deref(), &inbox),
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
    Ok(items(&project.store().inbox(false)?)
        .iter()
        .filter(|i| state_of(i) == Some(InboxState::Created))
        .count())
}

#[cfg(test)]
mod tests;
