use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use super::*;
use crate::runtime::MemoryRuntime;

/// The project's summary as it is served
fn served(project: &Project) -> Result<Value> {
    project_summary(project).map(|s| json!(s))
}

/// A sprint's numbers as they are served
fn numbers_served(sprint: &Sprint, own: &[Option<Kind>], now: Instant) -> Value {
    json!(sprint_numbers(sprint, own, now))
}

/// The summaries' now, in these tests: 2026-05-01T08:00:00Z
const NOW: Instant = Instant::from_unix_seconds(1_777_622_400);

/// `days` before [`NOW`]
fn days_ago(days: u64) -> Instant {
    NOW - std::time::Duration::from_secs(days * 86_400)
}

#[test]
fn the_tests_now_is_the_one_written() {
    assert_eq!(NOW.to_string(), "2026-05-01T08:00:00Z");
}

fn project(tasks: &Value, meta: &Value) -> Project {
    let list: Vec<Task> = tasks
        .as_array()
        .unwrap()
        .iter()
        .map(|t| serde_json::from_value::<atm_common::Task>(t.clone()).unwrap())
        .collect();
    in_memory(MemoryStore::new(list, Vec::new(), meta.as_object().unwrap()).unwrap())
}

/// The project of `store`, opened in an atm in memory at [`NOW`]
fn in_memory(store: MemoryStore) -> Project {
    MemoryRuntime::of(store).at(NOW).open("p1")
}

#[test]
fn counts_are_by_kind_and_skipped_tasks_count_as_neither() {
    let p = project(
        &json!([
            {"id": "T-1", "status": "done", "completed_at": "2026-01-01T00:00:00Z"},
            {"id": "T-2", "status": "skipped"},
            {"id": "T-3", "status": "todo", "name": "next one"},
            {"id": "T-4", "status": "blocked", "waiting_on": "user", "questions": ["q"]}
        ]),
        &json!({}),
    );
    let s = served(&p).unwrap();
    assert_eq!(
        (s["total"].clone(), s["done"].clone(), s["skipped"].clone()),
        (json!(4), json!(1), json!(1))
    );
    assert_eq!(s["percent"], json!(33));
    assert_eq!(s["next"], json!([{"id": "T-3", "name": "next one"}]));
    assert_eq!(s["needs_you"]["blocked_on_user"], json!(1));
    assert_eq!(s["board"]["blocked"]["cards"][0]["questions"], json!(1));
    assert_eq!(s["recent_sprints"], Value::Null);
    assert_eq!(s["stats"]["tasks"], json!(4));
}

