use std::time::Duration;

use atm_common::inbox::Inbox;
use atm_common::{Instant, ProjectReference, Task, TaskId};
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::*;
use crate::runtime::MemoryRuntime;

const PERSON: &str = "Hakan Serce";
const AGENT: &str = "claude:ab12";
/// The inbox's now, in these tests: 2026-05-01T08:00:00Z
const NOW: Instant = Instant::from_unix_seconds(1_777_622_400);

#[test]
fn the_tests_now_is_the_one_written() {
    assert_eq!(NOW.to_string(), "2026-05-01T08:00:00Z");
}

fn task(v: Value) -> Task {
    serde_json::from_value(v).expect("a task is an object")
}

/// A project of two tasks, its inbox `inbox` (and archive), worked on by `actor`
fn project_with(inbox: Value, archive: Value, actor: &str) -> Project {
    let store = MemoryStore::new(
        vec![
            task(json!({"id": "T-1", "name": "One"})),
            task(json!({"id": "T-2", "name": "Two"})),
        ],
        vec![task(json!({"id": "T-0", "name": "Old", "status": "done"}))],
        &serde_json::Map::new(),
    )
    .unwrap()
    .with_inbox(read(inbox), read(archive));
    MemoryRuntime::of(store)
        .at(NOW)
        .open("p1")
        .with_actor(Some(actor.into()))
}

/// The inbox a stored value is
fn read(stored: Value) -> Inbox {
    Inbox::read(stored).expect("an inbox")
}

/// The inbox collection's tasks, as it stores them
fn stored_items(project: &Project) -> Vec<Value> {
    let store = project.collection_store(Collection::Inbox).unwrap();
    store
        .list_tasks()
        .unwrap()
        .iter()
        .map(|t| json!(t))
        .collect()
}

fn empty_inbox() -> Value {
    json!(Inbox::empty())
}

fn empty(actor: &str) -> Project {
    project_with(empty_inbox(), empty_inbox(), actor)
}

/// The same project, now worked on by `actor`
fn as_actor(project: Project, actor: &str) -> Project {
    project.with_actor(Some(actor.into()))
}

fn item(id: &str, state: &str, decided_at: Option<&str>) -> Value {
    let mut item = json!({
        "id": id, "text": format!("{id} text"), "state": state,
        "created_at": "2026-11-24T09:00:00Z", "created_by": PERSON, "updated_at": "2026-11-24T09:00:00Z",
    });
    if let Some(at) = decided_at {
        item["decided_at"] = json!(at);
        item["decided_by"] = json!(PERSON);
    }
    item
}

fn inbox(items: &[Value]) -> Value {
    json!({"version": 1, "next": items.len() + 1, "items": items})
}

fn ids(listed: &InboxPage) -> Vec<String> {
    listed
        .items
        .iter()
        .filter_map(|i| i.item.id().map(ToString::to_string))
        .collect()
}

// Each move and read as it is served: these tests check what the front ends are given

/// The task ID `id`
fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

/// The items `references` name, as the front ends parse them
fn refs(references: &[&str]) -> Vec<ItemReference> {
    references
        .iter()
        .map(|r| item_reference(r).unwrap())
        .collect()
}

/// The registered project `name` names, as the front ends parse it
fn project_named(name: &str) -> ProjectReference {
    ProjectReference::parse(name).unwrap()
}

// The front ends parse an item's reference with `item_reference` and resolve a task's with `working_task`: so do
// these, so what a person types is still what is checked

fn add(project: &mut Project, text: &str, from: Option<&str>) -> Result<Value> {
    let from = from.map(ProjectReference::parse).transpose()?;
    super::add(project, text, from.as_ref()).map(|item| json!(item))
}

fn edit(project: &mut Project, id: &str, text: &str) -> Result<Value> {
    super::edit(project, &item_reference(id)?, text).map(|item| json!(item))
}

fn discard(project: &mut Project, id: &str, reason: &str) -> Result<Value> {
    super::discard(project, &item_reference(id)?, reason).map(|item| json!(item))
}

fn restore(project: &mut Project, id: &str) -> Result<Value> {
    super::restore(project, &item_reference(id)?).map(|item| json!(item))
}

fn inject(project: &mut Project, id: &str, tasks: &[String], note: Option<&str>) -> Result<Value> {
    let id = item_reference(id)?;
    let tasks = tasks
        .iter()
        .map(|t| project.working_task(t))
        .collect::<Result<Vec<_>>>()?;
    super::inject(project, &id, &tasks, note).map(|item| json!(item))
}

fn reply(
    project: &mut Project,
    id: &str,
    kind: ReplyKind,
    answers: Option<&str>,
    body: &str,
    from: Option<&str>,
) -> Result<InboxReply> {
    let from = from.map(ProjectReference::parse).transpose()?;
    let answers = super::answered_question(answers)?;
    super::reply(
        project,
        &item_reference(id)?,
        kind,
        answers.as_ref(),
        body,
        from.as_ref(),
    )
}

fn reply_to(project: &mut Project, id: &str, new: &ItemReply) -> Result<InboxReply> {
    super::reply_to(project, &item_reference(id)?, new)
}

fn decide(project: &mut Project, id: &str, decision: &ItemDecision) -> Result<Value> {
    super::decide(project, &item_reference(id)?, decision).map(|item| json!(item))
}

fn show(project: &Project, id: &str) -> Result<Value> {
    super::show(project, &item_reference(id)?).map(|item| json!(item))
}

fn asked_in(name: &str, there: (&str, &str), there_key: Option<&str>, inbox: &Inbox) -> Vec<Value> {
    let there_key = there_key.map(|k| atm_common::ProjectKey::parse(k).unwrap());
    let (uid, there_name) = (
        atm_common::ProjectUid::parse(there.0).unwrap(),
        project_named(there.1),
    );
    super::asked_in(
        &project_named(name),
        (&uid, &there_name),
        there_key.as_ref(),
        inbox.items(),
    )
    .iter()
    .map(|asked| json!(asked))
    .collect()
}

// Adding

#[test]
fn a_person_adds_an_item_numbered_after_the_last_open_with_who_and_when() {
    let mut p = empty(PERSON);
    let first = add(&mut p, "  An idea\nwith a second line  ", None).unwrap();
    assert_eq!(first["id"], "IN-1");
    assert_eq!(first["text"], "An idea\nwith a second line");
    assert_eq!(first["state"], "created");
    assert_eq!(first["created_by"], PERSON);
    assert!(first["created_at"].is_string() && first["updated_at"] == first["created_at"]);
    assert_eq!(add(&mut p, "Another", None).unwrap()["id"], "IN-2");
    // Its own project's: no origin
    assert!(first.get("from_project").is_none());
    // Each a task of the inbox collection, named by its text's first line
    let stored = stored_items(&p);
    assert_eq!(
        stored
            .iter()
            .map(|t| (&t["number"], &t["name"], &t["status"]))
            .collect::<Vec<_>>(),
        [
            (&json!(1), &json!("An idea"), &json!("created")),
            (&json!(2), &json!("Another"), &json!("created"))
        ]
    );
}

