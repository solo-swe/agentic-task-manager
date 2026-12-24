//! Section 23: what 0.6 adds (its ADR-011), on atm's own queries (ATM-1223): a list or a board column ordered by the
//! task's own fields from an index the schema declares (SDB-IN-14), labels and components found by their elements, with
//! IDs and counts (SDB-IN-15), counts by value, and the index added to a database that had none, by a lens

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::time::Instant;

use sidedb::{
    CountQuery, Database, FieldType, Item, ItemId, Items, KindSchema, Lens, Order, Query, Scalar, Schema,
    SchemaChange, SortKey, Value,
};

use super::{Db, Draft, Res, count, every_page, ids, import, open, repo};

const TASKS: usize = 10_000;
/// Status kinds, in the share each has of the tasks
const KINDS: [&str; 10] = [
    "todo", "todo", "todo", "todo", "todo", "active", "review", "blocked", "done", "done",
];

/// A task's priority rank, as atm's vocabulary ranks it: P0 first, none counted as the default P2
const RANK: &str = "!has(item.fields.priority) ? 2 : item.fields.priority == 'P0' ? 0 : \
    item.fields.priority == 'P1' ? 1 : item.fields.priority == 'P3' ? 3 : 2";
/// The kind of a task's status, held as `{id, kind}` as atm holds it
const KIND: &str = "has(item.fields.status) && has(item.fields.status.kind) ? item.fields.status.kind : 'none'";
/// atm's ready rule on the status's kind
const READY: &str = "has(item.fields.status) && has(item.fields.status.kind) && item.fields.status.kind == 'todo' && \
    !neighbors.exists(n, n.edge.rel == 'depends_on' && n.edge.from == item.id && !n.item.deleted && \
    !(has(n.item.fields.status) && has(n.item.fields.status.kind) && n.item.fields.status.kind == 'done'))";

/// The board's To Do column: the ready first, then by priority and number (atm's `ReadyFirst`)
fn ready_first() -> Order {
    Order::by([SortKey::descending("ready"), "rank".into(), "number".into()])
}

/// The List's priority sort (atm's `Priority`)
fn by_priority() -> Order {
    Order::by(["rank", "number"])
}

/// atm's task as 0.6 can index it: the status's kind, the rank and ready derived; labels and components lists indexed
fn task_kind() -> KindSchema {
    KindSchema::new()
        .field("key", FieldType::Scalar)
        .index("key")
        .field("number", FieldType::Scalar)
        .index("number")
        .field("status", FieldType::Scalar)
        .field("priority", FieldType::Scalar)
        .index("priority")
        // A scalar holding a list, as atm writes a task's labels
        .field("labels", FieldType::Scalar)
        .index("labels")
        .field("components", FieldType::Scalar)
        .index("components")
        .field("sprint", FieldType::Scalar)
        .index("sprint")
        .field("started_at", FieldType::Scalar)
        .index("started_at")
        .link("depends_on", ["task"])
        .derived("kind", KIND)
        .derived("rank", RANK)
        .derived("ready", READY)
}

fn indexes(kind: KindSchema) -> KindSchema {
    kind.index_by(ready_first_keys())
        .index_by(["rank", "number"])
        .index_by([SortKey::descending("started_at")])
}

fn ready_first_keys() -> [SortKey; 3] {
    [SortKey::descending("ready"), "rank".into(), "number".into()]
}

fn status(kind: &str) -> Scalar {
    let mut m = BTreeMap::new();
    m.insert("id".to_string(), Scalar::from(kind));
    m.insert("kind".to_string(), Scalar::from(kind));
    Scalar::Map(m)
}

/// The facts a task is written with, kept to work out each answer the slow way
#[derive(Clone)]
struct Truth {
    number: i64,
    kind: &'static str,
    rank: i64,
    labels: Vec<String>,
    components: Option<String>,
    sprint: Option<String>,
    depends_on: Option<usize>,
}

fn truths() -> Vec<Truth> {
    (0..TASKS)
        .map(|i| Truth {
            number: i64::try_from(i).unwrap_or(0) + 1,
            kind: KINDS[i % KINDS.len()],
            rank: if i % 5 == 4 { 2 } else { i64::try_from(i % 4).unwrap_or(0) },
            labels: if i % 7 == 0 {
                Vec::new()
            } else if i % 10 == 1 {
                vec!["ui".into(), format!("area{}", i % 50)]
            } else {
                vec![format!("area{}", i % 50)]
            },
            components: match i % 3 {
                0 => Some("cli".into()),
                1 => Some("dashboard".into()),
                _ => None,
            },
            sprint: (i % 11 != 0).then(|| format!("S{}", i % 6)),
            depends_on: (i % 4 == 1).then(|| i - 1),
        })
        .collect()
}