/// The keys of a served object, in their order
fn keys(object: &Value) -> Vec<&str> {
    object
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

#[test]
fn the_summary_is_served_in_its_order() {
    let p = project(
        &json!([
            {"id": "T-1", "status": "todo", "with": "user", "dependencies": ["T-2"]},
            {"id": "T-2", "status": "in_progress", "started_at": "2026-04-30T08:00:00Z"},
            {"id": "T-3", "status": "blocked", "waiting_on": "user"},
            {"id": "T-4", "status": "done", "completed_at": "2026-05-01T07:00:00Z"},
            {"id": "T-5", "status": "in_review"}
        ]),
        &json!({"sprints": [{"id": "S1", "state": "active", "due": "2026-05-03"}]}),
    );
    let s = served(&p).unwrap();
    assert_eq!(
        keys(&s),
        [
            "total",
            "done",
            "skipped",
            "percent",
            "active_sprint",
            "recent_sprints",
            "agents_working",
            "working",
            "next",
            "last_done",
            "needs_you",
            "needs_you_by_scope",
            "needs_you_tasks",
            "needs_you_reviews",
            "git",
            "description",
            "key",
            "last_activity",
            "completions_14d",
            "board",
            "board_active_sprint",
            "stats",
            "progress",
            "inbox",
        ]
    );
    assert_eq!(
        keys(&s["active_sprint"]),
        [
            "id",
            "state",
            "due",
            "release",
            "done",
            "total",
            "percent",
            "days_left",
            "due_end",
            "goal"
        ]
    );
    assert_eq!(
        keys(&s["needs_you"]),
        ["review", "blocked_on_user", "together", "code_reviews"]
    );
    assert_eq!(keys(&s["last_done"]), ["id", "name", "completed_at"]);
    assert_eq!(keys(&s["git"]), ["branch", "pr"]);
    assert_eq!(keys(&s["stats"]), ["started", "tasks", "agent_minutes"]);
    assert_eq!(keys(&s["inbox"]), ["open", "questions"]);
    assert_eq!(
        keys(&s["board"]),
        ["todo", "active", "review", "blocked", "done"]
    );
    // Each column's card: the task's fields, then its column's
    let card = |column: &str| keys(&s["board"][column]["cards"][0]).join(" ");
    let task = "id name type sprint priority labels";
    assert_eq!(card("todo"), format!("{task} with_user waiting_for"));
    assert_eq!(card("active"), format!("{task} by since"));
    assert_eq!(card("review"), format!("{task} since"));
    assert_eq!(
        card("blocked"),
        format!("{task} since waiting_on questions")
    );
    assert_eq!(card("done"), format!("{task} completed_at"));
    assert_eq!(keys(&s["board"]["todo"]), ["count", "cards"]);
}

// ATM-832: All projects' board and List link a card's code review, as a project's cards do
#[test]
fn a_review_card_carries_its_code_review_and_no_other_card_does() {
    let p = project(
        &json!([
            {"id": "T-1", "status": "in_review", "code_reviews": [
                {"id": "r-1", "ref": "CR-1"}, {"id": "r-2", "ref": "CR-2"}
            ]},
            {"id": "T-2", "status": "in_review"},
            {"id": "T-3", "status": "done", "completed_at": "2026-01-01T00:00:00Z",
             "code_reviews": [{"id": "r-3", "ref": "CR-3"}]}
        ]),
        &json!({}),
    );
    let s = served(&p).unwrap();
    let cards = s["board"]["review"]["cards"].as_array().unwrap();
    let of = |id: &str| cards.iter().find(|c| c["id"] == id).unwrap();
    // The latest link, without a status here: this store has no reviews (another branch's, as a view says it)
    assert_eq!(of("T-1")["review"], json!({"id": "r-2", "ref": "CR-2"}));
    assert_eq!(of("T-2").get("review"), None);
    assert_eq!(s["board"]["done"]["cards"][0].get("review"), None);
}

/// ATM-606: a code review waiting on the user at the machine is one of what needs them, with its title and why
#[test]
fn a_code_review_waiting_on_the_user_needs_them() {
    use crate::reviews::test_support::{AGENT, in_progress, new_review, round_of_changes};
    let dir = atm_common::test_dir::TestDir::new();
    let tasks = json!({"tasks": [in_progress("T-1")]});
    dir.with_file(
        &format!("{}/tasks.json", atm_common::TASK_DIR),
        tasks.to_string(),
    );
    let mut p = MemoryRuntime::default()
        .listing_folder("default", "p1", dir.path())
        .open("p1")
        .with_actor(Some(AGENT.into()));
    // With no reviewers named, it waits on anyone but its author
    let mut review = new_review(&["T-1"], crate::reviews::Status::Waiting, Some(AGENT));
    review.data.reviewers.clear();
    crate::reviews::create(&mut p, review, &round_of_changes(AGENT)).unwrap();
    let s = served(&p).unwrap();
    assert_eq!(s["needs_you"]["code_reviews"], 1);
    let waiting = &s["needs_you_reviews"][0];
    assert_eq!(
        (waiting["title"].as_str(), waiting["why"].as_str()),
        (Some("The change"), Some("review"))
    );
}

#[test]
fn a_keys_format_project_gives_its_tasks_keys_and_a_legacy_one_does_not() {
    const SETUP: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8001";
    const LOGIN: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8002";
    const DRAFT: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8003";
    let keyed = project(
        &json!([
            {"id": SETUP, "number": 2, "key_final": true, "status": "done", "completed_at": "2026-01-01T00:00:00Z"},
            {"id": LOGIN, "number": 10, "key_final": true, "status": "todo"},
            {"id": DRAFT, "number": 11, "key_final": false, "status": "todo", "dependencies": [LOGIN]},
            {"id": "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8004", "number": 12, "status": "in_progress"},
            {"id": "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8005", "number": 13, "key_final": true, "status": "in_review"}
        ]),
        &json!({"format": 2, "key": "ATM", "next_number": 14}),
    );
    let s = served(&keyed).unwrap();
    // The project's own key (ATM-754: the app's tabs are titled by it)
    assert_eq!(s["key"], json!("ATM"));
    // Keys plain (ADR-009): no key_final carried, whatever the file still says
    let key_of = |v: &Value| (v["key"].clone(), v.get("key_final").cloned());
    assert_eq!(key_of(&s["last_done"]), (json!("ATM-2"), None));
    assert_eq!(key_of(&s["next"][0]), (json!("ATM-10"), None));
    assert_eq!(key_of(&s["needs_you_tasks"][0]), (json!("ATM-13"), None));
    let todo = &s["board"]["todo"]["cards"];
    let draft = todo
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == DRAFT)
        .unwrap();
    assert_eq!(key_of(draft), (json!("ATM-11"), None));
    assert_eq!(draft["waiting_for"], json!([LOGIN]));
    assert_eq!(draft["waiting_for_labels"], json!(["ATM-10"]));
    assert_eq!(
        key_of(&s["board"]["active"]["cards"][0]),
        (json!("ATM-12"), None)
    );

    let legacy = project(
        &json!([
            {"id": "T-1", "status": "done", "completed_at": "2026-01-01T00:00:00Z"},
            {"id": "T-2", "status": "todo", "dependencies": ["T-3"]},
            {"id": "T-3", "status": "todo"}
        ]),
        &json!({}),
    );
    let s = served(&legacy).unwrap();
    assert_eq!(s["key"], Value::Null);
    // An empty key is none
    let empty = project(&json!([]), &json!({"key": ""}));
    assert_eq!(served(&empty).unwrap()["key"], Value::Null);
    for entry in [
        &s["last_done"],
        &s["next"][0],
        &s["board"]["todo"]["cards"][1],
    ] {
        assert!(
            entry.get("key").is_none() && entry.get("key_final").is_none(),
            "{entry}"
        );
    }
    assert!(
        s["board"]["todo"]["cards"][1]
            .get("waiting_for_labels")
            .is_none()
    );
    assert_eq!(
        s["board"]["todo"]["cards"][1]["waiting_for"],
        json!(["T-3"])
    );
}