/// ATM-831: in a project with a key, its items are named with it (`ATM-IN-1`), and found by that name or `IN-1`;
/// another project's key names no item here. The file keeps `IN-1`
#[test]
fn items_are_named_with_the_projects_key_and_found_by_either_name() {
    let mut meta = serde_json::Map::new();
    meta.insert("key".into(), json!("ATM"));
    let store = MemoryStore::new(
        vec![task(json!({"id": "T-1", "name": "One"}))],
        vec![],
        &meta,
    )
    .unwrap()
    .with_inbox(Inbox::empty(), Inbox::empty());
    let mut p = MemoryRuntime::of(store)
        .open("p1")
        .with_actor(Some(PERSON.into()));
    let added = add(&mut p, "An idea", None).unwrap();
    assert_eq!(
        (&added["id"], &added["key"]),
        (&json!("IN-1"), &json!("ATM-IN-1"))
    );
    assert!(stored_items(&p)[0].get("key").is_none());
    for name in ["ATM-IN-1", "atm-in-1", "IN-1"] {
        assert_eq!(show(&p, name).unwrap()["key"], "ATM-IN-1", "{name}");
    }
    assert_eq!(
        list(&p, Listing::Open, false).unwrap().items[0].key(),
        "ATM-IN-1"
    );
    assert_eq!(
        edit(&mut p, "ATM-IN-1", "Edited").unwrap()["key"],
        "ATM-IN-1"
    );
    // Another project's item: refused, naming whose it is; nothing changed
    let error = discard(&mut p, "CMD-IN-1", "no").unwrap_err();
    assert!(matches!(error, Error::Invalid(_)), "{error}");
    assert_eq!(
        error.to_string(),
        "CMD-IN-1 is an item of CMD's inbox, not ATM's"
    );
    assert_eq!(show(&p, "IN-1").unwrap()["state"], "created");
    // An unknown one is named with the key
    assert_eq!(
        show(&p, "IN-9").unwrap_err().to_string(),
        "no inbox item ATM-IN-9"
    );
    let discarded = discard(&mut p, "atm-in-1", "Not now").unwrap();
    assert_eq!(discarded["key"], "ATM-IN-1");
    assert_eq!(
        edit(&mut p, "IN-1", "Again").unwrap_err().to_string(),
        "ATM-IN-1 is discarded: only a created item can be edited"
    );
    // In a project without a key, a key names another project's item
    let mut plain = empty(PERSON);
    add(&mut plain, "x", None).unwrap();
    assert_eq!(show(&plain, "IN-1").unwrap()["key"], "IN-1");
    assert_eq!(
        show(&plain, "ATM-IN-1").unwrap_err().to_string(),
        "ATM-IN-1 is an item of ATM's inbox, not this project's"
    );
}

#[test]
fn an_agent_can_t_add_to_the_inbox() {
    let mut p = empty(AGENT);
    let error = add(&mut p, "From an agent", None).unwrap_err();
    assert!(matches!(error, Error::Refused(_)), "{error}");
    assert!(error.to_string().contains(AGENT));
    assert_eq!(stored_items(&p), Vec::<Value>::new(), "nothing added");
}

/// ATM-772: from another project an agent may add: a finding for this project's user, recorded with its origin and
/// its agent; nothing else about the item differs
#[test]
fn an_agent_of_another_project_adds_an_item_with_its_origin() {
    let mut p = empty(AGENT);
    let item = add(&mut p, "  A finding in your API\nDetails.  ", Some(" LFB ")).unwrap();
    assert_eq!(item["id"], "IN-1");
    assert_eq!(item["state"], "created");
    assert_eq!(item["created_by"], AGENT);
    assert_eq!(item["from_project"], "LFB");
    assert_eq!(item["text"], "A finding in your API\nDetails.");
    // Its task records who added it and its origin; its name is derived (ATM-831)
    let stored = stored_items(&p);
    assert!(stored[0].get("key").is_none());
    assert_eq!(
        (&stored[0]["created_by"], &stored[0]["from_project"]),
        (&json!(AGENT), &json!("LFB"))
    );
    // A person of another project too, recorded the same way
    let mut q = empty(PERSON);
    let by_person = add(&mut q, "Seen from elsewhere", Some("LFB")).unwrap();
    assert_eq!(
        (&by_person["created_by"], &by_person["from_project"]),
        (&json!(PERSON), &json!("LFB"))
    );
    // An origin with no name is refused, nothing added
    assert!(matches!(
        add(&mut p, "x", Some("  ")),
        Err(Error::Invalid(_))
    ));
    assert_eq!(stored_items(&p).len(), 1);
}

/// What another project names this one by: its key, else its ID; neither refused
#[test]
fn a_project_is_named_by_its_key_else_its_id() {
    let named = |meta: Value| {
        let store = MemoryStore::new(Vec::new(), Vec::new(), meta.as_object().unwrap()).unwrap();
        project_name(&MemoryRuntime::of(store).open("p1"))
    };
    assert_eq!(
        named(json!({"key": "ATM", "id": "abcd1234"})).unwrap(),
        project_named("ATM")
    );
    assert_eq!(
        named(json!({"id": "abcd1234"})).unwrap(),
        ProjectReference::Uid(atm_common::ProjectUid::parse("abcd1234").unwrap())
    );
    assert_eq!(
        named(json!({"key": "", "id": "abcd1234"}))
            .unwrap()
            .as_str(),
        "abcd1234"
    );
    assert!(matches!(named(json!({})), Err(Error::Invalid(_))));
}

#[test]
fn an_item_s_text_is_not_empty_and_within_its_limit() {
    for from in [None, Some("LFB")] {
        let mut p = empty(if from.is_some() { AGENT } else { PERSON });
        assert!(matches!(add(&mut p, "  \n ", from), Err(Error::Invalid(_))));
        assert!(matches!(
            add(&mut p, &"x".repeat(20_001), from),
            Err(Error::Invalid(_))
        ));
        assert!(add(&mut p, &"x".repeat(20_000), from).is_ok());
    }
}

#[test]
fn numbers_are_never_reused_and_follow_the_highest_ever_given() {
    // An archived IN-7 keeps its number: `next` past it
    let mut p = project_with(
        json!({"version": 1, "next": 8, "items": [item("IN-2", "created", None)]}),
        inbox(&[item("IN-7", "discarded", Some("2020-01-01T00:00:00Z"))]),
        PERSON,
    );
    assert_eq!(add(&mut p, "after", None).unwrap()["id"], "IN-8");
}

