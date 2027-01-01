use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use super::*;
use crate::runtime::MemoryRuntime;

#[test]
fn a_tasks_code_reviews_stand_as_the_reviews_say() {
    assert_eq!(
        standings(ReviewReach::WorkingCopy),
        json!({"r1": "waiting", "r2": "unreadable"})
    );
    assert_eq!(
        standings(ReviewReach::EveryCopy),
        json!({"r1": "waiting", "r2": "unreadable", "r3": "not_synced"})
    );
}

fn standings(reach: ReviewReach) -> Value {
    use crate::reviews::Status;
    use crate::reviews::test_support::{AGENT, in_progress, project_keeping, tasks};
    let mut reviews = atm_review::MockReviewStore::new();
    reviews.expect_write_as().return_const(());
    reviews.expect_reach().return_const(reach);
    let named: Vec<ReviewId> = ["r1", "r2", "r3"]
        .iter()
        .map(|id| ReviewId((*id).into()))
        .collect();
    reviews
        .expect_statuses()
        .withf(move |ids: &[ReviewId]| ids == named.as_slice())
        .returning(|_| {
            Ok(atm_review::store::ReviewStatusReport {
                statuses: [(ReviewId("r1".into()), Status::Waiting)]
                    .into_iter()
                    .collect(),
                unreadable: vec!["CR-2".into()],
            })
        });
    let mut linked = in_progress("T-1");
    linked["code_reviews"] = json!([
        {"id": "r1", "ref": "CR-1"},
        {"id": "r2", "ref": "CR-2"},
        {"id": "r3", "ref": "CR-3"},
        {"ref": "CR-4"}
    ]);
    let p = project_keeping(
        &tasks(&[linked.clone()]),
        AGENT,
        std::sync::Arc::new(std::sync::Mutex::new(reviews)),
    );
    let task: Task = serde_json::from_value(linked).unwrap();
    json!(ReviewStatuses::of(&p, &[&task]).of_task(&task))
}

fn task(value: Value) -> Task {
    serde_json::from_value::<Task>(value).expect("a task is an object")
}

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).expect("a task ID")
}

fn project_with(meta: Value, tasks: Value, archive: Value) -> Project {
    let list = |v: Value| match v {
        Value::Array(items) => items.into_iter().map(task).collect(),
        other => panic!("not a list: {other}"),
    };
    in_memory(
        MemoryStore::new(
            list(tasks),
            list(archive),
            &serde_json::from_value(meta).expect("settings"),
        )
        .unwrap(),
    )
}

fn read_by_name(meta: Value, tasks: Value, archive: Value) -> Project {
    let list = |v: Value| match v {
        Value::Array(items) => items.into_iter().map(task).collect(),
        other => panic!("not a list: {other}"),
    };
    in_memory(
        MemoryStore::new(
            list(tasks),
            list(archive),
            &serde_json::from_value(meta).expect("settings"),
        )
        .unwrap(),
    )
}

fn in_memory(store: MemoryStore) -> Project {
    MemoryRuntime::of(store).open("p1")
}

fn claiming(stored: &Value) -> Project {
    MemoryRuntime::of(MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap())
        .with_claims("p1", stored.as_object().unwrap())
        .open("p1")
}

fn project(tasks: Value) -> Project {
    project_with(json!({}), tasks, json!([]))
}

fn ids(p: &Project, filters: &Filters) -> Vec<String> {
    list_matching(p, filters)
        .unwrap()
        .iter()
        .map(|t| t.id().unwrap().to_string())
        .collect()
}

fn filters(f: impl FnOnce(&mut Filters)) -> Filters {
    let mut out = Filters::default();
    f(&mut out);
    out
}

fn page_shown(page: &TaskViewPage) -> Value {
    json!({"tasks": page.tasks, "total": page.total, "kinds": page.kinds})
}

#[test]
fn a_boards_pages_are_each_the_page_of_its_filters_read_whole_or_by_the_store() {
    let tasks = json!([
        {"id": "T-1", "status": "todo", "sprint": "S1", "dependencies": ["T-2"]},
        {"id": "T-2", "status": "done", "sprint": "S1"},
        {"id": "T-3", "status": "todo", "labels": ["ui"]},
        {"id": "T-4", "status": "in_progress", "sprint": "S1"}
    ]);
    let archive = json!([{"id": "T-0", "status": "done"}]);
    let without_sprints = project_with(json!({}), tasks.clone(), archive.clone());
    let with_sprints = project_with(
        json!({"sprints": [{"id": "S1", "state": "active"}]}),
        tasks,
        archive,
    );
    let columns = [
        filters(|f| f.status = vec!["todo".into()]),
        filters(|f| {
            f.status = vec!["done".into(), "in_progress".into()];
            f.page.size = Some(atm_common::task_page::PageSize::new(1).expect("a page size"));
        }),
        filters(|f| f.label = vec!["ui".into()]),
    ];
    let archived = filters(|f| f.archived = true);
    let mixed = [columns[0].clone(), archived.clone()];
    for p in [&without_sprints, &with_sprints] {
        for asked in [&columns[..], &mixed[..], std::slice::from_ref(&archived)] {
            let pages: Vec<Value> = task_pages(p, asked)
                .unwrap()
                .iter()
                .map(page_shown)
                .collect();
            let each: Vec<Value> = asked
                .iter()
                .map(|f| page_shown(&task_page(p, f).unwrap()))
                .collect();
            assert_eq!(pages, each, "{asked:?}");
        }
    }
    assert!(
        task_pages(
            &without_sprints,
            &[filters(|f| f.sprint = vec!["Nope".into()])]
        )
        .is_err()
    );
}

#[test]
fn an_unmigrated_projects_phases_are_no_sprints_to_filter_by() {
    let p = project(json!([
        {"id": "T-1", "status": "done", "phase": 0},
        {"id": "T-2", "status": "todo", "phase": 1},
        {"id": "T-3", "status": "todo"}
    ]));
    let refused = list_matching(&p, &filters(|f| f.sprint = vec!["Phase 1".into()]));
    assert!(matches!(refused, Err(Error::Invalid(_))), "{refused:?}");
    assert_eq!(
        ids(&p, &filters(|f| f.backlog = true)),
        ["T-1", "T-2", "T-3"]
    );
    let facet =
        json!(crate::tally::filter_facets(&p, &Filters::default()).unwrap())["sprint"].clone();
    assert_eq!(facet["values"], json!([]));
}

