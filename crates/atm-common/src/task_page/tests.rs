use super::*;
use serde_json::{Value, json};

fn task(v: Value) -> Task {
    serde_json::from_value(v).expect("a task")
}

/// Four tasks: number 2 created first and updated last, 3 with no times, 1 and 4 in between
fn tasks() -> Vec<Task> {
    vec![
        task(json!({"id": "T-3", "number": 3, "name": "three"})),
        task(
            json!({"id": "T-1", "number": 1, "name": "one", "created_at": "2026-01-02T00:00:00Z",
            "updated_at": "2026-01-03T00:00:00Z"}),
        ),
        task(
            json!({"id": "T-4", "number": 4, "name": "four", "created_at": "2026-01-04T00:00:00Z",
            "updated_at": "2026-01-04T00:00:00Z"}),
        ),
        task(
            json!({"id": "T-2", "number": 2, "name": "two", "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-09T00:00:00Z"}),
        ),
    ]
}

fn names(tasks: &[&Task]) -> Vec<String> {
    tasks
        .iter()
        .map(|t| t.name().unwrap_or("").to_string())
        .collect()
}

fn page(order: Option<TaskOrder>, start: u32, size: Option<&str>) -> TaskPage {
    TaskPage {
        order,
        start: ListCount::new(start),
        size: size.map(|s| PageSize::parse(s).expect("a size")),
    }
}

fn vocab() -> Vocabulary {
    Vocabulary::default()
}

#[test]
fn each_order_puts_a_task_without_its_time_last() {
    let all = tasks();
    for (order, expected) in [
        (TaskOrder::Key, ["one", "two", "three", "four"]),
        (TaskOrder::RecentlyUpdated, ["two", "four", "one", "three"]),
        (TaskOrder::RecentlyCreated, ["four", "one", "two", "three"]),
    ] {
        let mut listed: Vec<&Task> = all.iter().collect();
        order.sort(&mut listed, &vocab(), &HashSet::new());
        assert_eq!(names(&listed), expected, "{order:?}");
    }
}

/// ATM-1237: the List's priority sort and the board's columns' orders: the most urgent priority first (a task without
/// one the default's), the ready tasks first, the last started, the last completed
#[test]
fn the_lists_and_the_boards_orders() {
    let all = [
        task(
            json!({"id": "T-1", "number": 1, "name": "one", "priority": "P3", "started_at": "2026-01-02T00:00:00Z"}),
        ),
        task(
            json!({"id": "T-2", "number": 2, "name": "two", "completed_at": "2026-01-05T00:00:00Z",
                   "started_at": "2026-01-01T00:00:00Z"}),
        ),
        task(json!({"id": "T-3", "number": 3, "name": "three", "priority": "P0"})),
        task(
            json!({"id": "T-4", "number": 4, "name": "four", "priority": "P3",
                   "completed_at": "2026-01-03T00:00:00Z"}),
        ),
    ];
    let ready: HashSet<TaskId> =
        [TaskId::parse("T-4").unwrap(), TaskId::parse("T-2").unwrap()].into();
    for (order, expected) in [
        (TaskOrder::Priority, ["three", "two", "one", "four"]),
        (TaskOrder::ReadyFirst, ["two", "four", "three", "one"]),
        (TaskOrder::RecentlyStarted, ["one", "two", "three", "four"]),
        (
            TaskOrder::RecentlyCompleted,
            ["two", "four", "one", "three"],
        ),
    ] {
        let mut listed: Vec<&Task> = all.iter().collect();
        order.sort(&mut listed, &vocab(), &ready);
        assert_eq!(names(&listed), expected, "{order:?}");
    }
    assert!(TaskOrder::ReadyFirst.needs_ready());
    assert!(!TaskOrder::Priority.needs_ready());
}

