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

#[test]
fn each_order_puts_a_task_without_its_time_last() {
    let all = tasks();
    for (order, expected) in [
        (TaskOrder::Key, ["one", "two", "three", "four"]),
        (TaskOrder::RecentlyUpdated, ["two", "four", "one", "three"]),
        (TaskOrder::RecentlyCreated, ["four", "one", "two", "three"]),
    ] {
        let mut listed: Vec<&Task> = all.iter().collect();
        order.sort(&mut listed);
        assert_eq!(names(&listed), expected, "{order:?}");
    }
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
    ] {
        let (cut, total) = page.of(listed());
        assert_eq!(names(&cut), expected, "{page:?}");
        assert_eq!(total, ListCount::new(4), "{page:?}");
    }
    assert_eq!(
        TaskPage::default().of(Vec::new()),
        (Vec::new(), ListCount::new(0))
    );
}

#[test]
fn an_order_a_start_and_a_size_are_parsed_from_a_query() {
    assert_eq!(
        TaskOrder::named("recently_created").unwrap(),
        TaskOrder::RecentlyCreated
    );
    assert!(TaskOrder::named("name").is_err());
    assert_eq!(ListCount::parse("0").unwrap(), ListCount::new(0));
    for refused in ["-1", "1.5", "", "x"] {
        assert!(ListCount::parse(refused).is_err(), "{refused}");
    }
    assert_eq!(PageSize::parse("1").unwrap().get(), 1);
    assert_eq!(PageSize::parse("1000").unwrap().get(), PageSize::MAX);
    for refused in ["0", "1001", "-5", "ten"] {
        assert!(PageSize::parse(refused).is_err(), "{refused}");
    }
    assert_eq!(PageSize::new(50).unwrap().get(), 50);
    assert!(PageSize::new(0).is_err());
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