fn vocab(meta: &Value) -> Vocabulary {
    Vocabulary::of_info(&serde_json::from_value(meta.clone()).unwrap()).unwrap()
}

fn tasks(list: &Value) -> Vec<Task> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|t| serde_json::from_value::<atm_common::Task>(t.clone()).unwrap())
        .collect()
}

/// `hours` after 2026-01-01T00:00:00Z.
fn at(hours: u64) -> Instant {
    Instant::parse("2026-01-01T00:00:00Z").unwrap() + std::time::Duration::from_secs(hours * 3600)
}

#[test]
fn the_overall_percent_counts_done_of_the_unskipped_and_an_all_skipped_project_is_done() {
    for (list, expected) in [
        (json!([]), 0),
        (json!([{"id": "T-1", "status": "skipped"}]), 100),
        (
            json!([{"id": "T-1", "status": "done"}, {"id": "T-2", "status": "todo"}]),
            50,
        ),
        (
            json!([{"id": "T-1", "status": "done"}, {"id": "T-2", "status": "skipped"}]),
            100,
        ),
    ] {
        let s = served(&project(&list, &json!({}))).unwrap();
        assert_eq!(s["percent"], json!(expected), "{list}");
    }
}

/// The sprint a project's vocabulary makes of a `meta.sprints` entry
fn sprint(entry: &Value) -> Sprint {
    let meta = json!({"sprints": [entry]});
    Vocabulary::of_info(&serde_json::from_value(meta.clone()).unwrap())
        .unwrap()
        .sprints
        .remove(0)
}

#[test]
fn a_sprint_without_counted_tasks_is_complete() {
    let sprint = sprint(&json!({"id": "S", "state": "active"}));
    let numbers = numbers_served(&sprint, &[Some(Kind::Skipped)], NOW);
    assert_eq!(
        (
            numbers["done"].clone(),
            numbers["total"].clone(),
            numbers["percent"].clone()
        ),
        (json!(0), json!(0), json!(100))
    );
    let numbers = numbers_served(&sprint, &[Some(Kind::Done), Some(Kind::Todo), None], NOW);
    assert_eq!(numbers["percent"], json!(33));
}