#[test]
fn a_question_for_you_is_an_open_issue_on_a_task_to_do_of_this_project() {
    let issue = json!([{"id": "c1", "by": "claude:a", "issue": true, "text": "Which one?"}]);
    let resolved = json!([
        {"id": "c1", "by": "claude:a", "issue": true, "text": "Which one?"},
        {"id": "c2", "by": "hakan", "reply_to": "c1", "resolved": true}
    ]);
    let p = project(json!([
        {"id": "T-1", "status": "todo", "comments": issue},
        {"id": "T-2", "status": "todo", "comments": [{"id": "c1", "by": "claude:a", "text": "Note"}]},
        {"id": "T-3", "status": "todo", "comments": resolved},
        {"id": "T-4", "status": "todo", "comments": issue, "from_project": "3f2a9c1e"},
        {"id": "T-5", "status": "done", "comments": issue},
        {"id": "T-6", "status": "todo"}
    ]));
    assert_eq!(ids(&p, &filters(|f| f.question_for_you = true)), ["T-1"]);
    assert_eq!(ids(&p, &Filters::default()).len(), 6);
}

#[test]
fn a_search_finds_the_tasks_with_every_word_in_any_case() {
    let p = project_with(
        json!({}),
        json!([
            {"id": "T-1", "name": "Parse the config", "type": "feature", "labels": ["cli"]},
            {"id": "T-2", "name": "Docs", "description": "Explain the CONFIG file", "type": "docs"},
            {"id": "T-3", "name": "Other", "notes": [{"text": "config seen in review"}]},
            {"id": "T-4", "name": "Nothing here"},
            {"name": "no id, never found: config"}
        ]),
        json!([{"id": "T-0", "name": "archived config"}]),
    );
    let search = |q: &str, also: &str| search_tasks(&p, q, also).unwrap();
    assert_eq!(search("config", ""), ["T-1", "T-2", "T-3"]);
    assert_eq!(search("CONFIG cli", ""), ["T-1"]);
    assert_eq!(search("t-4", ""), ["T-4"], "by its ID");
    assert_eq!(search("docs", ""), ["T-2"], "by its type");
    assert_eq!(search("config missing", "").len(), 0);
    assert_eq!(search("   ", "").len(), 0, "no words, no tasks");
    assert_eq!(search("Atm", "atm"), ["T-1", "T-2", "T-3", "T-4"]);
}

#[test]
fn a_list_search_keeps_the_tasks_whose_name_description_labels_or_notes_match() {
    let p = project_with(
        json!({}),
        json!([
            {"id": "T-1", "name": "Parse the config", "status": "todo", "labels": ["cli"]},
            {"id": "T-2", "name": "Docs", "description": "Explain the config file", "status": "done"},
            {"id": "T-3", "name": "Other", "notes": [{"text": "config seen", "by": "ada"}], "labels": ["config"]},
            {"id": "T-4", "name": "Configure CI"}
        ]),
        json!([{"id": "T-0", "name": "Old config"}, {"id": "T-9", "name": "Old docs"}]),
    );
    let searching = |text: &str, archived: bool| {
        filters(|f| {
            f.search = Some(SearchText::parse(text).unwrap());
            f.archived = archived;
        })
    };
    assert_eq!(ids(&p, &searching("config", false)), ["T-1", "T-2", "T-3"]);
    assert_eq!(ids(&p, &searching("seen", false)), ["T-3"]);
    assert_eq!(ids(&p, &searching("ada", false)), Vec::<String>::new());
    assert_eq!(
        ids(&p, &searching("config*", false)),
        ["T-1", "T-2", "T-3", "T-4"]
    );
    assert_eq!(
        ids(&p, &searching("config NOT file", false)),
        ["T-1", "T-3"]
    );
    let mut done = searching("config", false);
    done.status = vec!["done".into()];
    assert_eq!(ids(&p, &done), ["T-2"], "with the other filters");
    assert_eq!(
        ids(&p, &searching("config", true)),
        ["T-0"],
        "the archive's"
    );
    assert_eq!(ids(&p, &searching("missing", false)).len(), 0);
}

#[test]
fn claims_are_listed_by_task_and_entries_without_a_task_are_left_out() {
    let store = json!({"claims": {
        "b": {"task": "T-2", "agent": "a"},
        "a": {"task": "T-1", "agent": "b"},
        "c": {"agent": "no task"},
        "d": {"task": 7}
    }});
    let p = claiming(&store);
    let claims = list_claims(&p);
    let tasks: Vec<Option<&str>> = claims
        .iter()
        .map(|c| c.task().map(TaskId::as_str))
        .collect();
    assert_eq!(tasks, [Some("T-1"), Some("T-2")]);
    let empty = project(json!([]));
    assert_eq!(list_claims(&empty).len(), 0);
}

#[test]
fn held_claims_leave_out_a_lease_run_out_and_a_claim_without_an_agent() {
    let store = json!({"claims": {
        "a": {"task": "T-1", "agent": "claude:a", "lease_expires_at": "2026-11-01T12:00:00Z"},
        "b": {"task": "T-2", "agent": "claude:b", "lease_expires_at": "2026-11-01T10:00:00Z"},
        "c": {"task": "T-3", "lease_expires_at": "2026-11-01T12:00:00Z"},
        "d": {"task": "T-4", "agent": "claude:d"}
    }});
    let p = claiming(&store);
    let at = |iso: &str| atm_common::Instant::parse(iso).unwrap();
    let held = |now: atm_common::Instant| -> Vec<Value> {
        held_claims(&p, now)
            .iter()
            .map(|c| json!(c.task()))
            .collect()
    };
    assert_eq!(
        held(at("2026-11-01T09:00:00Z")),
        [json!("T-1"), json!("T-2")]
    );
    assert_eq!(held(at("2026-11-01T11:00:00Z")), [json!("T-1")]);
    assert_eq!(held(at("2026-11-01T12:00:00Z")), Vec::<Value>::new());
}