// Editing, discarding, restoring

#[test]
fn a_person_edits_an_open_item_and_no_one_edits_a_decided_one() {
    let mut p = project_with(
        inbox(&[
            item("IN-1", "created", None),
            item("IN-2", "discarded", Some("2026-11-24T10:00:00Z")),
        ]),
        empty_inbox(),
        PERSON,
    );
    let edited = edit(&mut p, "in-1", "Better words").unwrap();
    assert_eq!(edited["text"], "Better words");
    assert_eq!(edited["updated_by"], PERSON);
    assert_ne!(edited["updated_at"], "2026-11-24T09:00:00Z");
    let refused = edit(&mut p, "IN-2", "x").unwrap_err();
    assert!(
        matches!(&refused, Error::Refused(m) if m.contains("IN-2 is discarded")),
        "{refused}"
    );
    let mut agent = as_actor(p, AGENT);
    assert!(matches!(
        edit(&mut agent, "IN-1", "x"),
        Err(Error::Refused(_))
    ));
}

#[test]
fn a_discard_needs_a_reason_and_an_open_item_by_anyone() {
    let mut p = project_with(
        inbox(&[item("IN-1", "created", None), item("IN-2", "created", None)]),
        empty_inbox(),
        AGENT,
    );
    assert!(matches!(
        discard(&mut p, "IN-1", " "),
        Err(Error::Invalid(_))
    ));
    let discarded = discard(&mut p, "IN-1", "  A duplicate of ATM-12  ").unwrap();
    assert_eq!(discarded["state"], "discarded");
    assert_eq!(discarded["reason"], "A duplicate of ATM-12");
    assert_eq!(
        discarded["decided_by"], AGENT,
        "an agent, on the user's word in the triage"
    );
    assert!(discarded["decided_at"].is_string());
    let again = discard(&mut p, "IN-1", "again").unwrap_err();
    assert!(matches!(again, Error::Refused(_)));
}

#[test]
fn a_person_restores_a_discarded_item_which_forgets_its_reason() {
    let mut p = project_with(
        inbox(&[item("IN-1", "created", None)]),
        empty_inbox(),
        PERSON,
    );
    discard(&mut p, "IN-1", "not now").unwrap();
    let mut agent = as_actor(p, AGENT);
    assert!(matches!(
        restore(&mut agent, "IN-1"),
        Err(Error::Refused(_))
    ));
    let mut p = as_actor(agent, PERSON);
    let back = restore(&mut p, "IN-1").unwrap();
    assert_eq!(back["state"], "created");
    for gone in ["reason", "decided_at", "decided_by"] {
        assert!(back.get(gone).is_none(), "{gone}");
    }
    // Only a discarded item comes back
    let refused = restore(&mut p, "IN-1").unwrap_err();
    assert!(
        matches!(&refused, Error::Refused(m) if m.contains("only a discarded item")),
        "{refused}"
    );
}

// The page's requests (ATM-761)

#[test]
fn a_decision_discards_with_its_reason_or_restores_without_one() {
    let decision = |decision, reason: Option<&str>| ItemDecision {
        decision,
        reason: reason.map(String::from),
    };
    let mut p = project_with(
        inbox(&[item("IN-1", "created", None)]),
        empty_inbox(),
        PERSON,
    );
    for wrong in [
        decision(ItemDecisionKind::Discarded, None),
        decision(ItemDecisionKind::Restored, Some("why")),
    ] {
        assert!(
            matches!(decide(&mut p, "IN-1", &wrong), Err(Error::Invalid(_))),
            "{wrong:?}"
        );
    }
    let gone = decide(
        &mut p,
        "IN-1",
        &decision(ItemDecisionKind::Discarded, Some("Done already")),
    )
    .unwrap();
    assert_eq!(
        (gone["state"].as_str(), gone["reason"].as_str()),
        (Some("discarded"), Some("Done already"))
    );
    let back = decide(&mut p, "IN-1", &decision(ItemDecisionKind::Restored, None)).unwrap();
    assert_eq!(back["state"], "created");
    // A restore is a person's, as restore() is
    let mut agent = as_actor(p, AGENT);
    decide(
        &mut agent,
        "IN-1",
        &decision(ItemDecisionKind::Discarded, Some("x")),
    )
    .unwrap();
    assert!(matches!(
        decide(
            &mut agent,
            "IN-1",
            &decision(ItemDecisionKind::Restored, None)
        ),
        Err(Error::Refused(_))
    ));
}

#[test]
fn the_page_s_requests_take_their_fields_and_no_other_and_no_injection() {
    let parsed = |v: Value| serde_json::from_value::<ItemDecision>(v);
    assert!(parsed(json!({"decision": "discarded", "reason": "x"})).is_ok());
    assert!(parsed(json!({"decision": "restored"})).is_ok());
    for refused in [
        json!({"decision": "injected"}),
        json!({"decision": "discarded", "reason": "x", "by": "claude:a"}),
        json!({}),
    ] {
        assert!(parsed(refused.clone()).is_err(), "{refused}");
    }
    assert!(serde_json::from_value::<NewItem>(json!({"text": "x", "state": "injected"})).is_err());
    assert!(serde_json::from_value::<ItemEdit>(json!({"text": "x", "id": "IN-9"})).is_err());
}

#[test]
fn a_listing_is_named_by_its_state_the_open_ones_without_one() {
    for (state, listing) in [
        (None, Listing::Open),
        (Some("created"), Listing::Open),
        (Some("discarded"), Listing::In(InboxState::Discarded)),
        (Some("injected"), Listing::In(InboxState::Injected)),
        (Some("all"), Listing::All),
    ] {
        assert_eq!(listing_of(state).unwrap(), listing, "{state:?}");
    }
    assert!(matches!(listing_of(Some("open")), Err(Error::Invalid(_))));
}

// Injecting

#[test]
fn an_injection_links_the_item_and_its_tasks_both_ways_and_is_final() {
    let mut p = project_with(
        inbox(&[item("IN-1", "created", None)]),
        empty_inbox(),
        AGENT,
    );
    let injected = inject(
        &mut p,
        "IN-1",
        &["T-2".into(), "T-1".into(), "T-2".into()],
        None,
    )
    .unwrap();
    assert_eq!(injected["state"], "injected");
    assert_eq!(
        injected["tasks"],
        json!(["T-1", "T-2"]),
        "each once, read from their from, in the project's order"
    );
    assert_eq!(injected["decided_by"], AGENT);
    for id in ["T-1", "T-2"] {
        assert_eq!(
            json!(p.store().get_task(&tid(id)).unwrap().unwrap())["from"],
            json!(["IN-1"]),
            "{id}"
        );
    }
    // Final: no other move
    for refused in [
        discard(&mut p, "IN-1", "x").unwrap_err(),
        inject(&mut p, "IN-1", &["T-1".into()], None).unwrap_err(),
    ] {
        assert!(matches!(refused, Error::Refused(_)));
    }
    let mut person = as_actor(p, PERSON);
    assert!(matches!(
        restore(&mut person, "IN-1"),
        Err(Error::Refused(_))
    ));
    assert!(matches!(
        edit(&mut person, "IN-1", "x"),
        Err(Error::Refused(_))
    ));
}