fn drafts(truths: &[Truth]) -> Vec<Draft> {
    truths
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let mut d = Draft::create("task")
                .set("key", format!("ATM-{}", t.number))
                .set("number", t.number)
                .set("status", status(t.kind));
            if i % 5 != 4 {
                d = d.set("priority", format!("P{}", t.rank));
            }
            if !t.labels.is_empty() {
                d = d.set(
                    "labels",
                    Scalar::List(t.labels.iter().map(|l| Scalar::from(l.as_str())).collect()),
                );
            }
            if let Some(c) = &t.components {
                // A scalar holding a list, as atm writes a task's components
                d = d.set("components", Scalar::List(vec![Scalar::from(c.as_str())]));
            }
            if let Some(s) = &t.sprint {
                d = d.set("sprint", s.as_str());
            }
            if t.kind == "active" {
                d = d.set("started_at", format!("2026-12-{:02}T{:02}:00:00Z", 1 + i % 28, i % 24));
            }
            d
        })
        .collect()
}

/// Each task's `depends_on` link, in one transaction
fn link(db: &Db, ids: &[ItemId], truths: &[Truth]) -> Res<()> {
    let links: Vec<Draft> = truths
        .iter()
        .enumerate()
        .filter_map(|(i, t)| t.depends_on.map(|d| Draft::update(ids[i]).link("depends_on", ids[d])))
        .collect();
    import(db, &links)?;
    Ok(())
}

/// Whether each task is ready, worked out the slow way
fn ready_of(truths: &[Truth]) -> Vec<bool> {
    truths
        .iter()
        .map(|t| t.kind == "todo" && t.depends_on.is_none_or(|d| truths[d].kind == "done"))
        .collect()
}

fn number_of(item: &Item) -> i64 {
    match item.field("number") {
        Some(Value::Scalar(Scalar::Int(n))) => *n,
        _ => -1,
    }
}

fn pct(found: usize, of: usize) -> String {
    if found == of { "the same".into() } else { format!("DIFFERENT ({found} against {of})") }
}