#[test]
fn a_finished_tasks_resolution_is_its_own_or_the_default() {
    let vocab = Vocabulary::default();
    for (t, resolution) in [
        (json!({"status": "done"}), Some("done")),
        (json!({"status": "skipped"}), Some("wont_do")),
        (
            json!({"status": "skipped", "resolution": "duplicate"}),
            Some("duplicate"),
        ),
        (
            json!({"status": "done", "resolution": "obsolete"}),
            Some("obsolete"),
        ),
        (
            json!({"status": "skipped", "resolution": ""}),
            Some("wont_do"),
        ),
        (json!({"status": "todo", "resolution": "duplicate"}), None),
        (json!({"status": "in_review"}), None),
    ] {
        assert_eq!(
            task_resolution(&vocab, &task(t.clone())).map(atm_common::TaskResolution::name),
            resolution,
            "{t}"
        );
    }
}

#[test]
fn the_views_carry_each_tasks_backlinks_resolution_and_a_closed_sprint() {
    let p = project_with(
        json!({"sprints": [{"id": "Old", "state": "closed"}, {"id": "Now", "state": "active"}]}),
        json!([
            {"id": "T-1", "status": "todo", "sprint": "Old", "related": ["T-3"]},
            {"id": "T-2", "status": "todo", "dependencies": ["T-1"], "related": ["T-1"]},
            {"id": "T-3", "status": "skipped", "duplicate_of": "T-1", "sprint": "Old"},
            {"id": "T-4", "status": "done", "dependencies": ["T-1"], "related": "see T-1", "sprint": "Now"}
        ]),
        json!([]),
    );
    let views = task_views(&p, &Filters::default()).unwrap();
    let derived = |id: &str| {
        json!(
            views
                .iter()
                .find(|v| v.id().is_some_and(|own| own.as_str() == id))
                .unwrap()
                .derived
        )
    };
    let one = derived("T-1");
    assert_eq!(one["required_by"], json!(["T-2", "T-4"]));
    assert_eq!(one["related_by"], json!(["T-2"]));
    assert_eq!(one["duplicated_by"], json!(["T-3"]));
    assert_eq!(one["in_closed_sprint"], json!(true));
    assert!(one.get("resolution").is_none());
    let three = derived("T-3");
    assert!(three.get("in_closed_sprint").is_none());
    assert_eq!(three["resolution"], json!("wont_do"));
    let two = derived("T-2");
    assert!(two.get("required_by").is_none() && two.get("duplicated_by").is_none());
    assert_eq!(derived("T-4")["resolution"], json!("done"));
}

const M: &str = "2026-05-01T08:00:00Z";

#[test]
fn a_done_tasks_stage_is_merged_in_pr_or_done() {
    let vocab = Vocabulary::default();
    for (t, stage) in [
        (json!({"status": "done"}), Some("done")),
        (
            json!({"status": "done", "pr": {"number": 1}}),
            Some("in_pr"),
        ),
        (
            json!({"status": "done", "pr": {"number": 1}, "merged_at": M}),
            Some("merged"),
        ),
        (json!({"status": "done", "merged_at": M}), Some("merged")),
        (json!({"status": "done", "pr": "not a PR"}), Some("done")),
        (json!({"status": "done", "pr": {"url": "u"}}), Some("done")),
        (json!({"status": "todo", "pr": {"number": 1}}), None),
        (json!({"status": "skipped"}), None),
    ] {
        assert_eq!(task_stage(&vocab, &task(t.clone())), stage, "{t}");
    }
    let pr = json!({"number": 1});
    assert!(in_open_pr(&task(json!({"pr": pr}))));
    assert!(!in_open_pr(&task(json!({"pr": pr, "merged_at": M}))));
    for not_a_merge in ["", "M"] {
        assert!(
            in_open_pr(&task(json!({"pr": pr, "merged_at": not_a_merge}))),
            "a merge's time that isn't a time isn't a merge: {not_a_merge}"
        );
    }
    assert!(!in_open_pr(&task(json!({"pr": {}}))));
    assert!(!in_open_pr(&task(json!({}))));
}

#[test]
fn several_statuses_or_sprints_keep_each_one_named() {
    let p = project_with(
        json!({"sprints": [{"id": "A"}, {"id": "B"}, {"id": "C"}]}),
        json!([
            {"id": "T-1", "status": "todo", "sprint": "A"},
            {"id": "T-2", "status": "blocked", "sprint": "B"},
            {"id": "T-3", "status": "done", "sprint": "C"}
        ]),
        json!([]),
    );
    assert_eq!(
        ids(
            &p,
            &filters(|f| f.status = vec!["todo".into(), "done".into()])
        ),
        ["T-1", "T-3"]
    );
    assert_eq!(
        ids(&p, &filters(|f| f.sprint = vec!["a".into(), "B".into()])),
        ["T-1", "T-2"]
    );
    assert_eq!(
        ids(
            &p,
            &filters(|f| {
                f.sprint = vec!["a".into(), "B".into()];
                f.status = vec!["blocked".into()];
            })
        ),
        ["T-2"]
    );
}

#[test]
fn an_unknown_sprint_in_a_project_without_sprints_says_there_are_none() {
    let p = project(json!([]));
    assert_eq!(
        list_matching(&p, &filters(|f| f.sprint = vec!["X".into()]))
            .unwrap_err()
            .to_string(),
        "no sprint 'X'; the sprints: none"
    );
    let p = project(json!([{"id": "T-1"}]));
    assert_eq!(
        ids(
            &p,
            &filters(|f| {
                f.release = vec![String::new()];
                f.component = vec![String::new()];
                f.priority = vec![String::new()];
                f.agent = vec![String::new()];
                f.stage = vec![String::new()];
                f.label = vec![String::new()];
            })
        ),
        ["T-1"]
    );
}

#[test]
fn labels_given_as_a_text_are_no_labels() {
    let p = project(json!([
        {"id": "T-1", "labels": "ab"},
        {"id": "T-2", "labels": null},
        {"id": "T-3", "labels": ["a"]}
    ]));
    assert_eq!(ids(&p, &filters(|f| f.label = vec!["a".into()])), ["T-3"]);
    assert_eq!(
        ids(&p, &filters(|f| f.label = vec!["ab".into()])),
        Vec::<String>::new()
    );
}