/// The inbox's task views (the Inbox page's cards, ATM-1172) derive what each item became, as its tasks are now; an
/// item no task names derives none, and the tasks' own views never do
#[test]
fn an_items_view_derives_the_tasks_made_from_it() {
    let mut p = project_with(
        inbox(&[item("IN-1", "created", None), item("IN-2", "created", None)]),
        empty_inbox(),
        AGENT,
    );
    inject(&mut p, "IN-1", &["T-1".into()], None).unwrap();
    let tasks = crate::query::task_views(&p, &crate::query::Filters::default()).unwrap();
    assert!(tasks.iter().all(|v| v.derived.made_into.is_none()));
    let inbox = p.on_collection(Collection::Inbox).unwrap();
    let views = crate::query::task_views(&inbox, &crate::query::Filters::default()).unwrap();
    let made = |number: u64| {
        let view = views
            .iter()
            .find(|v| v.task.number() == Some(number))
            .unwrap();
        json!(view.derived)["made_into"].clone()
    };
    assert_eq!(made(1)[0]["key"], "T-1");
    assert_eq!(made(1)[0]["found"], true);
    assert_eq!(made(2), Value::Null);
}

#[test]
fn a_task_made_from_two_items_names_both() {
    let mut p = project_with(
        inbox(&[item("IN-1", "created", None), item("IN-2", "created", None)]),
        empty_inbox(),
        PERSON,
    );
    inject(&mut p, "IN-1", &["T-1".into()], None).unwrap();
    inject(&mut p, "IN-2", &["T-1".into()], None).unwrap();
    assert_eq!(
        json!(p.store().get_task(&tid("T-1")).unwrap().unwrap())["from"],
        json!(["IN-1", "IN-2"])
    );
}

#[test]
fn an_injection_names_working_tasks_that_exist_and_at_least_one() {
    let mut p = project_with(
        inbox(&[item("IN-1", "created", None)]),
        empty_inbox(),
        PERSON,
    );
    assert!(matches!(
        inject(&mut p, "IN-1", &[], None),
        Err(Error::Invalid(_))
    ));
    assert!(
        inject(&mut p, "IN-1", &["T-9".into()], None).is_err(),
        "no such task"
    );
    let archived = inject(&mut p, "IN-1", &["T-0".into()], None).unwrap_err();
    assert!(archived.to_string().contains("archive"), "{archived}");
    // Given IDs already, as the app gives them: checked again
    let item = item_reference("IN-1").unwrap();
    let unknown = super::inject(&mut p, &item, &[tid("T-9")], None).unwrap_err();
    assert!(matches!(unknown, Error::NotFound(_)), "{unknown}");
    let archived = super::inject(&mut p, &item, &[tid("T-0")], None).unwrap_err();
    assert!(archived.to_string().contains("archive"), "{archived}");
    // Nothing changed by the refusals
    assert_eq!(show(&p, "IN-1").unwrap()["state"], "created");
    assert!(
        json!(p.store().get_task(&tid("T-1")).unwrap().unwrap())
            .get("from")
            .is_none()
    );
}

// Reading

#[test]
fn a_listing_gives_the_open_items_by_default_newest_first_with_the_counts_by_state() {
    let p = project_with(
        inbox(&[
            item("IN-1", "created", None),
            item("IN-2", "discarded", Some("2026-11-24T10:00:00Z")),
            item("IN-3", "created", None),
            item("IN-4", "injected", Some("2026-11-24T10:00:00Z")),
        ]),
        inbox(&[item("IN-9", "discarded", Some("2020-01-01T00:00:00Z"))]),
        PERSON,
    );
    let open = list(&p, Listing::Open, false).unwrap();
    assert_eq!(ids(&open), ["IN-3", "IN-1"]);
    assert_eq!((open.created, open.discarded, open.injected), (2, 1, 1));
    assert_eq!(
        ids(&list(&p, Listing::In(InboxState::Discarded), false).unwrap()),
        ["IN-2"]
    );
    assert_eq!(
        ids(&list(&p, Listing::All, false).unwrap()),
        ["IN-4", "IN-3", "IN-2", "IN-1"]
    );
    assert_eq!(ids(&list(&p, Listing::All, true).unwrap()), ["IN-9"]);
    assert_eq!(open_count(&p).unwrap(), 2);
}

#[test]
fn an_item_is_shown_from_the_inbox_or_else_its_archive() {
    let p = project_with(
        inbox(&[item("IN-1", "created", None)]),
        inbox(&[item("IN-9", "discarded", Some("2020-01-01T00:00:00Z"))]),
        PERSON,
    );
    assert_eq!(show(&p, "IN-1").unwrap()["state"], "created");
    assert_eq!(show(&p, "in-9").unwrap()["state"], "discarded");
    assert!(matches!(show(&p, "IN-5"), Err(Error::NotFound(_))));
    for bad in ["IN-0", "T-1", "", "IN-x"] {
        assert!(matches!(show(&p, bad), Err(Error::Invalid(_))), "{bad:?}");
    }
}