#[test]
fn an_open_sprints_due_date_counts_its_days_from_now_a_closed_ones_doesnt() {
    // Due two days after the tests' day, wherever the local zone puts it (08:00 UTC is that day from UTC-8 to UTC+15)
    let open = sprint(&json!({"id": "S", "state": "active", "due": "2026-05-03"}));
    let numbers = numbers_served(&open, &[], NOW);
    assert_eq!(numbers["days_left"], json!(2));
    assert!(
        numbers["due_end"]
            .as_str()
            .is_some_and(|e| e.starts_with("2026-05-0"))
    );
    let later = numbers_served(&open, &[], NOW + std::time::Duration::from_hours(3 * 24));
    assert_eq!(later["days_left"], json!(-1));
    let closed = sprint(&json!({"id": "S", "state": "closed", "due": "2026-05-03"}));
    let numbers = numbers_served(&closed, &[], NOW);
    assert!(numbers.get("days_left").is_none() && numbers.get("due_end").is_none());
}

#[test]
fn the_recent_sprints_are_the_open_ones_with_tasks_then_the_latest_closed_up_to_four() {
    let meta = json!({"sprints": [
        {"id": "C1", "state": "closed", "end": "2026-01-01T00:00:00Z"},
        {"id": "C2", "state": "closed", "end": "2026-03-01T00:00:00Z"},
        {"id": "C3", "state": "closed", "end": "2026-02-01T00:00:00Z"},
        {"id": "Empty"},
        {"id": "Now", "state": "active"},
        {"id": "P1"}
    ]});
    let v = vocab(&meta);
    let list = tasks(&json!([
        {"sprint": "C1", "status": "done"}, {"sprint": "C2", "status": "done"},
        {"sprint": "C3", "status": "done"}, {"sprint": "Now", "status": "todo"},
        {"sprint": "P1", "status": "todo"}
    ]));
    let refs: Vec<&Task> = list.iter().collect();
    let kinds: Vec<Option<Kind>> = refs.iter().map(|t| t.kind(&v)).collect();
    let ids: Vec<String> = recent_sprints(&v, &refs, &kinds, NOW)
        .unwrap()
        .into_iter()
        .map(|s| s.id.to_string())
        .collect();
    // in the project's order; an empty sprint is left out; C1 ended first and has no room
    assert_eq!(ids, ["C2", "C3", "Now", "P1"]);
    // None without sprints
    assert_eq!(recent_sprints(&vocab(&json!({})), &refs, &kinds, NOW), None);
}

#[test]
fn agent_time_merges_an_agents_overlapping_work_and_adds_up_parallel_agents() {
    let v = vocab(&json!({}));
    let done = |by: Option<&str>, from: u64, to: u64| {
        let mut t = json!({"status": "done", "started_at": at(from), "completed_at": at(to)});
        if let Some(by) = by {
            t["started_by"] = json!(by);
        }
        t
    };
    let minutes = |list: Value| {
        let list = tasks(&list);
        let refs: Vec<&Task> = list.iter().collect();
        agent_minutes(&v, &refs, Instant::EPOCH)
    };
    // one agent on two overlapping tasks: 0-3h once
    assert_eq!(
        minutes(json!([
            done(Some("claude:a"), 0, 2),
            done(Some("claude:a"), 1, 3)
        ])),
        180
    );
    // one inside the other
    assert_eq!(
        minutes(json!([
            done(Some("claude:a"), 0, 4),
            done(Some("claude:a"), 1, 2)
        ])),
        240
    );
    // two agents at once add up
    assert_eq!(
        minutes(json!([
            done(Some("claude:a"), 0, 2),
            done(Some("claude:b"), 0, 2)
        ])),
        240
    );
    // unattributed work (before v4) is each its own; a person's isn't agent time
    assert_eq!(
        minutes(json!([
            done(None, 0, 1),
            done(None, 0, 1),
            done(Some("Hakan"), 0, 5)
        ])),
        120
    );
    assert_eq!(minutes(json!([])), 0);
}