#[test]
fn the_effective_priority_is_filtered_on() {
    let p = project(json!([{"id": "T-1"}, {"id": "T-2", "priority": "P0"}]));
    assert_eq!(
        ids(&p, &filters(|f| f.priority = vec!["P2".into()])),
        ["T-1"]
    );
}

#[test]
fn views_carry_the_effective_release_and_say_when_they_are_the_archives() {
    let p = project_with(
        json!({"sprints": [{"id": "S", "release": "1.0"}], "releases": [{"id": "1.0"}]}),
        json!([{"id": "T-1", "status": "todo", "sprint": "S"}]),
        json!([{"id": "T-0", "status": "done", "pr": {"number": 1}, "merged_at": M}]),
    );
    let views = task_views(&p, &Filters::default()).unwrap();
    assert_eq!(
        views[0]
            .derived
            .effective_release
            .as_ref()
            .map(atm_common::ReleaseId::as_str),
        Some("1.0")
    );
    let archived = task_views(&p, &filters(|f| f.archived = true)).unwrap();
    assert_eq!(archived.len(), 1);
    let facts = &archived[0].derived;
    assert_eq!((facts.archived, facts.stage), (true, Some("merged")));
    assert!(!facts.ready);
}

#[test]
fn a_list_is_the_views_tasks_in_their_order_with_their_key_kind_and_effective_priority() {
    let p = project_with(
        json!({"sprints": [{"id": "S"}], "key": "DEM", "format": atm_common::ids::KEYS_FORMAT}),
        json!([
            {"id": "T-1", "number": 1, "status": "todo", "sprint": "S"},
            {"id": "T-2", "number": 2, "status": "done", "priority": "P0"},
            {"id": "T-3", "status": "in_progress", "sprint": "S"}
        ]),
        json!([{"id": "T-0", "number": 4, "status": "done"}]),
    );
    for f in [
        Filters::default(),
        filters(|f| f.sprint = vec!["S".into()]),
        filters(|f| f.archived = true),
        filters(|f| f.page.order = Some(atm_common::task_page::TaskOrder::ReadyFirst)),
    ] {
        let record = &crate::test_reads::whole_record(&p);
        let of_views: Vec<_> = task_views(&p, &f)
            .unwrap()
            .into_iter()
            .map(|v| {
                let key = v.task.key().cloned();
                (v.task, key, v.derived.kind, v.derived.priority)
            })
            .collect();
        let of_list: Vec<_> = super::listed_tasks(&p, &f)
            .unwrap()
            .into_iter()
            .map(|l| {
                let shown = atm_common::keys::with_key(record.info(), &l.task);
                (shown, l.key, l.kind, l.priority)
            })
            .collect();
        assert_eq!(of_list, of_views);
    }
    let keys: Vec<_> = super::listed_tasks(&p, &Filters::default())
        .unwrap()
        .into_iter()
        .map(|l| l.key.map(|k| k.to_string()))
        .collect();
    assert_eq!(
        keys,
        [Some("DEM-1".to_string()), Some("DEM-2".to_string()), None]
    );
}

#[test]
fn deps_of_a_task_in_both_files_are_its_working_copys() {
    let p = project_with(
        json!({}),
        json!([{"id": "T-1", "status": "todo", "dependencies": []}]),
        json!([
            {"id": "T-1", "status": "done", "dependencies": ["T-9"]},
            {"id": "T-8", "status": "done", "dependencies": ["T-1"]}
        ]),
    );
    let deps = json!(task_dependencies(&p, &tid("T-1")).unwrap());
    assert_eq!(deps["waits_for"], json!([]));
    assert_eq!(
        deps["waited_on_by"],
        json!([{"id": "T-8", "status": "done, archived", "name": ""}])
    );
}

#[test]
fn ready_and_blocked_follow_the_dependencies() {
    let p = project(json!([
        {"id": "T-1", "status": "done"},
        {"id": "T-2", "status": "todo", "dependencies": ["T-1"]},
        {"id": "T-3", "status": "todo", "dependencies": ["T-2"]},
        {"id": "T-4", "status": "blocked"}
    ]));
    assert_eq!(
        ids(
            &p,
            &Filters {
                ready: true,
                ..Filters::default()
            }
        ),
        ["T-2"]
    );
    assert_eq!(
        ids(
            &p,
            &Filters {
                blocked: true,
                ..Filters::default()
            }
        ),
        ["T-3", "T-4"]
    );
}

#[test]
fn the_stores_ready_and_unsure_tasks_are_the_candidates_the_rule_judges() {
    let tasks: Vec<Task> = [
        json!({"id": "T-1", "status": "done"}),
        json!({"id": "T-2", "status": "todo", "dependencies": ["T-1"]}),
        json!({"id": "T-3", "status": "todo"}),
        json!({"id": "T-4", "status": "todo", "dependencies": ["T-9"]}),
        json!({"id": "T-5", "status": "skipped", "duplicate_of": "T-1"}),
        json!({"id": "T-6", "status": "todo", "dependencies": ["T-5"]}),
        json!({"id": "T-7", "status": "todo", "dependencies": ["T-3"]}),
    ]
    .into_iter()
    .map(task)
    .collect();
    let store = MemoryStore::new(tasks, Vec::new(), &Map::new()).unwrap();
    let mut ready: Vec<String> = ready_ids(&in_memory(store))
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    ready.sort();
    assert_eq!(
        ready,
        ["T-2", "T-3", "T-6"],
        "T-4 waits on a task that isn't there; T-6's skipped one duplicates a done task; T-7 waits on T-3"
    );
}