/// ATM-773: an injected item read back with what each of its tasks is now: a working one by its status's kind, an
/// archived one done (or skipped), one atm can't find said so; items with no tasks as they are. ATM-798: with the
/// task's sprint when it is in one
#[test]
fn an_injected_item_is_read_with_what_its_tasks_are_now() {
    let injected = item("IN-1", "injected", Some("2026-11-24T10:00:00Z"));
    // Its tasks are those whose `from` names it, archived ones too
    let store = MemoryStore::new(
        vec![
            task(
                json!({"id": "T-1", "name": "One", "status": "in_progress", "sprint": "S1", "from": ["IN-1"]}),
            ),
            task(json!({"id": "T-2", "name": "Two", "status": "todo", "sprint": "", "from": ["IN-1"]})),
            task(json!({"id": "T-3", "name": "Other", "status": "todo", "from": ["IN-2"]})),
        ],
        vec![
            task(json!({"id": "T-0", "name": "Old", "status": "done", "sprint": "S0", "from": ["IN-1"]})),
            task(json!({"id": "T-5", "name": "Dropped", "status": "skipped", "from": ["IN-1"]})),
        ],
        &serde_json::Map::new(),
    )
    .unwrap()
    .with_inbox(
        read(inbox(&[
            injected,
            item("IN-2", "injected", Some("2026-11-24T10:00:00Z")),
            item("IN-3", "created", None),
        ])),
        Inbox::empty(),
    );
    let p = MemoryRuntime::of(store)
        .open("p1")
        .with_actor(Some(AGENT.into()));
    let shown = show(&p, "IN-1").unwrap();
    assert_eq!(shown["tasks"], json!(["T-1", "T-2", "T-0", "T-5"]));
    assert_eq!(
        shown["task_states"],
        json!([
            // Its sprint when it is in one (ATM-798), an empty one none
            {"key": "T-1", "found": true, "name": "One", "status": "in_progress", "kind": "active", "archived": false,
             "sprint": "S1"},
            {"key": "T-2", "found": true, "name": "Two", "status": "todo", "kind": "todo", "archived": false},
            {"key": "T-0", "found": true, "name": "Old", "status": "done", "kind": "done", "archived": true,
             "sprint": "S0"},
            {"key": "T-5", "found": true, "name": "Dropped", "status": "skipped", "kind": "skipped", "archived": true},
        ])
    );
    // The listing's answer has them too; an item of no tasks none
    let all = list(&p, Listing::All, false).unwrap();
    assert_eq!(json!(all.items[2])["task_states"], shown["task_states"]);
    assert_eq!(all.items[0].task_states, None);
    assert!(show(&p, "IN-3").unwrap().get("task_states").is_none());
    // Another item's task is its own
    assert_eq!(show(&p, "IN-2").unwrap()["tasks"], json!(["T-3"]));
}

/// ATM-773: `--mine`, the items one actor added from one project (another's inbox), or its own project's
#[test]
fn the_items_one_added_are_those_by_it_from_its_project_with_the_counts_kept() {
    let from = |id: &str, by: &str, project: Option<&str>| {
        let mut i = item(id, "created", None);
        i["created_by"] = json!(by);
        if let Some(project) = project {
            i["from_project"] = json!(project);
        }
        i
    };
    let p = project_with(
        inbox(&[
            from("IN-1", AGENT, Some("LFB")),
            from("IN-2", "claude:other", Some("LFB")),
            from("IN-3", AGENT, Some("CMD")),
            from("IN-4", PERSON, None),
            from("IN-5", AGENT, Some("LFB")),
        ]),
        empty_inbox(),
        PERSON,
    );
    let all = || list(&p, Listing::All, false).unwrap();
    let lfb = project_named("LFB");
    let by = |who: &str, from: Option<&ProjectReference>| {
        added_by(all(), &atm_common::Actor::named(who), from)
    };
    let mine = by(AGENT, Some(&lfb));
    assert_eq!(ids(&mine), ["IN-5", "IN-1"]);
    assert_eq!(mine.created, 5, "the counts stay the whole inbox's");
    assert_eq!(ids(&by(PERSON, None)), ["IN-4"]);
    assert_eq!(
        ids(&by(AGENT, None)),
        Vec::<String>::new(),
        "none of its own project's"
    );
    assert_eq!(ids(&by("claude:none", Some(&lfb))), Vec::<String>::new());
}

// Archiving

#[test]
fn archiving_moves_decided_items_older_than_the_days_kept_never_open_ones() {
    let mut p = project_with(
        inbox(&[
            item("IN-1", "created", None),
            item("IN-2", "discarded", Some("2020-01-01T00:00:00Z")),
            item("IN-3", "injected", Some("2020-01-02T00:00:00Z")),
            item("IN-4", "discarded", Some(&NOW.to_string())),
            // Decided seven days before now to the second: kept, as the tasks' archive keeps them
            item(
                "IN-5",
                "discarded",
                Some(&(NOW - Duration::from_secs(7 * 86_400 - 1)).to_string()),
            ),
        ]),
        empty_inbox(),
        PERSON,
    );
    assert_eq!(archive(&mut p, Some(7.0)).unwrap(), ["IN-2", "IN-3"]);
    assert_eq!(
        ids(&list(&p, Listing::All, false).unwrap()),
        ["IN-5", "IN-4", "IN-1"]
    );
    assert_eq!(
        ids(&list(&p, Listing::All, true).unwrap()),
        ["IN-3", "IN-2"]
    );
    // Nothing left to move: nothing changes
    assert_eq!(archive(&mut p, Some(7.0)).unwrap(), Vec::<String>::new());
    // With no days kept, the recent decided ones go too; the open one never
    assert_eq!(archive(&mut p, Some(0.0)).unwrap(), ["IN-4", "IN-5"]);
    assert_eq!(ids(&list(&p, Listing::All, false).unwrap()), ["IN-1"]);
}

#[test]
fn unarchiving_brings_items_back_as_they_were_and_refuses_one_the_archive_doesn_t_hold() {
    let mut p = project_with(
        empty_inbox(),
        inbox(&[
            item("IN-2", "discarded", Some("2020-01-01T00:00:00Z")),
            item("IN-3", "injected", Some("2020-01-01T00:00:00Z")),
        ]),
        PERSON,
    );
    assert!(matches!(
        unarchive(&mut p, &refs(&["IN-2", "IN-5"])),
        Err(Error::NotFound(_))
    ));
    assert_eq!(
        ids(&list(&p, Listing::All, true).unwrap()),
        ["IN-3", "IN-2"],
        "nothing moved"
    );
    assert_eq!(unarchive(&mut p, &refs(&["in-2"])).unwrap(), ["IN-2"]);
    assert_eq!(show(&p, "IN-2").unwrap()["state"], "discarded");
    assert_eq!(ids(&list(&p, Listing::All, false).unwrap()), ["IN-2"]);
    // The next item is numbered past both, IN-3 still in the archive
    assert_eq!(add(&mut p, "new", None).unwrap()["id"], "IN-4");
}

#[test]
fn a_new_item_never_takes_an_archived_item_s_number_whatever_the_inbox_s_next_says() {
    // An inbox whose `next` fell behind (edited by hand, or a merge): IN-1 to IN-3 are in the archive
    let mut p = project_with(
        json!({"version": 1, "next": 1, "items": []}),
        inbox(&[
            item("IN-1", "discarded", Some("2020-01-01T00:00:00Z")),
            item("IN-3", "injected", Some("2020-01-01T00:00:00Z")),
        ]),
        PERSON,
    );
    assert_eq!(add(&mut p, "new", None).unwrap()["id"], "IN-4");
}

#[test]
fn a_reference_that_names_no_item_is_refused_as_typed() {
    for bad in ["T-1", "IN-", "AB-IN-3", ""] {
        assert_eq!(
            item_reference(bad).unwrap_err().to_string(),
            format!("{bad:?} is no inbox item (KEY-IN-<n>, or IN-<n>)")
        );
    }
    let mut p = empty(PERSON);
    assert!(matches!(edit(&mut p, "T-1", "x"), Err(Error::Invalid(_))));
    assert_eq!(item_reference(" atm-in-3 ").unwrap().number, 3);
}