/// ATM-1240: before task keys, the key order reads an ID as a prefix and a number (T-2 before T-10); the phase order
/// puts an unmigrated project's tasks by phase, one without a phase last, then by key
#[test]
fn the_key_order_before_task_keys_and_the_phase_order() {
    let all = [
        task(json!({"id": "T-10", "name": "ten", "phase": 0})),
        task(json!({"id": "T-2", "name": "two", "phase": 1})),
        task(json!({"id": "T-9", "name": "nine"})),
        task(json!({"id": "T-3", "name": "three", "phase": 0})),
    ];
    for (order, expected) in [
        (TaskOrder::Key, ["two", "three", "nine", "ten"]),
        (TaskOrder::Phase, ["three", "ten", "two", "nine"]),
    ] {
        let mut listed: Vec<&Task> = all.iter().collect();
        order.sort(&mut listed, &vocab(), &HashSet::new());
        assert_eq!(names(&listed), expected, "{order:?}");
    }
    assert_eq!(TaskOrder::named("phase").unwrap(), TaskOrder::Phase);
}

#[test]
fn a_page_is_cut_after_its_order_and_its_total_counts_the_whole_list() {
    let all = tasks();
    let listed = || all.iter().collect::<Vec<&Task>>();
    for (page, expected) in [
        // The default: the whole list as the store keeps it
        (TaskPage::default(), vec!["three", "one", "four", "two"]),
        (page(Some(TaskOrder::Key), 0, Some("2")), vec!["one", "two"]),
        (
            page(Some(TaskOrder::Key), 2, Some("2")),
            vec!["three", "four"],
        ),
        // The last page is short, and past the end there is none
        (page(Some(TaskOrder::Key), 3, Some("2")), vec!["four"]),
        (page(Some(TaskOrder::Key), 4, Some("2")), vec![]),
        (page(Some(TaskOrder::Key), 1_000, None), vec![]),
        // A start without a size reads to the end; a size without an order cuts the store's order
        (
            page(Some(TaskOrder::RecentlyUpdated), 1, None),
            vec!["four", "one", "three"],
        ),
        (page(None, 0, Some("1")), vec!["three"]),
        // A page of none (ATM-1218): no task, the total still counted
        (page(None, 0, Some("0")), vec![]),
    ] {
        let (cut, total) = page.of(listed(), &vocab(), &HashSet::new());
        assert_eq!(names(&cut), expected, "{page:?}");
        assert_eq!(total, ListCount::new(4), "{page:?}");
    }
    assert_eq!(
        TaskPage::default().of(Vec::new(), &vocab(), &HashSet::new()),
        (Vec::new(), ListCount::new(0))
    );
}

#[test]
fn an_order_a_start_and_a_size_are_parsed_from_a_query() {
    assert_eq!(
        TaskOrder::named("recently_created").unwrap(),
        TaskOrder::RecentlyCreated
    );
    for (name, order) in [
        ("priority", TaskOrder::Priority),
        ("ready_first", TaskOrder::ReadyFirst),
        ("recently_started", TaskOrder::RecentlyStarted),
        ("recently_completed", TaskOrder::RecentlyCompleted),
    ] {
        assert_eq!(TaskOrder::named(name).unwrap(), order);
    }
    assert!(TaskOrder::named("name").is_err());
    assert_eq!(ListCount::parse("0").unwrap(), ListCount::new(0));
    for refused in ["-1", "1.5", "", "x"] {
        assert!(ListCount::parse(refused).is_err(), "{refused}");
    }
    // A page of none (ATM-1218) to the most a page holds
    assert_eq!(PageSize::parse("0").unwrap().get(), 0);
    assert_eq!(PageSize::parse("1000").unwrap().get(), PageSize::MAX);
    for refused in ["1001", "-5", "ten", ""] {
        assert!(PageSize::parse(refused).is_err(), "{refused}");
    }
    assert_eq!(PageSize::new(50).unwrap().get(), 50);
    assert_eq!(PageSize::new(0).unwrap().get(), 0);
    assert!(PageSize::new(1001).is_err());
}

#[test]
fn a_count_holds_any_list_and_is_served_as_a_number() {
    assert_eq!(ListCount::of_len(usize::MAX), ListCount::new(u32::MAX));
    assert_eq!(serde_json::to_value(ListCount::new(12)).unwrap(), json!(12));
    assert_eq!(
        serde_json::to_value(TaskOrder::RecentlyUpdated).unwrap(),
        json!("recently_updated")
    );
}