#[test]
fn filters_combine_and_each_keeps_any_of_its_values() {
    let p = project(json!([
        {"id": "T-1", "type": "test", "status": "done", "labels": ["api"]},
        {"id": "T-2", "type": "test", "status": "todo", "priority": "P0", "labels": ["ux"]},
        {"id": "T-3", "type": "test", "status": "todo", "labels": ["api"]},
        {"id": "T-4", "type": "docs", "status": "todo", "labels": ["ux"]},
        {"id": "T-5", "type": "bug", "status": "todo", "labels": ["db"]}
    ]));
    let filters = Filters {
        label: vec!["api".into(), "ux".into()],
        status: vec!["todo".into()],
        priority: vec!["P2".into()],
        type_: vec!["test".into(), "docs".into()],
        ..Filters::default()
    };
    assert_eq!(ids(&p, &filters), ["T-3", "T-4"]);
    let filters = Filters {
        priority: vec!["P0".into(), "P2".into()],
        type_: vec!["test".into()],
        ..Filters::default()
    };
    assert_eq!(ids(&p, &filters), ["T-1", "T-2", "T-3"]);
    assert_eq!(
        ids(
            &p,
            &Filters {
                type_: vec![String::new()],
                ..Filters::default()
            }
        )
        .len(),
        5
    );
}

#[test]
fn each_group_keeps_a_task_with_any_of_its_values() {
    let p = project_with(
        json!({"sprints": [{"id": "S1"}, {"id": "S2"}]}),
        json!([
            {"id": "T-1", "status": "done", "sprint": "S1", "pr": {"number": 1}},
            {"id": "T-2", "status": "done", "sprint": "S2", "pr": {"number": 2}, "merged_at": M},
            {"id": "T-3", "status": "done"},
            {"id": "T-4", "status": "todo", "sprint": "S1"}
        ]),
        json!([]),
    );
    let cases: [(&str, Filters, &[&str]); 7] = [
        (
            "one sprint",
            filters(|f| f.sprint = vec!["S1".into()]),
            &["T-1", "T-4"],
        ),
        (
            "a sprint or the backlog",
            filters(|f| {
                f.sprint = vec!["S2".into()];
                f.backlog = true;
            }),
            &["T-2", "T-3"],
        ),
        ("the backlog", filters(|f| f.backlog = true), &["T-3"]),
        (
            "one stage",
            filters(|f| f.stage = vec!["merged".into()]),
            &["T-2"],
        ),
        (
            "two stages",
            filters(|f| f.stage = vec!["in_pr".into(), "done".into()]),
            &["T-1", "T-3"],
        ),
        (
            "stage and sprint together",
            filters(|f| {
                f.stage = vec!["in_pr".into(), "done".into()];
                f.sprint = vec!["S1".into()];
            }),
            &["T-1"],
        ),
        (
            "a stage no task has",
            filters(|f| f.stage = vec!["nope".into()]),
            &[],
        ),
    ];
    for (case, filters, expected) in cases {
        assert_eq!(ids(&p, &filters), expected, "{case}");
    }
}

#[test]
fn none_keeps_the_tasks_without_a_label_or_component_and_a_page_counts_its_kinds() {
    let p = project(json!([
        {"id": "T-1", "status": "todo", "labels": ["ui"], "components": ["app"]},
        {"id": "T-2", "status": "done"},
        {"id": "T-3", "status": "done", "labels": ["api"]}
    ]));
    let none = || NO_VALUE.to_string();
    assert_eq!(ids(&p, &filters(|f| f.label = vec![none()])), ["T-2"]);
    assert_eq!(
        ids(&p, &filters(|f| f.label = vec![none(), "ui".into()])),
        ["T-1", "T-2"]
    );
    assert_eq!(
        ids(&p, &filters(|f| f.component = vec![none()])),
        ["T-2", "T-3"]
    );
    let page = task_page(
        &p,
        &filters(|f| {
            f.page = atm_common::task_page::TaskPage {
                order: Some(atm_common::task_page::TaskOrder::Key),
                size: Some(atm_common::task_page::PageSize::new(1).unwrap()),
                ..Default::default()
            };
        }),
    )
    .unwrap();
    assert_eq!(page.tasks.len(), 1);
    assert_eq!(page.total.get(), 3);
    assert_eq!((page.kinds.todo.get(), page.kinds.done.get()), (1, 2));
}

fn paged_tasks() -> Project {
    project_with(
        json!({"sprints": [{"id": "Alpha", "state": "active"}, {"id": "Beta"}]}),
        json!([
            {"id": "T-1", "number": 1, "status": "todo", "sprint": "Alpha", "priority": "P1",
                "labels": ["ui"], "created_at": "2026-12-01T00:00:00Z"},
            {"id": "T-2", "number": 2, "status": "done", "labels": ["ui", "api"],
                "created_at": "2026-12-03T00:00:00Z", "completed_at": "2026-12-04T00:00:00Z"},
            {"id": "T-3", "number": 3, "status": "todo", "dependencies": ["T-1"], "priority": "P0",
                "sprint": "Beta"},
            {"id": "T-4", "number": 4, "status": "in_progress", "sprint": "Alpha",
                "started_at": "2026-12-02T00:00:00Z", "components": ["app"]},
            {"id": "T-5", "number": 5, "status": "todo", "dependencies": ["T-2"], "priority": "P3"},
            {"id": "T-6", "number": 6, "status": "blocked", "labels": []}
        ]),
        json!([]),
    )
}

#[test]
fn the_stores_page_is_the_one_atm_lib_makes_in_memory() {
    use atm_common::task_page::{PageSize, TaskOrder};
    let p = paged_tasks();
    let ready = ready_ids(&p).unwrap();
    let plan = crate::sprints::planned_task_sprints(&p).unwrap();
    let ordered = |order| filters(|f| f.page.order = Some(order));
    let mut cases = vec![
        Filters::default(),
        filters(|f| f.label = vec!["ui".into(), NO_VALUE.into()]),
        filters(|f| f.label = vec![NO_VALUE.into()]),
        filters(|f| f.component = vec!["app".into()]),
        filters(|f| {
            f.sprint = vec!["ALPHA".into()];
            f.backlog = true;
        }),
        filters(|f| f.sprint = vec!["Beta".into()]),
        filters(|f| f.backlog = true),
        filters(|f| f.priority = vec!["P1".into(), "P2".into()]),
        filters(|f| f.status = vec!["todo".into()]),
        filters(|f| f.ready = true),
        filters(|f| f.blocked = true),
        filters(|f| f.only = vec![tid("T-2"), tid("T-5")]),
        filters(|f| {
            f.page.order = Some(TaskOrder::Key);
            f.page.start = ListCount::new(2);
            f.page.size = Some(PageSize::new(2).unwrap());
        }),
    ];
    cases.extend(
        [
            TaskOrder::Key,
            TaskOrder::Priority,
            TaskOrder::ReadyFirst,
            TaskOrder::RecentlyStarted,
            TaskOrder::RecentlyCompleted,
            TaskOrder::RecentlyUpdated,
            TaskOrder::RecentlyCreated,
        ]
        .map(ordered),
    );
    for case in cases {
        let page = store_page(&p, &case, None)
            .unwrap()
            .unwrap_or_else(|| panic!("the store answers {case:?}"));
        let (kept, total, kinds) = kept_page(&p, &case, &[], &ready, &plan).unwrap();
        let kept: Vec<TaskId> = kept.iter().filter_map(|t| t.id().cloned()).collect();
        assert_eq!(
            (
                page.ids,
                page.total,
                crate::tally::KindCounts::of_store(&page.kinds, page.without_kind)
            ),
            (kept, total, kinds),
            "{case:?}"
        );
    }
}