#[test]
fn an_unknown_item_is_named_whatever_the_move() {
    let mut p = empty(PERSON);
    for error in [
        edit(&mut p, "IN-4", "x").unwrap_err(),
        discard(&mut p, "IN-4", "x").unwrap_err(),
        restore(&mut p, "IN-4").unwrap_err(),
        inject(&mut p, "IN-4", &["T-1".into()], None).unwrap_err(),
        reply(&mut p, "IN-4", ReplyKind::Note, None, "x", None).unwrap_err(),
    ] {
        assert!(
            matches!(&error, Error::NotFound(m) if m == "no inbox item IN-4"),
            "{error}"
        );
    }
}

// Replies (ATM-810, docs/inbox-replies-design.md §2–§3)

/// An inbox of one item in `state`, added by `by` (from `from`, another project, when given)
fn one_item(state: &str, by: &str, from: Option<&str>, actor: &str) -> Project {
    let mut it = item(
        "IN-1",
        state,
        (state != "created").then_some("2026-11-24T10:00:00Z"),
    );
    it["created_by"] = json!(by);
    if let Some(from) = from {
        it["from_project"] = json!(from);
    }
    project_with(inbox(&[it]), empty_inbox(), actor)
}

#[test]
fn a_thread_note_question_answer_numbered_and_its_open_questions_derived() {
    let mut p = one_item("created", PERSON, None, AGENT);
    let note = reply(&mut p, "in-1", ReplyKind::Note, None, " One task. ", None).unwrap();
    assert_eq!(note.id, "r1");
    assert_eq!(note.kind, ReplyKind::Note);
    assert_eq!(note.body, "One task.");
    assert_eq!(note.by, AGENT);
    assert_eq!((note.answers, note.from_project), (None, None));
    let question = reply(
        &mut p,
        "IN-1",
        ReplyKind::Question,
        None,
        "Which board?",
        None,
    )
    .unwrap();
    assert_eq!(question.id, "r2");
    let shown = show(&p, "IN-1").unwrap();
    assert_eq!(shown["open_questions"], json!(["r2"]));
    assert_eq!(shown["waiting_on_requester"], true);
    assert_eq!(shown["replies"][1]["open"], true);
    assert!(
        shown["replies"][0].get("open").is_none(),
        "only a question is open or not"
    );
    // The requester answers
    let mut requester = as_actor(p, PERSON);
    let answer = reply(
        &mut requester,
        "IN-1",
        ReplyKind::Answer,
        Some("r2"),
        "All's.",
        None,
    )
    .unwrap();
    assert_eq!(
        (
            answer.id.as_str(),
            answer.answers.as_ref().map(ReplyId::as_str)
        ),
        ("r3", Some("r2"))
    );
    let shown = show(&requester, "IN-1").unwrap();
    assert_eq!(shown["open_questions"], json!([]));
    assert_eq!(shown["waiting_on_requester"], false);
    assert_eq!(shown["replies"][1]["open"], false);
    // Stored as its task's conversation, without what is derived
    let stored = &stored_items(&requester)[0];
    assert_eq!(
        stored["comments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (&c["id"], &c["issue"]))
            .collect::<Vec<_>>(),
        [
            (&json!("c1"), &Value::Null),
            (&json!("c2"), &json!(true)),
            (&json!("c3"), &json!(false))
        ]
    );
    assert!(stored.get("open_questions").is_none() && stored.get("replies").is_none());
    assert_eq!(listed_open(&requester), ["IN-1"]);
}

fn listed_open(p: &Project) -> Vec<String> {
    ids(&list(p, Listing::Open, false).unwrap())
}

/// A case of who may reply: (state, requester, `from_project`, actor, kind, answers, from) → allowed
type ReplyCase<'a> = (
    &'a str,
    &'a str,
    Option<&'a str>,
    &'a str,
    ReplyKind,
    Option<&'a str>,
    Option<&'a str>,
    bool,
);

#[allow(clippy::too_many_lines)] // reason: one table, a row per case
#[test]
fn who_may_reply_and_when_as_the_design_says() {
    // Asked by a person of the project, as each case's project is opened
    let question_first = |p: &mut Project| {
        reply(p, "IN-1", ReplyKind::Question, None, "?", None).unwrap();
    };
    let cases: [ReplyCase; 13] = [
        // Notes: anyone of the project, any state
        (
            "created",
            PERSON,
            None,
            AGENT,
            ReplyKind::Note,
            None,
            None,
            true,
        ),
        (
            "injected",
            PERSON,
            None,
            PERSON,
            ReplyKind::Note,
            None,
            None,
            true,
        ),
        (
            "discarded",
            PERSON,
            None,
            AGENT,
            ReplyKind::Note,
            None,
            None,
            true,
        ),
        // Questions: anyone of the project, while open only
        (
            "created",
            PERSON,
            None,
            AGENT,
            ReplyKind::Question,
            None,
            None,
            true,
        ),
        (
            "injected",
            PERSON,
            None,
            PERSON,
            ReplyKind::Question,
            None,
            None,
            false,
        ),
        // Answers here: the requester or a person; not another agent
        (
            "created",
            PERSON,
            None,
            PERSON,
            ReplyKind::Answer,
            Some("r1"),
            None,
            true,
        ),
        (
            "created",
            PERSON,
            None,
            "Ana",
            ReplyKind::Answer,
            Some("r1"),
            None,
            true,
        ),
        (
            "created",
            PERSON,
            None,
            AGENT,
            ReplyKind::Answer,
            Some("r1"),
            None,
            false,
        ),
        (
            "injected",
            PERSON,
            None,
            PERSON,
            ReplyKind::Answer,
            Some("r1"),
            None,
            true,
        ),
        // From the project the item came from: anyone there answers; from another, no one; there, nothing but answers
        (
            "created",
            "claude:lfb1",
            Some("LFB"),
            "claude:lfb2",
            ReplyKind::Answer,
            Some("r1"),
            Some("lfb"),
            true,
        ),
        (
            "created",
            "claude:lfb1",
            Some("LFB"),
            "claude:cmd1",
            ReplyKind::Answer,
            Some("r1"),
            Some("CMD"),
            false,
        ),
        (
            "created",
            "claude:lfb1",
            Some("LFB"),
            "claude:lfb1",
            ReplyKind::Note,
            None,
            Some("LFB"),
            false,
        ),
        (
            "created",
            PERSON,
            None,
            "claude:lfb1",
            ReplyKind::Answer,
            Some("r1"),
            Some("LFB"),
            false,
        ),
    ];
    for (state, requester, came_from, actor, kind, answers, from, allowed) in cases {
        let mut p = one_item("created", requester, came_from, PERSON);
        if answers.is_some() {
            question_first(&mut p);
        }
        if state != "created" {
            set_state(&mut p, state);
        }
        let mut p = as_actor(p, actor);
        let result = reply(&mut p, "IN-1", kind, answers, "text", from);
        assert_eq!(
            result.is_ok(),
            allowed,
            "{state} by {requester} from {came_from:?}: {actor} {kind:?} from {from:?}: {result:?}"
        );
        if let Err(error) = result {
            assert!(matches!(error, Error::Refused(_)), "{error}");
        }
    }
}