pub fn section(work: &Path) -> Res<()> {
    println!("\n## 23. What 0.6 adds: orders by the task's own fields, lists found by their elements, counts by value");
    let truths = truths();
    let s = open(
        &repo(work, "new-in-06")?,
        &SchemaChange::first().kind("task", indexes(task_kind())),
    )?;
    let t = Instant::now();
    let ids_written = import(&s, &drafts(&truths))?;
    link(&s, &ids_written, &truths)?;
    println!("- {TASKS} tasks with their links, in two transactions: {:?}", t.elapsed());
    let mut ready = ready_of(&truths);

    // The board's To Do column, a page at a time, against the slow way
    let todo = Query::kind("task").eq("kind", "todo");
    let expected = |ready: &[bool]| -> Vec<i64> {
        let mut todo: Vec<(bool, i64, i64)> = truths
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == "todo")
            .map(|(i, t)| (!ready[i], t.rank, t.number))
            .collect();
        todo.sort_unstable();
        todo.into_iter().map(|(_, _, n)| n).collect()
    };
    let t = Instant::now();
    let first = s.items().list(&todo.clone().order(ready_first()).limit(50))?;
    println!(
        "- the To Do column's first page of 50, ready first then by priority and number: {:?}",
        t.elapsed()
    );
    let want = expected(&ready);
    let got: Vec<i64> = first.entries.iter().map(number_of).collect();
    println!("  its 50 against the slow way: {}", pct_list(&got, &want[..50]));
    let t = Instant::now();
    let (all, pages) = every_page(&s, &todo.clone().order(ready_first()).limit(50), |_| Ok(()))?;
    let took = t.elapsed();
    let numbers = numbers_of(&s, &all)?;
    println!(
        "- every page of it: {pages} pages, {} tasks, {took:?} ({:?} a page), in order: {}",
        all.len(),
        took / pages,
        pct_list(&numbers, &want)
    );
    let t = Instant::now();
    let count_todo = count(&s, &todo)?;
    println!("- its count: {count_todo} in {:?}", t.elapsed());

    // A task it waited on done: the waiting task moves up among the ready
    let waiting = truths
        .iter()
        .enumerate()
        .find(|(i, t)| t.kind == "todo" && !ready[*i] && t.depends_on.is_some())
        .map(|(i, _)| i)
        .ok_or("a waiting task")?;
    let blocker = truths[waiting].depends_on.ok_or("its dependency")?;
    let t = Instant::now();
    Draft::update(ids_written[blocker]).set("status", status("done")).write(&s)?;
    let wrote = t.elapsed();
    let mut moved = truths.clone();
    moved[blocker].kind = "done";
    ready = ready_of(&moved);
    let want_after = {
        let mut todo: Vec<(bool, i64, i64)> = moved
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == "todo")
            .map(|(i, t)| (!ready[i], t.rank, t.number))
            .collect();
        todo.sort_unstable();
        todo.into_iter().map(|(_, _, n)| n).collect::<Vec<i64>>()
    };
    let (after, _) = every_page(&s, &todo.clone().order(ready_first()).limit(500), |_| Ok(()))?;
    println!(
        "- task {} done (written in {wrote:?}): task {} ready, the column in order after it: {}",
        truths[blocker].number,
        truths[waiting].number,
        pct_list(&numbers_of(&s, &after)?, &want_after)
    );

    // Where atm's page starts at a count (`start`), not a position: the IDs before it read, then the page
    let t = Instant::now();
    let skipped = s.items().ids(&todo.clone().order(ready_first()).limit(2_500))?;
    let position = skipped.next.ok_or("a position after 2,500")?;
    let page = s.items().list(&todo.clone().order(ready_first()).after(position).limit(50))?;
    println!(
        "- a page of 50 from the 2,500th, by reading 2,500 IDs first: {:?} ({} tasks, in order: {})",
        t.elapsed(),
        page.entries.len(),
        pct_list(&page.entries.iter().map(number_of).collect::<Vec<_>>(), &want_after[2_500..2_550])
    );

    // The List by priority, filtered by a label: a page, its count, and the label found as an element
    let ui = Query::kind("task").eq("labels", "ui");
    let t = Instant::now();
    let ui_page = s.items().list(&ui.clone().order(by_priority()).limit(50))?;
    let ui_count = count(&s, &ui)?;
    let mut want_ui: Vec<(i64, i64)> = truths
        .iter()
        .filter(|t| t.labels.iter().any(|l| l == "ui"))
        .map(|t| (t.rank, t.number))
        .collect();
    want_ui.sort_unstable();
    println!(
        "- label ui, by priority: a page of 50 and the count ({ui_count}) in {:?}; count {}, page {}",
        t.elapsed(),
        pct(ui_count, want_ui.len()),
        pct_list(
            &ui_page.entries.iter().map(number_of).collect::<Vec<_>>(),
            &want_ui.iter().take(50).map(|(_, n)| *n).collect::<Vec<_>>()
        )
    );
    let both = count(&s, &Query::kind("task").eq("labels", "ui").eq("labels", "area11"))?;
    let want_both = truths.iter().filter(|t| t.labels.iter().any(|l| l == "ui") && t.labels.iter().any(|l| l == "area11")).count();
    let either = count(
        &s,
        &Query::kind("task").is_in("labels", [Scalar::from("area1"), Scalar::from("area2")]),
    )?;
    let want_either = truths.iter().filter(|t| t.labels.iter().any(|l| l == "area1" || l == "area2")).count();
    let t = Instant::now();
    let none = count(&s, &Query::kind("task").empty("labels"))?;
    let none_took = t.elapsed();
    let want_none = truths.iter().filter(|t| t.labels.is_empty()).count();
    println!(
        "- ui and area11: {both} ({}); area1 or area2: {either} ({}); no label: {none} in {none_took:?} ({})",
        pct(both, want_both),
        pct(either, want_either),
        pct(none, want_none)
    );
    let cli = count(&s, &Query::kind("task").eq("components", "cli"))?;
    let want_cli = truths.iter().filter(|t| t.components.as_deref() == Some("cli")).count();
    println!("- component cli, a scalar holding a list: {cli} ({})", pct(cli, want_cli));
    let unsprinted = count(&s, &Query::kind("task").eq("sprint", Scalar::Null))?;
    let want_unsprinted = truths.iter().filter(|t| t.sprint.is_none()).count();
    println!(
        "- eq sprint null, the sprint never set: {unsprinted} ({})",
        pct(unsprinted, want_unsprinted)
    );

    // Counts by value: the page's filter tallies
    for (field, query) in [
        ("labels", Query::kind("task")),
        ("kind", Query::kind("task")),
        ("priority", Query::kind("task")),
        ("labels", Query::kind("task").eq("sprint", "S1")),
        ("components", Query::kind("task").eq("kind", "todo")),
    ] {
        let t = Instant::now();
        let counted = s.items().count_by(&CountQuery::new(query, field))?;
        let took = t.elapsed();
        let values = counted.entries.len();
        let unset = counted.entries.iter().find(|c| c.value.is_none()).map_or(0, |c| c.count);
        let first: Vec<String> = counted.entries.iter().take(3).map(ToString::to_string).collect();
        println!(
            "- count_by {field}: {values} values ({unset} with none) in {took:?}; first: {}",
            first.join(", ")
        );
    }
    let by_label = s.items().count_by(&CountQuery::new(Query::kind("task"), "labels"))?;
    let ui_counted = by_label
        .entries
        .iter()
        .find(|c| c.value == Some(Scalar::from("ui")))
        .map_or(0, |c| usize::try_from(c.count).unwrap_or(0));
    println!("  ui counted by value: {ui_counted} ({})", pct(ui_counted, want_ui.len()));

    // A status change, with three declared indexes and the derived fields
    let todo_ids = ids(&s, &todo.clone().limit(200))?;
    let t = Instant::now();
    for id in &todo_ids {
        Draft::update(*id).set("status", status("active")).write(&s)?;
    }
    println!("- 200 status changes: {:?} each", t.elapsed() / 200);
    drop(s);

    lens_section(work, &truths)?;
    Ok(())
}