#[test]
fn the_git_line_is_the_highest_pr_with_a_web_address_and_merged_once_its_tasks_are() {
    let p = project(
        &json!([
            {"id": "T-1", "status": "done", "pr": {"number": 3, "url": "https://x/3"}, "merged_at": "M"},
            {"id": "T-2", "status": "done", "pr": {"number": 7, "url": "javascript:alert(1)"}},
            {"id": "T-3", "status": "done", "pr": {"number": 7, "url": "https://x/7"}},
            {"id": "T-4", "status": "done", "pr": {"number": "9"}},
            {"id": "T-5", "status": "done", "pr": "not one"}
        ]),
        &json!({}),
    );
    let s = served(&p).unwrap();
    assert_eq!(
        s["git"]["pr"],
        json!({"number": 7, "url": "https://x/7", "state": "open"})
    );
    let none = served(&project(&json!([]), &json!({}))).unwrap();
    assert_eq!(none["git"]["pr"], Value::Null);
    let merged = served(&project(
        &json!([{"id": "T-1", "status": "done", "pr": {"number": 5, "url": "https://x/5"},
            "merged_at": "2026-01-01T00:00:00Z"}]),
        &json!({}),
    ))
    .unwrap();
    assert_eq!(merged["git"]["pr"]["state"], "merged");
}