/// The project's one item moved to `state` by its decision
fn set_state(p: &mut Project, state: &str) {
    let item = item_reference("IN-1").unwrap();
    match state {
        "discarded" => super::discard(p, &item, "no").map(drop),
        "injected" => super::inject(p, &item, &[tid("T-1")], None).map(drop),
        other => panic!("no decision leaves an item {other}"),
    }
    .unwrap();
}

#[test]
fn a_reply_is_checked_its_question_must_exist_and_a_thread_has_a_limit() {
    let mut p = one_item("created", PERSON, None, PERSON);
    for (kind, answers, body) in [
        (ReplyKind::Note, None, "  "),
        (ReplyKind::Answer, None, "x"),
        (ReplyKind::Answer, Some(" "), "x"),
        (ReplyKind::Note, Some("r1"), "x"),
        (ReplyKind::Question, Some("r1"), "x"),
    ] {
        assert!(
            matches!(
                reply(&mut p, "IN-1", kind, answers, body, None),
                Err(Error::Invalid(_))
            ),
            "{kind:?} {answers:?} {body:?}"
        );
    }
    assert!(matches!(
        reply(
            &mut p,
            "IN-1",
            ReplyKind::Note,
            None,
            &"x".repeat(20_001),
            None
        ),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        reply(&mut p, "IN-1", ReplyKind::Note, None, "x", Some(" ")),
        Err(Error::Invalid(_))
    ));
    // An answer to a question the item hasn't, or to a note
    reply(&mut p, "IN-1", ReplyKind::Note, None, "a note", None).unwrap();
    for question in ["r9", "r1"] {
        assert!(
            matches!(
                reply(&mut p, "IN-1", ReplyKind::Answer, Some(question), "x", None),
                Err(Error::NotFound(_))
            ),
            "{question}"
        );
    }
    // Full: 200 replies, then no more (a note on inject neither)
    for _ in 1..MAX_REPLIES {
        reply(&mut p, "IN-1", ReplyKind::Note, None, "n", None).unwrap();
    }
    assert!(matches!(
        reply(&mut p, "IN-1", ReplyKind::Note, None, "one too many", None),
        Err(Error::Refused(_))
    ));
    assert!(matches!(
        inject(&mut p, "IN-1", &["T-1".into()], Some("why")),
        Err(Error::Refused(_))
    ));
    assert_eq!(
        show(&p, "IN-1").unwrap()["state"],
        "created",
        "nothing changed by the refusal"
    );
}

#[test]
fn inject_with_a_note_writes_the_decision_in_the_thread_in_the_same_change() {
    let mut p = one_item("created", PERSON, None, AGENT);
    reply(
        &mut p,
        "IN-1",
        ReplyKind::Question,
        None,
        "One task or two?",
        None,
    )
    .unwrap();
    let injected = inject(&mut p, "IN-1", &["T-1".into()], Some(" One task: T-1. ")).unwrap();
    assert_eq!(injected["state"], "injected");
    let note = &injected["replies"][1];
    assert_eq!(
        (note["id"].as_str(), note["kind"].as_str()),
        (Some("r2"), Some("note"))
    );
    assert_eq!(note["body"], "One task: T-1.");
    assert_eq!(note["by"], AGENT);
    // An empty note is refused before anything changes
    let mut other = one_item("created", PERSON, None, AGENT);
    assert!(matches!(
        inject(&mut other, "IN-1", &["T-1".into()], Some(" ")),
        Err(Error::Invalid(_))
    ));
    assert_eq!(show(&other, "IN-1").unwrap()["state"], "created");
}

#[test]
fn questions_waiting_counts_this_projects_own_open_items_with_an_open_question() {
    let with_question = |id: &str, state: &str, from: Option<&str>, answered: bool| {
        let mut it = item(
            id,
            state,
            (state != "created").then_some("2026-11-24T10:00:00Z"),
        );
        let mut replies = vec![json!({"id": "r1", "kind": "question", "body": "?"})];
        if answered {
            replies.push(json!({"id": "r2", "kind": "answer", "answers": "r1", "body": "!"}));
        }
        it["replies"] = json!(replies);
        if let Some(from) = from {
            it["from_project"] = json!(from);
        }
        it
    };
    let p = project_with(
        inbox(&[
            with_question("IN-1", "created", None, false),
            with_question("IN-2", "created", None, true),
            with_question("IN-3", "injected", None, false),
            with_question("IN-4", "created", Some("LFB"), false),
            item("IN-5", "created", None),
        ]),
        empty_inbox(),
        PERSON,
    );
    assert_eq!(questions_waiting(&p).unwrap(), 1, "IN-1 only");
}

// Asked of you (ATM-814, docs/inbox-replies-design.md §4)

#[test]
fn asked_in_lists_the_items_this_project_left_there_with_a_question_waiting_on_it() {
    let asking = |id: &str, from: Option<&str>, state: &str, answered: bool| {
        let mut it = item(
            id,
            state,
            (state != "created").then_some("2026-11-24T10:00:00Z"),
        );
        let mut replies = vec![json!({"id": "r1", "kind": "question", "body": "?"})];
        if answered {
            replies.push(json!({"id": "r2", "kind": "answer", "answers": "r1", "body": "!"}));
        }
        it["replies"] = json!(replies);
        if let Some(from) = from {
            it["from_project"] = json!(from);
        }
        it
    };
    let there = read(inbox(&[
        asking("IN-1", Some("LFB"), "created", false),
        asking("IN-2", Some("lfb"), "created", false),
        asking("IN-3", Some("LFB"), "created", true),
        asking("IN-4", Some("LFB"), "injected", false),
        asking("IN-5", Some("OTHER"), "created", false),
        asking("IN-6", None, "created", false),
        item("IN-7", "created", None),
    ]));
    let asked = asked_in("LFB", ("abcd1234", "ATM"), Some("ATM"), &there);
    // Waiting on LFB: open, from LFB (any case), its question unanswered
    assert_eq!(
        asked
            .iter()
            .map(|a| a["item"]["id"].as_str().unwrap_or_default())
            .collect::<Vec<_>>(),
        ["IN-1", "IN-2"]
    );
    assert_eq!(asked[0]["project"], "abcd1234");
    assert_eq!(asked[0]["project_name"], "ATM");
    // Named with the key of the project it is in (ATM-831)
    assert_eq!(asked[0]["item"]["key"], "ATM-IN-1");
    // With the thread as atm reads it
    assert_eq!(asked[0]["item"]["open_questions"], json!(["r1"]));
    assert_eq!(asked[0]["item"]["waiting_on_requester"], true);
    assert_eq!(
        asked_in("NONE", ("x", "X"), None, &there),
        Vec::<Value>::new()
    );
    assert_eq!(
        asked_in("LFB", ("x", "X"), None, &Inbox::empty()),
        Vec::<Value>::new()
    );
}