fn pct_list(got: &[i64], want: &[i64]) -> String {
    if got == want {
        "the same".into()
    } else {
        let first = got.iter().zip(want).position(|(a, b)| a != b);
        format!(
            "DIFFERENT ({} against {}, first apart at {first:?})",
            got.len(),
            want.len()
        )
    }
}

fn numbers_of(s: &Db, read: &[ItemId]) -> Res<Vec<i64>> {
    let mut numbers = Vec::with_capacity(read.len());
    for item in s.items().show(read)? {
        numbers.push(number_of(&item?));
    }
    Ok(numbers)
}

/// A database made without `index_by`, as atm's are today: the same order sorted without an index, then the index
/// added by a lens, as atm's next schema version would
fn lens_section(work: &Path, truths: &[Truth]) -> Res<()> {
    let s = open(&repo(work, "new-in-06-lens")?, &SchemaChange::first().kind("task", task_kind()))?;
    let written = import(&s, &drafts(truths))?;
    link(&s, &written, truths)?;
    let todo = Query::kind("task").eq("kind", "todo");
    let t = Instant::now();
    let first = s.items().list(&todo.clone().order(ready_first()).limit(50))?;
    println!(
        "- without a declared index, the To Do column's first page: {:?} ({} tasks)",
        t.elapsed(),
        first.entries.len()
    );
    let t = Instant::now();
    s.items().ids(&todo.clone().order(ready_first()).limit(2_550))?;
    println!("- and 2,550 IDs of it: {:?}", t.elapsed());
    let parent = s
        .schema()
        .list()?
        .filter_map(Result::ok)
        .find(|v| v.parent.is_none())
        .ok_or("a first version")?;
    let t = Instant::now();
    s.schema().update(
        &SchemaChange::new(
            Lens::new()
                .index_by("task", ready_first_keys())
                .index_by("task", ["rank", "number"]),
        )
        .parent(parent.id),
    )?;
    println!("- the indexes added by a lens, on {TASKS} tasks: {:?}", t.elapsed());
    let t = Instant::now();
    let again = s.items().list(&todo.clone().order(ready_first()).limit(50))?;
    let same: HashSet<ItemId> = first.entries.iter().map(Item::id).collect();
    println!(
        "- then the first page: {:?}, the same tasks: {}",
        t.elapsed(),
        again.entries.iter().all(|i| same.contains(&i.id()))
    );
    let t = Instant::now();
    s.items().ids(&todo.clone().order(ready_first()).limit(2_550))?;
    println!("- and 2,550 IDs of it: {:?}", t.elapsed());
    match s.items().list(&Query::kind("task").order(Order::by(["labels"])).limit(5)) {
        Ok(_) => println!("- an order by a list: TAKEN"),
        Err(e) => println!("- an order by a list: refused ({e})"),
    }
    Ok(())
}