/// With task keys: two to-dos waiting alike are ordered by number, and what they wait on is labeled by its key, an
/// archived task's too (one skipped there isn't done); the last day's finished tasks newest first
#[test]
fn waiting_to_dos_go_by_number_labeled_by_keys_and_the_finished_newest_first() {
    const SKIPPED: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8003";
    let task = |id: &str, number: u64, extra: Value| {
        let mut t =
            json!({"id": format!("0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f80{id}"), "number": number});
        t.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        serde_json::from_value::<Task>(t).unwrap()
    };
    let waiting = json!({"status": "todo", "dependencies": [SKIPPED]});
    let store = MemoryStore::new(
        vec![
            task("21", 21, waiting.clone()),
            task("20", 20, waiting),
            // Waiting on another project's task that can't be found
            task(
                "22",
                22,
                json!({"status": "todo", "dependencies": ["other-p:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8099"]}),
            ),
            task(
                "30",
                30,
                json!({"status": "done", "completed_at": "2026-04-30T12:00:00Z"}),
            ),
            task(
                "31",
                31,
                json!({"status": "done", "completed_at": "2026-05-01T07:00:00Z"}),
            ),
            task("32", 32, json!({"status": "done"})),
        ],
        vec![task("03", 3, json!({"status": "skipped"}))],
        json!({"format": 2, "key": "ATM", "next_number": 40})
            .as_object()
            .unwrap(),
    )
    .unwrap();
    let s = served(&in_memory(store)).unwrap();
    let column = |name: &str| -> Vec<Value> {
        s["board"][name]["cards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["key"].clone())
            .collect()
    };
    assert_eq!(
        column("todo"),
        [json!("ATM-20"), json!("ATM-21"), json!("ATM-22")]
    );
    assert_eq!(
        s["board"]["todo"]["cards"][0]["waiting_for_labels"],
        json!(["ATM-3"])
    );
    // Its project's ID and the UUID's first 8 characters
    assert_eq!(
        s["board"]["todo"]["cards"][2]["waiting_for_labels"],
        json!(["other-p:0193a5b2"])
    );
    // The last day's only: one with no time isn't shown
    assert_eq!(column("done"), [json!("ATM-31"), json!("ATM-30")]);
}

#[test]
fn what_needs_the_user_is_a_review_waiting_a_block_on_them_or_ready_work_together() {
    let p = project(
        &json!([
            {"id": "T-1", "status": "in_review", "review_state": "waiting"},
            {"id": "T-2", "status": "in_review", "review_state": "changes_requested"},
            {"id": "T-3", "status": "in_review"},
            {"id": "T-4", "status": "blocked", "waiting_on": "user"},
            {"id": "T-5", "status": "blocked", "waiting_on": "agent"},
            {"id": "T-6", "status": "todo", "with": "user", "sprint": "Now"},
            {"id": "T-7", "status": "todo", "with": "user", "sprint": "Later"},
            {"id": "T-8", "status": "todo", "with": "user", "sprint": "Now", "dependencies": ["T-9"]}
        ]),
        &json!({"sprints": [{"id": "Now", "state": "active"}, {"id": "Later"}]}),
    );
    let s = served(&p).unwrap();
    let ids: Vec<(Value, Value)> = s["needs_you_tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| (n["id"].clone(), n["reason"].clone()))
        .collect();
    assert_eq!(
        ids,
        [
            (json!("T-1"), json!("review")),
            (json!("T-3"), json!("review")),
            (json!("T-4"), json!("blocked")),
            (json!("T-6"), json!("together"))
        ]
    );
    assert_eq!(
        s["needs_you"],
        // No code reviews in a project whose review store holds none (ATM-606: reviews.rs's tests count them)
        json!({"review": 2, "blocked_on_user": 1, "together": 1, "code_reviews": 0})
    );
    // By Settings' scope (ATM-1094): every task's counts T-7, work together out of the active sprint, ready; the
    // active sprint's only what is in it (T-8 waits for T-9 in both)
    assert_eq!(
        s["needs_you_by_scope"],
        json!({
            "all": {"review": 2, "blocked_on_user": 1, "together": 2, "code_reviews": 0},
            "active_sprint": {"review": 0, "blocked_on_user": 0, "together": 1, "code_reviews": 0}
        })
    );
}

/// ATM-1094: without an active sprint its scope is every task's
#[test]
fn without_an_active_sprint_both_scopes_count_every_task() {
    let p = project(
        &json!([
            {"id": "T-1", "status": "in_review"},
            {"id": "T-2", "status": "blocked", "waiting_on": "user", "sprint": "Later"},
            {"id": "T-3", "status": "todo", "with": "user"}
        ]),
        &json!({"sprints": [{"id": "Later"}]}),
    );
    let s = served(&p).unwrap();
    let every = json!({"review": 1, "blocked_on_user": 1, "together": 1, "code_reviews": 0});
    assert_eq!(
        s["needs_you_by_scope"],
        json!({"all": every, "active_sprint": every})
    );
}

/// ATM-1094: in the active sprint's scope a code review counts by its task, or always when it reviews none
#[test]
fn a_code_review_counts_in_the_active_sprint_by_its_task() {
    use crate::reviews::test_support::{AGENT, in_progress, new_review, round_of_changes};
    let dir = atm_common::test_dir::TestDir::new();
    let mut now = in_progress("T-1");
    now["sprint"] = json!("Now");
    let mut later = in_progress("T-2");
    later["sprint"] = json!("Later");
    let tasks = json!({
        "meta": {"sprints": [{"id": "Now", "state": "active"}, {"id": "Later"}]},
        "tasks": [now, later]
    });
    dir.with_file(
        &format!("{}/tasks.json", atm_common::TASK_DIR),
        tasks.to_string(),
    );
    let mut p = MemoryRuntime::default()
        .listing_folder("default", "p1", dir.path())
        .open("p1")
        .with_actor(Some(AGENT.into()));
    for of in [&["T-1"][..], &["T-2"], &[]] {
        let mut review = new_review(of, crate::reviews::Status::Waiting, Some(AGENT));
        review.data.reviewers.clear();
        crate::reviews::create(&mut p, review, &round_of_changes(AGENT)).unwrap();
    }
    let s = served(&p).unwrap();
    let scope = &s["needs_you_by_scope"];
    assert_eq!(scope["all"]["code_reviews"], 3);
    assert_eq!(
        scope["active_sprint"]["code_reviews"], 2,
        "T-1's and the one of no task"
    );
}

#[test]
fn a_need_adds_one_to_its_reasons_count() {
    let mut counts = NeedsYouCounts::default();
    counts.add(UserNeedReason::Review);
    counts.add(UserNeedReason::Blocked);
    counts.add(UserNeedReason::Blocked);
    counts.add(UserNeedReason::Together);
    assert_eq!(
        counts,
        NeedsYouCounts {
            review: 1,
            blocked_on_user: 2,
            together: 1,
            code_reviews: 0
        }
    );
}

#[test]
fn only_live_claims_are_work_in_progress_oldest_first() {
    let claims = json!({"claims": {
        "a": {"task": "T-1", "agent": "claude:a", "claimed_at": "2026-01-02T00:00:00Z", "lease_expires_at": "2999-01-01T00:00:00Z"},
        "b": {"task": "T-2", "agent": "claude:b", "claimed_at": "2026-01-01T00:00:00Z", "lease_expires_at": "2999-01-01T00:00:00Z"},
        "c": {"task": "T-3", "agent": "claude:c", "lease_expires_at": "2020-01-01T00:00:00Z"},
        "e": {"task": "T-3", "agent": "claude:e", "claimed_at": "2026-01-01T00:00:00Z"},
        "d": "not a claim"
    }});
    let store = MemoryStore::new(
        tasks(&json!([
            {"id": "T-1", "name": "One", "status": "in_progress"},
            {"id": "T-2", "name": "Two", "status": "in_progress", "started_by": "claude:z"}
        ])),
        Vec::new(),
        &Map::new(),
    )
    .unwrap();
    let project = MemoryRuntime::of(store)
        .with_claims("p1", claims.as_object().unwrap())
        .at(NOW)
        .open("p1");
    let s = served(&project).unwrap();
    assert_eq!(s["agents_working"], json!(2));
    assert_eq!(
        s["working"],
        json!([
            {"task": "T-2", "name": "Two", "agent": "claude:b", "branch": null},
            {"task": "T-1", "name": "One", "agent": "claude:a", "branch": null}
        ])
    );
    // the board's card says who holds it: the claim's agent before who started it
    let by: Vec<Value> = s["board"]["active"]["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["by"].clone())
        .collect();
    assert_eq!(by, [json!("claude:a"), json!("claude:b")]);
}

#[test]
fn the_board_orders_each_column_and_caps_the_to_dos() {
    let mut list = vec![
        json!({"id": "T-1", "status": "blocked", "waiting_on": "agent", "blocked_at": at(1)}),
        json!({"id": "T-2", "status": "blocked", "waiting_on": "user", "blocked_at": at(5)}),
        json!({"id": "T-3", "status": "in_review", "review_requested_at": at(5)}),
        json!({"id": "T-4", "status": "in_review", "updated_at": at(2)}),
        json!({"id": "T-5", "status": "done", "completed_at": "2020-01-01T00:00:00Z"}),
    ];
    for i in 0..12 {
        list.push(json!({"id": format!("T-{}", 100 + i), "status": "todo"}));
    }
    let s = served(&project(&Value::Array(list), &json!({}))).unwrap();
    let ids = |column: &str| -> Vec<Value> {
        s["board"][column]["cards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].clone())
            .collect()
    };
    assert_eq!(
        ids("blocked"),
        [json!("T-2"), json!("T-1")],
        "on the user first"
    );
    assert_eq!(
        ids("review"),
        [json!("T-4"), json!("T-3")],
        "longest waiting first"
    );
    assert!(ids("done").is_empty(), "only the last 24 hours");
    assert_eq!(s["board"]["todo"]["count"], json!(12));
    assert_eq!(ids("todo").len(), 10);
    assert_eq!(s["board_active_sprint"], Value::Null, "no active sprint");
}

#[test]
fn the_to_do_column_puts_the_loops_ready_tasks_first_then_work_together_then_waiting() {
    let p = project(
        &json!([
            {"id": "T-1", "status": "todo", "dependencies": ["T-9"]},
            {"id": "T-2", "status": "todo", "with": "user"},
            {"id": "T-3", "status": "todo"},
            {"id": "T-4", "status": "todo", "priority": "P0"}
        ]),
        &json!({}),
    );
    let s = served(&p).unwrap();
    let cards = s["board"]["todo"]["cards"].as_array().unwrap();
    let ids: Vec<&Value> = cards.iter().map(|c| &c["id"]).collect();
    assert_eq!(
        ids,
        [&json!("T-4"), &json!("T-3"), &json!("T-2"), &json!("T-1")]
    );
    assert_eq!(cards[2]["with_user"], json!(true));
    assert_eq!(cards[3]["waiting_for"], json!(["T-9"]));
}

#[test]
fn the_active_sprints_board_shows_all_its_finished_work() {
    let p = project(
        &json!([
            {"id": "T-1", "status": "done", "sprint": "S", "completed_at": "2020-01-01T00:00:00Z"},
            {"id": "T-2", "status": "done", "completed_at": "2020-01-01T00:00:00Z"}
        ]),
        &json!({"sprints": [{"id": "S", "state": "active", "goal": "G"}]}),
    );
    let s = served(&p).unwrap();
    assert_eq!(s["board_active_sprint"]["done"]["count"], json!(1));
    assert_eq!(s["active_sprint"]["goal"], json!("G"));
    assert_eq!(s["active_sprint"]["percent"], json!(100));
}

#[test]
fn completions_are_counted_by_day_for_two_weeks_and_the_last_activity_is_the_latest_time() {
    let today = NOW;
    let p = project(
        &json!([
            {"id": "T-1", "status": "done", "completed_at": today},
            {"id": "T-2", "status": "done", "completed_at": "2020-01-01T00:00:00Z",
             "notes": [{"at": "2999-01-01T00:00:00Z"}]},
            {"id": "T-3", "status": "skipped", "completed_at": today},
            {"id": "T-4", "status": "done", "completed_at": "not a time"},
            // 13 days ago: the first day counted; 14, out
            {"id": "T-5", "status": "done", "completed_at": days_ago(13)},
            {"id": "T-6", "status": "done", "completed_at": days_ago(14)}
        ]),
        &json!({}),
    );
    let s = served(&p).unwrap();
    let days = s["completions_14d"].as_array().unwrap();
    assert_eq!(days.len(), 14);
    assert_eq!(days[13], json!(1), "today is the last");
    assert_eq!(days[0], json!(1), "13 days ago is the first");
    assert_eq!(days.iter().filter_map(Value::as_u64).sum::<u64>(), 2);
    assert_eq!(
        s["last_activity"],
        json!("2999-01-01T00:00:00Z"),
        "a note counts"
    );
    assert_eq!(s["last_done"]["id"], json!("T-1"));
    let quiet = served(&project(&json!([{"id": "T-1"}]), &json!({}))).unwrap();
    assert_eq!(
        (quiet["last_activity"].clone(), quiet["last_done"].clone()),
        (Value::Null, Value::Null)
    );
}

#[test]
fn the_stats_start_with_the_first_task_or_the_project_and_count_the_archive_once() {
    let store = MemoryStore::new(
        tasks(&json!([{"id": "T-2", "created_at": "2026-02-01T00:00:00Z"}])),
        tasks(&json!([
            {"id": "T-1", "created_at": "2026-01-01T00:00:00Z"},
            {"id": "T-2", "created_at": "2025-01-01T00:00:00Z"}
        ])),
        &Map::new(),
    )
    .unwrap();
    let s = served(&in_memory(store)).unwrap();
    // the archive's copy of a working task isn't counted, nor its time
    assert_eq!(
        s["stats"],
        json!({"started": "2026-01-01T00:00:00Z", "tasks": 2, "agent_minutes": 0})
    );
    let fresh = project(&json!([]), &json!({"created": "2026-05-05T00:00:00Z"}));
    assert_eq!(
        served(&fresh).unwrap()["stats"]["started"],
        json!("2026-05-05T00:00:00Z")
    );
}

#[test]
fn names_and_descriptions_are_capped() {
    assert_eq!(capped(Some(&"x".repeat(100))).chars().count(), 80);
    assert_eq!(description(Some("  hi  ")), Some("hi".into()));
    assert!(
        web_address("HTTPS://x/pull/1")
            && !web_address("javascript:x")
            && !web_address("https://a b")
    );
    assert_eq!(percent(1, 8), 12, "12.5 rounds to even");
    assert_eq!(percent(3, 8), 38, "37.5 rounds to even");
    // at the cap, kept whole; past it, cut with an ellipsis
    let at_cap = "x".repeat(80);
    assert_eq!(capped(Some(&at_cap)), at_cap);
    assert!(capped(Some(&"x".repeat(81))).ends_with('…'));
    assert_eq!(capped(None), "");
    let long = "y".repeat(201);
    let cut = description(Some(&long)).unwrap();
    assert_eq!(cut.chars().count(), 200);
    assert!(cut.ends_with('…'));
    assert_eq!(description(Some(&"y".repeat(200))), Some("y".repeat(200)));
    assert_eq!(description(Some("   ")), None);
    assert_eq!(description(None), None);
    for url in ["http://x", "https://x/y?z=1"] {
        assert!(web_address(url), "{url}");
    }
    for url in ["https://", "ftp://x", "x", ""] {
        assert!(!web_address(url), "{url}");
    }
    assert_eq!(
        day_of(Instant::from_unix_seconds(-1)),
        -1,
        "before 1970: the day before"
    );
    assert_eq!(day_of(Instant::from_unix_seconds(86_399)), 0);
}

#[test]
fn what_needs_you_in_all_is_each_reasons_count_added_up() {
    let counts = |review, blocked_on_user, together, code_reviews| NeedsYouCounts {
        review,
        blocked_on_user,
        together,
        code_reviews,
    };
    assert_eq!(counts(0, 0, 0, 0).total(), 0);
    assert_eq!(counts(2, 1, 1, 2).total(), 6);
    assert_eq!(counts(0, 0, 0, 3).total(), 3, "code reviews alone");
}