#[test]
fn a_page_the_store_cant_answer_exactly_is_made_in_memory() {
    use atm_common::task_page::TaskOrder;
    let p = paged_tasks();
    for in_memory_only in [
        filters(|f| f.stage = vec!["merged".into()]),
        filters(|f| f.archived = true),
        filters(|f| f.with_user = true),
        filters(|f| f.page.order = Some(TaskOrder::Phase)),
    ] {
        assert_eq!(
            store_page(&p, &in_memory_only, None).unwrap(),
            None,
            "{in_memory_only:?}"
        );
    }
    let unnumbered = project(json!([{"id": "T-1", "status": "todo"}]));
    assert_eq!(
        store_page(
            &unnumbered,
            &filters(|f| f.page.order = Some(TaskOrder::Key)),
            None
        )
        .unwrap(),
        None,
        "a task without a number, ordered"
    );
    let elsewhere = project(json!([
        {"id": "T-1", "number": 1, "status": "todo", "dependencies": ["abcd9999:01a00000-0000-7000-8000-000000000009"]}
    ]));
    assert_eq!(
        store_page(&elsewhere, &filters(|f| f.ready = true), None).unwrap(),
        None,
        "readiness another project's task decides"
    );
}

#[test]
fn the_inboxs_pages_are_the_stores_and_a_project_without_sprints_reads_its_tasks_whole() {
    let store = MemoryStore::new(
        vec![
            task(json!({"id": "T-1", "status": "created", "collection": "inbox"})),
            task(json!({"id": "T-2", "status": "todo"})),
        ],
        Vec::new(),
        &serde_json::Map::new(),
    )
    .unwrap();
    let p = in_memory(store);
    assert!(
        lazy_page(&p, &Filters::default()).unwrap().is_none(),
        "no sprints of its own: read whole"
    );
    let inbox = p.on_collection(Collection::Inbox).unwrap();
    let page = lazy_page(&inbox, &Filters::default())
        .unwrap()
        .expect("the store's page of the inbox");
    let shown: Vec<&str> = page
        .tasks
        .iter()
        .map(|v| v.id().unwrap().as_str())
        .collect();
    assert_eq!(shown, ["T-1"]);
}

#[test]
fn a_pages_views_from_its_tasks_alone_are_the_whole_lists() {
    let meta =
        json!({"sprints": [{"id": "S1", "state": "active"}, {"id": "S2", "state": "closed"}]});
    let tasks = json!([
        {"id": "T-1", "status": "done", "sprint": "S1"},
        {"id": "T-2", "status": "todo", "sprint": "S1", "dependencies": ["T-1"], "related": ["T-3"]},
        {"id": "T-3", "status": "todo", "sprint": "S2", "dependencies": ["T-4"]},
        {"id": "T-4", "status": "in_progress"},
        {"id": "T-5", "status": "skipped", "duplicate_of": "T-1"},
        {"id": "T-6", "status": "todo", "dependencies": ["T-9"]}
    ]);
    let key_order = || {
        filters(|f| {
            f.page.order = Some(atm_common::task_page::TaskOrder::Key);
        })
    };
    let views =
        |p: &Project| serde_json::to_value(task_page(p, &key_order()).unwrap().tasks).unwrap();
    let whole = views(&project_with(meta.clone(), tasks.clone(), json!([])));
    let list = |v: Value| match v {
        Value::Array(items) => items.into_iter().map(task).collect(),
        other => panic!("not a list: {other}"),
    };
    let lazy = MemoryStore::new(
        list(tasks),
        Vec::new(),
        &serde_json::from_value(meta).unwrap(),
    )
    .unwrap();
    let unordered = filters(|_| {});
    let lazy = in_memory(lazy);
    let from_store = lazy_page(&lazy, &unordered)
        .unwrap()
        .expect("the store's page");
    assert_eq!(serde_json::to_value(from_store.tasks).unwrap(), whole);
    let of = |key: &str, field: &str| {
        whole
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["task"]["id"] == key)
            .unwrap()["derived"][field]
            .clone()
    };
    assert_eq!(of("T-2", "ready"), json!(true));
    assert_eq!(of("T-3", "waiting_for"), json!(["T-4"]));
    assert_eq!(of("T-3", "in_closed_sprint"), json!(true));
    assert_eq!(of("T-1", "required_by"), json!(["T-2"]));
    assert_eq!(of("T-1", "duplicated_by"), json!(["T-5"]));
    assert_eq!(of("T-3", "related_by"), json!(["T-2"]));
    assert_eq!(of("T-6", "waiting_for"), json!(["T-9"]));
}