/// The task data of a project keyed `key` (`meta.id` its lowercase), its inbox of `items`
fn keyed(key: &str, items: &[Value]) -> MemoryStore {
    let meta = json!({"id": key.to_lowercase(), "key": key, "format": 2, "next_number": 1});
    MemoryStore::new(Vec::new(), Vec::new(), meta.as_object().unwrap())
        .unwrap()
        .with_inbox(read(inbox(items)), read(empty_inbox()))
}

/// An open item left by `from`, its question waiting on it
fn asking(id: &str, from: &str) -> Value {
    let mut it = item(id, "created", None);
    it["from_project"] = json!(from);
    it["replies"] = json!([{"id": "r1", "kind": "question", "body": "?"}]);
    it
}

/// ATM-919: across the other projects its atm's workspaces list, what they ask of this one, each from the project it
/// is in; none when nothing is asked or there are no others
#[test]
fn asked_of_and_asked_elsewhere_read_the_other_projects_its_atm_lists() {
    let fixture = crate::runtime::MemoryRuntime::of(keyed("LFB", &[asking("IN-1", "ATM")]))
        .listing(
            "default",
            "p2",
            keyed("ATM", &[asking("IN-1", "LFB"), asking("IN-2", "OTHER")]),
        )
        .listing(
            "work",
            "p3",
            keyed("WEB", &[asking("IN-4", "lfb"), asking("IN-5", "LFB")]),
        )
        .listing("work", "p4", keyed("DOC", &[]));
    let lfb = fixture.member("p1").project().unwrap();
    let asked: Vec<(String, String, String)> = asked_of(&lfb)
        .unwrap()
        .into_iter()
        .map(|a| {
            (
                a.project.to_string(),
                a.project_name.to_string(),
                ItemId::numbered(a.item.item.number()).to_string(),
            )
        })
        .collect();
    assert_eq!(
        asked,
        [
            ("atm".into(), "ATM".into(), "IN-1".into()),
            ("web".into(), "WEB".into(), "IN-4".into()),
            ("web".into(), "WEB".into(), "IN-5".into()),
        ]
    );
    assert_eq!(
        asked_elsewhere(&lfb).unwrap(),
        [(project_named("ATM"), 1), (project_named("WEB"), 2)]
    );
    // Its own inbox's questions aren't asked elsewhere; nothing asked of DOC
    let doc = fixture.workspaces();
    let doc = doc
        .get(&atm_common::WorkspaceId::parse("work").unwrap())
        .unwrap()
        .member(&atm_common::ProjectId::parse("p4").unwrap())
        .unwrap()
        .project()
        .unwrap();
    assert_eq!(asked_of(&doc).unwrap().len(), 0);
    assert_eq!(asked_elsewhere(&doc).unwrap(), []);
    // Alone: none
    let alone = crate::runtime::MemoryRuntime::of(keyed("LFB", &[]));
    assert_eq!(
        asked_of(&alone.member("p1").project().unwrap())
            .unwrap()
            .len(),
        0
    );
}

/// Another project without an ID isn't asked from: an answer there couldn't name it
#[test]
fn a_project_without_an_id_asks_nothing_of_this_one() {
    let unnamed = MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new())
        .unwrap()
        .with_inbox(read(inbox(&[asking("IN-1", "LFB")])), read(empty_inbox()));
    let fixture =
        crate::runtime::MemoryRuntime::of(keyed("LFB", &[])).listing("default", "p2", unnamed);
    assert_eq!(
        asked_of(&fixture.member("p1").project().unwrap())
            .unwrap()
            .len(),
        0
    );
}

// The page's reply (ATM-811, docs/inbox-replies-design.md §5)

#[test]
fn the_page_s_reply_takes_its_fields_and_no_other() {
    let parsed = |v: Value| serde_json::from_value::<ItemReply>(v);
    assert_eq!(
        parsed(json!({"kind": "answer", "body": "Yes.", "answers": "r1"})).unwrap(),
        ItemReply {
            kind: "answer".into(),
            body: "Yes.".into(),
            answers: Some("r1".into()),
        }
    );
    assert_eq!(
        parsed(json!({"kind": "note", "body": "x"}))
            .unwrap()
            .answers,
        None
    );
    for refused in [
        json!({"kind": "note"}),
        json!({"body": "x"}),
        json!({"kind": "note", "body": "x", "from_project": "LFB"}),
        json!({"kind": "note", "body": "x", "by": "claude:a"}),
        json!({"kind": 1, "body": "x"}),
    ] {
        assert!(parsed(refused.clone()).is_err(), "{refused}");
    }
}

#[test]
fn the_page_s_reply_is_a_reply_of_the_kind_named_as_the_one_acting_here() {
    let new = |kind: &str, answers: Option<&str>| ItemReply {
        kind: kind.into(),
        body: "Text".into(),
        answers: answers.map(Into::into),
    };
    let mut p = one_item("created", PERSON, Some("LFB"), PERSON);
    let question = reply_to(&mut p, "IN-1", &new("question", None)).unwrap();
    assert_eq!(
        (question.id.as_str(), question.kind),
        ("r1", ReplyKind::Question)
    );
    let answer = reply_to(&mut p, "IN-1", &new("answer", Some("r1"))).unwrap();
    assert_eq!(answer.answers.as_ref().map(ReplyId::as_str), Some("r1"));
    assert_eq!(
        answer.from_project, None,
        "the page answers from this project, never as the item's origin"
    );
    for (wrong, why) in [
        (new("comment", None), "no such kind"),
        (new("Note", None), "kinds are lowercase"),
        (new("answer", None), "an answer names its question"),
        (new("note", Some("r1")), "a note answers nothing"),
    ] {
        assert!(
            matches!(reply_to(&mut p, "IN-1", &wrong), Err(Error::Invalid(_))),
            "{why}"
        );
    }
    assert!(matches!(
        reply_to(&mut p, "IN-1", &new("answer", Some("r9"))),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        reply_to(&mut p, "IN-7", &new("note", None)),
        Err(Error::NotFound(_))
    ));
    set_state(&mut p, "discarded");
    assert!(matches!(
        reply_to(&mut p, "IN-1", &new("question", None)),
        Err(Error::Refused(_))
    ));
}