#[test]
fn sprints_backlog_release_and_component() {
    let p = project_with(
        json!({"sprints": [{"id": "Alpha", "release": "1.0"}], "releases": [{"id": "1.0"}, {"id": "2.0"}]}),
        json!([
            {"id": "T-1", "sprint": "alpha", "components": ["api"]},
            {"id": "T-2", "release": "2.0"},
            {"id": "T-3", "sprint": "Gone"}
        ]),
        json!([]),
    );
    assert_eq!(
        ids(
            &p,
            &Filters {
                sprint: vec!["ALPHA".into()],
                ..Filters::default()
            }
        ),
        ["T-1"]
    );
    assert_eq!(
        ids(
            &p,
            &Filters {
                backlog: true,
                ..Filters::default()
            }
        ),
        ["T-2", "T-3"]
    );
    assert_eq!(
        ids(
            &p,
            &Filters {
                release: vec!["1.0".into()],
                ..Filters::default()
            }
        ),
        ["T-1"]
    );
    assert_eq!(
        ids(
            &p,
            &Filters {
                release: vec!["1.0".into(), "2.0".into()],
                ..Filters::default()
            }
        ),
        ["T-1", "T-2"]
    );
    assert_eq!(
        ids(
            &p,
            &Filters {
                component: vec!["api".into()],
                ..Filters::default()
            }
        ),
        ["T-1"]
    );
    let unknown = list_matching(
        &p,
        &Filters {
            sprint: vec!["Nope".into()],
            ..Filters::default()
        },
    )
    .unwrap_err();
    assert_eq!(
        (unknown.to_string(), unknown.code()),
        ("no sprint 'Nope'; the sprints: Alpha".into(), 2)
    );
    assert!(
        list_matching(
            &p,
            &Filters {
                release: vec!["1.0".into(), "9".into()],
                ..Filters::default()
            }
        )
        .is_err()
    );
}

#[test]
fn agents_pull_requests_and_work_together() {
    let p = project(json!([
        {"id": "T-1", "status": "done", "started_by": "alice", "pr": {"number": 1}},
        {"id": "T-2", "status": "done", "agent": "alice", "pr": {"number": 1}, "merged_at": M},
        {"id": "T-3", "status": "todo", "with": "user"}
    ]));
    assert_eq!(
        ids(
            &p,
            &Filters {
                agent: vec!["alice".into()],
                ..Filters::default()
            }
        ),
        ["T-1", "T-2"]
    );
    assert_eq!(
        ids(
            &p,
            &Filters {
                in_pr: true,
                ..Filters::default()
            }
        ),
        ["T-1"]
    );
    assert_eq!(
        ids(
            &p,
            &Filters {
                with_user: true,
                ..Filters::default()
            }
        ),
        ["T-3"]
    );
}

#[test]
fn the_archive_lists_instead_with_archived() {
    let p = project_with(
        json!({}),
        json!([{"id": "T-2"}]),
        json!([{"id": "T-1", "status": "done"}]),
    );
    assert_eq!(
        ids(
            &p,
            &Filters {
                archived: true,
                ..Filters::default()
            }
        ),
        ["T-1"]
    );
}

#[test]
fn views_derive_what_applies_and_leave_out_the_rest() {
    let p = project_with(
        json!({}),
        json!([
            {"id": "T-2", "status": "todo", "dependencies": ["T-1"]},
            {"id": "T-3", "status": "todo", "dependencies": ["T-2"], "priority": "P0"},
            {"id": "T-4", "status": "blocked", "waiting_on": "user"},
            {"id": "T-5", "status": "done", "pr": {"number": 2}}
        ]),
        json!([{"id": "T-1", "status": "done"}]),
    );
    let views = json!(task_views(&p, &Filters::default()).unwrap());
    assert_eq!(
        views[0]["derived"],
        json!({
            "kind": "todo", "ready": true, "waiting_for": [], "priority": "P2", "effective_review": "async", "archived": false,
            "agent_work": true, "required_by": ["T-3"],
            "linked": [
                {"id": "T-1", "name": "", "status": "done", "kind": "done", "archived": true},
                {"id": "T-3", "name": "", "status": "todo", "kind": "todo", "archived": false}
            ]
        })
    );
    assert_eq!(views[1]["derived"]["waiting_for"], json!(["T-2"]));
    assert_eq!(
        views[1]["derived"]["waiting"],
        json!({"on": "dependencies"})
    );
    assert_eq!(views[2]["derived"]["waiting_on"], json!("user"));
    assert_eq!(views[2]["derived"]["waiting"], json!({"on": "user"}));
    assert_eq!(views[2]["derived"]["needs_you"], json!("blocked"));
    assert_eq!(views[2]["derived"]["agent_work"], json!(false));
    assert_eq!(views[3]["derived"]["stage"], json!("in_pr"));
    assert_eq!(
        views[0]["derived"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        [
            "kind",
            "required_by",
            "linked",
            "ready",
            "waiting_for",
            "priority",
            "effective_review",
            "archived",
            "agent_work"
        ]
    );
}

#[test]
fn a_cards_view_leaves_out_what_only_the_details_show_and_keeps_the_latest_review_note() {
    let p = project(json!([
        {"id": "T-1", "name": "Shown", "status": "in_review", "description": "long words",
         "files": ["a.rs"], "requirements": ["R-1"], "use_cases": ["UC-1"], "labels": ["ui"],
         "sprint_history": [{"sprint": "S1"}], "dependencies": ["T-2"],
         "started_at": "2026-01-01T10:00:00Z", "completed_at": "2026-01-01T11:00:00Z",
         "notes": [
            {"at": "2026-01-01T10:00:00Z", "kind": "review", "text": "Check the old one."},
            {"at": "2026-01-02T10:00:00Z", "kind": "handoff", "text": "Left."},
            {"at": "2026-01-03T10:00:00Z", "kind": "review", "text": "Check this."}
         ]},
        {"id": "T-2", "name": "Needed", "status": "done"}
    ]));
    let views = task_views(&p, &Filters::default()).unwrap();
    let whole = views
        .into_iter()
        .find(|v| v.id() == Some(&tid("T-1")))
        .unwrap();
    assert_ne!(whole.derived.linked.len(), 0);
    let card = json!(whole.clone().as_card());
    for gone in [
        "description",
        "files",
        "requirements",
        "use_cases",
        "sprint_history",
    ] {
        assert_eq!(card["task"].get(gone), None, "{gone}");
    }
    assert_eq!(
        card["task"]["notes"],
        json!([{"at": "2026-01-03T10:00:00Z", "kind": "review", "text": "Check this."}])
    );
    assert_eq!(card["derived"].get("linked"), None);
    assert_eq!(card["derived"].get("work"), None);
    let mut kept = json!(whole);
    for part in ["task", "derived"] {
        for field in [
            "description",
            "files",
            "requirements",
            "use_cases",
            "sprint_history",
            "notes",
            "linked",
            "work",
        ] {
            kept[part].as_object_mut().unwrap().remove(field);
        }
    }
    let mut shown = card.clone();
    shown["task"].as_object_mut().unwrap().remove("notes");
    assert_eq!(shown, kept, "the rest as the whole view has it");
    let without_review =
        project(json!([{"id": "T-3", "status": "todo", "notes": [{"kind": "note", "text": "x"}]}]));
    let card = json!(
        task_views(&without_review, &Filters::default()).unwrap()[0]
            .clone()
            .as_card()
    );
    assert_eq!(card["task"].get("notes"), None, "no review note, no notes");
}

#[test]
fn a_cards_view_should_keep_the_tasks_it_waits_for_among_those_it_links() {
    let p = project(json!([
        {"id": "T-1", "name": "Waiting", "status": "todo",
         "dependencies": ["T-2", "T-3"], "related": ["T-4"]},
        {"id": "T-2", "name": "Unfinished", "status": "todo"},
        {"id": "T-3", "name": "Finished", "status": "done"},
        {"id": "T-4", "name": "Related", "status": "todo"}
    ]));
    let card = task_views(&p, &Filters::default())
        .unwrap()
        .into_iter()
        .find(|v| v.id() == Some(&tid("T-1")))
        .unwrap()
        .as_card();
    let linked: Vec<(&str, &str)> = card
        .derived
        .linked
        .iter()
        .map(|l| (l.id.as_str(), l.name.as_str()))
        .collect();
    assert_eq!(linked, [("T-2", "Unfinished")]);
}

#[test]
fn a_rows_view_keeps_what_the_row_shows_its_description_cut_to_the_excerpt() {
    let long = "é".repeat(500);
    let p = project(json!([
        {"id": "T-1", "name": "Shown", "status": "in_review", "description": long,
         "files": ["a.rs"], "requirements": ["R-1"], "use_cases": ["UC-1"],
         "sprint_history": [{"sprint": "S1"}],
         "notes": [
            {"at": "2026-01-01T10:00:00Z", "kind": "review", "text": "Check the old one."},
            {"at": "2026-01-02T10:00:00Z", "kind": "handoff", "text": "Left."},
            {"at": "2026-01-03T10:00:00Z", "kind": "review", "text": "Check this."},
            {"at": "2026-01-04T10:00:00Z", "kind": "outcome", "text": "Done."},
            {"at": "2026-01-05T10:00:00Z", "kind": "note", "text": "Aside."}
         ]},
        {"id": "T-2", "status": "todo", "description": "short", "notes": [{"kind": "note", "text": "x"}]}
    ]));
    let views = task_views(&p, &Filters::default()).unwrap();
    let row = json!(views[0].clone().as_row());
    assert_eq!(row["task"].get("files"), None);
    assert_eq!(row["task"].get("sprint_history"), None);
    assert_eq!(row["task"]["requirements"], json!(["R-1"]));
    assert_eq!(row["task"]["use_cases"], json!(["UC-1"]));
    assert_eq!(row["task"]["description"], json!("é".repeat(400)));
    assert_eq!(
        row["task"]["notes"],
        json!([
            {"at": "2026-01-03T10:00:00Z", "kind": "review", "text": "Check this."},
            {"at": "2026-01-04T10:00:00Z", "kind": "outcome", "text": "Done."}
        ])
    );
    assert_eq!(json!(row["derived"]), json!(views[0].derived));
    let short = json!(views[1].clone().as_row());
    assert_eq!(short["task"]["description"], "short");
    assert_eq!(
        short["task"].get("notes"),
        None,
        "no note a row shows, no notes"
    );
}

#[test]
fn deps_say_what_a_task_waits_for_and_what_waits_for_it_archived_ones_too() {
    for open in [project_with, read_by_name] {
        deps_of_a_project(&open(
            json!({}),
            json!([
                {"id": "T-2", "name": "Two", "status": "todo", "dependencies": ["T-1", "T-9", "T-6"]},
                {"id": "T-5", "name": "Live", "status": "todo", "dependencies": ["T-2"]},
                {"id": "T-6", "name": "Six", "status": "done"},
                {"id": "T-8", "name": "Other", "status": "todo"}
            ]),
            json!([
                {"id": "T-1", "name": "Old", "status": "done"},
                {"id": "T-3", "name": "Older", "status": "done", "dependencies": ["T-2"]}
            ]),
        ));
    }
}

#[test]
fn a_migrated_project_has_no_phases_so_their_order_is_the_tasks_number() {
    let page = |order| TaskPage {
        order,
        ..TaskPage::default()
    };
    let cases = [
        (Some(TaskOrder::Phase), true, Some(TaskOrder::Key)),
        (Some(TaskOrder::Phase), false, Some(TaskOrder::Phase)),
        (
            Some(TaskOrder::ReadyFirst),
            true,
            Some(TaskOrder::ReadyFirst),
        ),
        (None, true, None),
    ];
    for (asked, migrated, ordered) in cases {
        assert_eq!(
            without_phases(page(asked), migrated).order,
            ordered,
            "{asked:?}, migrated {migrated}"
        );
    }
}

fn deps_of_a_project(p: &Project) {
    assert_eq!(
        json!(task_dependencies(p, &tid("T-2")).unwrap()),
        json!({
            "id": "T-2",
            "waits_for": [
                {"id": "T-1", "status": "done, archived", "name": "Old"},
                {"id": "T-9", "status": "missing", "name": ""},
                {"id": "T-6", "status": "done", "name": "Six"}
            ],
            "waited_on_by": [
                {"id": "T-5", "status": "todo", "name": "Live"},
                {"id": "T-3", "status": "done, archived", "name": "Older"}
            ]
        })
    );
    assert_eq!(task_dependencies(p, &tid("T-1")).unwrap().waits_for, []);
    assert_eq!(
        task_dependencies(p, &tid("T-7")).unwrap_err(),
        Error::NotFound("no task T-7".into())
    );
}
