//! ATM-1405's spike: does sidedb 0.9 carry atm's data? ATM-1377's spike of 0.8 on 0.9, with section 26 for what 0.9
//! adds (a `Repository::status` that never syncs, OR in queries: its ADR-019) and section 22 for a store an older
//! sidedb wrote. Each section prints what it found; the report is docs/sidedb-0.9-spike.md. Run:
//! `cargo run --release -- <an empty work folder>`

mod model;
mod new06;
mod new07;
mod new08;
mod new09;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sidedb::{
    Change, ChangesQuery, Clash, ClashQuery, Cursor, Database, EventQuery, EventRule, FieldType,
    GitRepository, HistoryQuery, Item, ItemId, Kind, KindSchema, Lens, LogQuery, Order, Query,
    Repository, RepositoryOptions, Revision, Scalar, SchemaChange, SearchQuery, Settings,
    SyncOptions, Update, Value, Width,
};

type Res<T> = Result<T, Box<dyn std::error::Error>>;
type Db = Database;

fn main() -> Res<()> {
    let args: Vec<String> = std::env::args().collect();
    // The child process of the change-feed section: one write, then the time it was made
    if args.get(1).map(String::as_str) == Some("write") {
        let db = open(Path::new(&args[2]), &model::schema())?;
        let id = Draft::create("task")
            .set("key", "ATM-900")
            .set("name", "from another process")
            .write(&db)?;
        println!("{} {id}", now_ms());
        return Ok(());
    }
    // `push <folder> <tasks>`: only the push's cost, for a store of that many tasks
    if args.get(1).map(String::as_str) == Some("push") {
        let work = PathBuf::from(args.get(2).ok_or("give an empty work folder")?);
        std::fs::create_dir_all(&work)?;
        let n: usize = args.get(3).map_or(Ok(10_000), |s| s.parse())?;
        push_section(&work, n)?;
        return Ok(());
    }
    // `reads`: 10,000 tasks in memory, then 2,000 reads of one item, alone, for a profiler
    if args.get(1).map(String::as_str) == Some("reads") {
        let mem = sidedb::InMemoryRepository::new();
        let s = mem
            .create_with(model::NAME)
            .schema(&model::schema_lean())
            .build()?;
        let ids = import(&s, &bulk_tasks(10_000, &["todo"]))?;
        let t = Instant::now();
        for i in 0..2_000 {
            get(&s, ids[i % ids.len()])?;
        }
        println!("- 2,000 reads of one item: {:?} each", t.elapsed() / 2_000);
        return Ok(());
    }
    // `old <repo>`: a store written by an older sidedb (0.3's spike's `stats` section), opened by 0.4
    if args.get(1).map(String::as_str) == Some("old") {
        return old_store(Path::new(
            args.get(2).ok_or("give the old store's repository")?,
        ));
    }
    // A watcher of the feeds section: ready, then the time it saw the next write, and its CPU time
    if args.get(1).map(String::as_str) == Some("watcher") {
        return watcher(Path::new(&args[2]));
    }
    // An agent of the many-agents section: `hammer <repo> <agent> <writes>`
    if args.get(1).map(String::as_str) == Some("hammer") {
        return hammer(Path::new(&args[2]), &args[3], args[4].parse()?);
    }
    // One section alone: `<section> <folder>`
    if let (Some(mode), Some(folder)) = (args.get(1), args.get(2)) {
        let work = PathBuf::from(folder);
        std::fs::create_dir_all(&work)?;
        match mode.as_str() {
            "stats" => return stats_section(&work),
            "agents" => return many_agents_section(&work),
            "incremental" => return incremental_section(&work),
            "links" => return links_section(&work),
            "events" => return derived_events_section(&work),
            "aggregates" => return aggregates_section(&work),
            "revisions" => return revisions_section(&work),
            "writes" => return write_cost_section(&work),
            "probe" => return per_call_probe(&work),
            "pages" => return pages_section(&work),
            "new05" => return new_in_05_section(&work),
            "new06" => return new06::section(&work),
            "new07" => return new07::section(&work),
            "new08" => return new08::section(&work),
            "new" => return new09::section(&work),
            "feeds" => {
                let n: usize = args.get(3).map_or(Ok(20), |s| s.parse())?;
                return feeds_section(&work, n);
            }
            _ => {}
        }
    }
    let work = PathBuf::from(args.get(1).ok_or("give an empty work folder")?);
    std::fs::create_dir_all(&work)?;
    let (a, b) = clones(&work)?;

    let sa = open(&a, &model::schema())?;
    let ids = model_section(&sa)?;
    let sb = sync_section(&a, &b, &sa, &ids)?;
    concurrent_section(&sa, &sb, &ids)?;
    feed_section(&a, &sa)?;
    history_section(&sa, ids.t1)?;
    drop((sa, sb));
    upgrade_section(&a, &b, &ids)?;
    schedule_section(&a, &b, &ids)?;
    bulk_section(&work)?;
    server_section(&a)?;
    stats_section(&work)?;
    feeds_section(&work, 20)?;
    many_agents_section(&work)?;
    incremental_section(&work)?;
    links_section(&work)?;
    derived_events_section(&work)?;
    aggregates_section(&work)?;
    revisions_section(&work)?;
    write_cost_section(&work)?;
    pages_section(&work)?;
    new_in_05_section(&work)?;
    new06::section(&work)?;
    new07::section(&work)?;
    new08::section(&work)?;
    new09::section(&work)?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// Opening, writing and reading

/// The clone's `atm` database: its own if it has one, else the remote's, pulled, else a new one with `schema`.
/// `schema` is given to an existing database too (idempotent for a version it keeps)
fn open(path: &Path, schema: &SchemaChange) -> Res<Db> {
    let repo = GitRepository::open(&RepositoryOptions::new(path))?;
    if let Ok(db) = repo.database(model::NAME) {
        return Ok(db);
    }
    let _ = repo.sync_with(&SyncOptions::new().now())?;
    if let Ok(db) = repo.database(model::NAME) {
        return Ok(db);
    }
    Ok(repo.create_with(model::NAME).schema(schema).build()?)
}

/// One operation of a change, kept so the same change can be written alone or as a line of a bulk import
#[derive(Clone)]
enum Op {
    Set(String, Scalar),
    SetText(String, String),
    InsertText(String, usize, String),
    Push(String, Scalar),
    Link(String, ItemId),
    Increment(String, f64),
}

#[derive(Clone)]
enum Target {
    Create(&'static str),
    Update(ItemId),
}

/// A change to one item: written alone with `write`, or with others in one transaction with `import`
#[derive(Clone)]
struct Draft {
    target: Target,
    ops: Vec<Op>,
    message: Option<String>,
}

impl Draft {
    fn create(kind: &'static str) -> Self {
        Draft {
            target: Target::Create(kind),
            ops: Vec::new(),
            message: None,
        }
    }
    fn update(id: ItemId) -> Self {
        Draft {
            target: Target::Update(id),
            ops: Vec::new(),
            message: None,
        }
    }
    fn set(mut self, field: impl Into<String>, value: impl Into<Scalar>) -> Self {
        self.ops.push(Op::Set(field.into(), value.into()));
        self
    }
    fn set_text(mut self, field: &str, text: impl Into<String>) -> Self {
        self.ops.push(Op::SetText(field.into(), text.into()));
        self
    }
    fn insert_text(mut self, field: &str, at: usize, text: impl Into<String>) -> Self {
        self.ops.push(Op::InsertText(field.into(), at, text.into()));
        self
    }
    fn push(mut self, field: &str, value: impl Into<Scalar>) -> Self {
        self.ops.push(Op::Push(field.into(), value.into()));
        self
    }
    fn link(mut self, rel: &str, target: ItemId) -> Self {
        self.ops.push(Op::Link(rel.into(), target));
        self
    }
    fn increment(mut self, field: impl Into<String>, by: f64) -> Self {
        self.ops.push(Op::Increment(field.into(), by));
        self
    }
    fn message(mut self, message: &str) -> Self {
        self.message = Some(message.into());
        self
    }

    fn change(&self) -> Change {
        let mut c = Change::new();
        for op in &self.ops {
            c = match op.clone() {
                Op::Set(f, v) => c.set(f, v),
                Op::SetText(f, t) => c.set_text(f, t),
                Op::InsertText(f, at, t) => c.insert_text(f, at, t),
                Op::Push(f, v) => c.push(f, v),
                Op::Link(r, t) => c.link(r, t),
                Op::Increment(f, by) => c.increment(f, by),
            };
        }
        if let Some(m) = &self.message {
            c = c.message(m.clone());
        }
        c
    }

    fn write(&self, db: &Db) -> Res<ItemId> {
        let change = self.change();
        Ok(match self.target {
            Target::Create(kind) => db.items().create(&Kind::new(kind), &change)?,
            Target::Update(id) => {
                let read = get(db, id)?;
                db.items().update(id, read.version(), &change)?;
                id
            }
        })
    }

    /// The change as a line of `Items::import`
    fn json(&self, db: &Db) -> Res<serde_json::Value> {
        use serde_json::json;
        let ops: Vec<serde_json::Value> = self
            .ops
            .iter()
            .map(|op| match op {
                Op::Set(f, v) => json!({"op": "set", "field": f, "value": scalar_json(v)}),
                Op::SetText(f, t) => json!({"op": "set_text", "field": f, "text": t}),
                Op::InsertText(f, at, t) => {
                    json!({"op": "insert_text", "field": f, "at": at, "text": t})
                }
                Op::Push(f, v) => json!({"op": "push", "field": f, "value": scalar_json(v)}),
                Op::Link(r, t) => json!({"op": "link", "rel": r, "target": t.to_string()}),
                Op::Increment(f, by) => json!({"op": "increment", "field": f, "by": by}),
            })
            .collect();
        let mut line = match self.target {
            Target::Create(kind) => json!({"create": kind, "ops": ops}),
            Target::Update(id) => json!({
                "update": id.to_string(),
                "read_at": get(db, id)?.version().to_string(),
                "ops": ops,
            }),
        };
        if let Some(m) = &self.message {
            line["message"] = json!(m);
        }
        Ok(line)
    }
}

fn scalar_json(v: &Scalar) -> serde_json::Value {
    serde_json::to_value(v).unwrap_or(serde_json::Value::Null)
}

// ---------------------------------------------------------------------------------------------------------------
// 21: what 0.5 adds: unsettled clashes listed and settled (ADR-010), a feed that tells of recovery, search by kind and
// in lists

/// Each update after `cursor`, by its variant's name, and the cursor after them
fn updates_since(db: &Db, cursor: Cursor) -> Res<(Vec<String>, Cursor)> {
    let mut seen = Vec::new();
    let mut last = cursor;
    for u in db.changes(&ChangesQuery::new().since(cursor))? {
        let u = u?;
        last = u.cursor();
        seen.push(match &u {
            Update::Item { .. } => "item".to_string(),
            Update::Clashes { clashes, .. } => format!("clashes({})", clashes.len()),
            Update::SyncFailed { .. } => "sync_failed".to_string(),
            Update::SyncRecovered { .. } => "sync_recovered".to_string(),
            Update::Removed { .. } => "removed".to_string(),
            Update::Reset { .. } => "reset".to_string(),
            _ => "other".to_string(),
        });
    }
    Ok((seen, last))
}

fn clashes_of(db: &Db) -> Res<Vec<Clash>> {
    Ok(db.clashes().list(&ClashQuery::new())?.entries)
}

fn describe(c: &Clash) -> String {
    let sides: Vec<String> = c
        .sides
        .iter()
        .map(|s| {
            format!(
                "{:?} by {:?}",
                s.value.as_ref().map(scalar_json),
                s.author.as_ref().map(ToString::to_string)
            )
        })
        .collect();
    format!(
        "{}: kept {:?}, sides [{}]",
        c.field,
        c.kept.as_ref().map(scalar_json),
        sides.join("; ")
    )
}

fn new_in_05_section(work: &Path) -> Res<()> {
    println!("\n## 21. What 0.5 adds: clashes listed and settled, recovery told, search by kind and in lists");
    let w = work.join("new-in-05");
    std::fs::create_dir_all(&w)?;
    let (a, b) = clones(&w)?;
    let sa = open(&a, &model::schema())?;
    let id = Draft::create("task")
        .set("key", "ATM-1")
        .set("name", "first")
        .set("status", "todo")
        .write(&sa)?;
    sync(&sa)?;
    let sb = open(&b, &model::schema())?;
    sync(&sb)?;

    println!("\n### Clashes (ADR-010)");
    // The name set apart (no rule), the status set apart (atm's rule settles it)
    Draft::update(id)
        .set("name", "a's name")
        .set("status", "in_progress")
        .write(&sa)?;
    Draft::update(id)
        .set("name", "b's name")
        .set("status", "done")
        .write(&sb)?;
    let before_b = now_cursor(&sb)?;
    sync(&sa)?;
    let report = sync(&sb)?;
    println!(
        "- b's sync reports {} clash(es): {:?}",
        report.clashes.len(),
        report.clashes.iter().map(describe).collect::<Vec<_>>()
    );
    let report = sync(&sa)?;
    println!(
        "- a's next sync reports {} clash(es) (one already listed isn't repeated)",
        report.clashes.len()
    );
    let (seen, _) = updates_since(&sb, before_b)?;
    println!("- b's feed since before its sync: {seen:?}");
    let t = Instant::now();
    let on_a = clashes_of(&sa)?;
    println!(
        "- listed on a ({:?}): {:?}",
        t.elapsed(),
        on_a.iter().map(describe).collect::<Vec<_>>()
    );
    let on_b = clashes_of(&sb)?;
    println!(
        "- listed on b: {} (the same id on both: {})",
        on_b.len(),
        on_a.first().map(|c| &c.id) == on_b.first().map(|c| &c.id)
    );
    println!(
        "- the status: a {}, b {} (settled by atm's rule, not listed)",
        text(&sa, id, "status")?,
        text(&sb, id, "status")?
    );
    println!(
        "- listed by item: {}, by kind task: {}, by kind sprint: {}",
        sa.clashes()
            .list(&ClashQuery::new().item(id))?
            .entries
            .len(),
        sa.clashes()
            .list(&ClashQuery::new().kind("task"))?
            .entries
            .len(),
        sa.clashes()
            .list(&ClashQuery::new().kind("sprint"))?
            .entries
            .len()
    );

    // Settled on a with a value of the user's choosing; b has it after the next syncs, and lists none
    let clash = on_a.first().ok_or("no clash listed")?.clone();
    let before_a = now_cursor(&sa)?;
    sa.clashes()
        .settle(&clash.id, Some(Scalar::from("the name agreed")))?;
    let (seen, _) = updates_since(&sa, before_a)?;
    println!("- settled on a: its feed {seen:?}; a lists {}", clashes_of(&sa)?.len());
    sync(&sa)?;
    let before_b = now_cursor(&sb)?;
    sync(&sb)?;
    let (seen, _) = updates_since(&sb, before_b)?;
    println!(
        "- b after its sync: name {:?}, lists {}, its feed {seen:?}",
        text(&sb, id, "name")?,
        clashes_of(&sb)?.len()
    );
    // A clash settled already is refused: ClashChanged, nothing written
    match sb.clashes().settle(&clash.id, Some(Scalar::from("too late"))) {
        Err(sidedb::Error::ClashChanged(_)) => {
            println!("- settling it again on b: ClashChanged, nothing written")
        }
        other => println!("- settling it again on b: {other:?}"),
    }
    println!("- b's name still {:?}", text(&sb, id, "name")?);

    // A new clash, then a later write of the field that changes its value: settled by it
    Draft::update(id).set("name", "a again").write(&sa)?;
    Draft::update(id).set("name", "b again").write(&sb)?;
    sync(&sa)?;
    sync(&sb)?;
    sync(&sa)?;
    let listed = clashes_of(&sa)?.len();
    let kept = text(&sa, id, "name")?;
    Draft::update(id).set("name", kept.clone()).write(&sa)?;
    let same = clashes_of(&sa)?.len();
    Draft::update(id).set("name", "a's final").write(&sa)?;
    println!(
        "- a new clash: {listed} listed; a write of the kept value leaves {same}; one that changes it leaves {}",
        clashes_of(&sa)?.len()
    );
    sync(&sa)?;
    sync(&sb)?;
    println!("- b lists {} after syncing", clashes_of(&sb)?.len());

    // A key clash is two items, not a field: not a clash sidedb lists; atm renumbers it as before
    Draft::create("task")
        .set("key", "ATM-2")
        .set("name", "a's")
        .write(&sa)?;
    Draft::create("task")
        .set("key", "ATM-2")
        .set("name", "b's")
        .write(&sb)?;
    sync(&sa)?;
    sync(&sb)?;
    sync(&sa)?;
    println!(
        "- two tasks keyed ATM-2 made apart: {} tasks with the key, {} clash(es) listed",
        ids_of_key(&sa, "ATM-2")?.len(),
        clashes_of(&sa)?.len()
    );

    println!("\n### Recovery told on the feed");
    let before = now_cursor(&sa)?;
    git(&a, &["remote", "set-url", "origin", "/nonexistent/remote.git"])?;
    Draft::update(id).set("priority", "P1").write(&sa)?;
    let failed = sync(&sa).err().map(|e| e.to_string());
    println!("- a's sync with its remote gone: {failed:?}");
    println!("- a's status: {:?}", sa.status()?);
    let (seen, at) = updates_since(&sa, before)?;
    println!("- a's feed: {seen:?}");
    git(
        &a,
        &[
            "remote",
            "set-url",
            "origin",
            w.join("remote.git").to_str().unwrap(),
        ],
    )?;
    sync(&sa)?;
    let (seen, at) = updates_since(&sa, at)?;
    println!("- the remote back, a syncs: its feed {seen:?}");
    sync(&sa)?;
    let (seen, _) = updates_since(&sa, at)?;
    println!("- another sync: its feed {seen:?} (recovery told once)");
    // A handle syncing on its own schedule, its feed followed: what it says while the remote is gone, and back
    // One followed feed (another handle, as the dashboard's would be) while a's syncs fail, then work again
    let start = now_cursor(&sa)?;
    let a_path = a.clone();
    let follower = std::thread::spawn(move || -> Vec<String> {
        let mut told = Vec::new();
        let Ok(s) = open(&a_path, &model::schema()) else {
            return told;
        };
        let t = Instant::now();
        let Ok(feed) = s.changes(
            &ChangesQuery::new()
                .since(start)
                .follow()
                .timeout(Duration::from_secs(4)),
        ) else {
            return told;
        };
        for u in feed.flatten() {
            match u {
                Update::SyncFailed { .. } => told.push(format!("sync_failed at {:?}", t.elapsed())),
                Update::SyncRecovered { .. } => {
                    told.push(format!("sync_recovered at {:?}", t.elapsed()))
                }
                Update::Item { .. } => told.push(format!("item at {:?}", t.elapsed())),
                _ => {}
            }
        }
        told
    });
    std::thread::sleep(Duration::from_millis(300));
    let t = Instant::now();
    git(&a, &["remote", "set-url", "origin", "/nonexistent/remote.git"])?;
    Draft::update(id).set("priority", "P2").write(&sa)?;
    let _ = sync(&sa);
    let failed_at = t.elapsed();
    std::thread::sleep(Duration::from_millis(1000));
    git(
        &a,
        &[
            "remote",
            "set-url",
            "origin",
            w.join("remote.git").to_str().unwrap(),
        ],
    )?;
    sync(&sa)?;
    let recovered_at = t.elapsed();
    let told = follower.join().map_err(|_| "the follower panicked")?;
    println!(
        "- a followed feed on another handle, a's sync failing at {failed_at:?} and working at {recovered_at:?} (from 300 ms in): {told:?}"
    );
    let _ = Settings::new();

    println!("\n### Search by kind, and in lists");
    let r = repo(&w, "search")?;
    let schema = SchemaChange::first()
        .kind(
            "task",
            KindSchema::new()
                .field("name", FieldType::Scalar)
                .search("name")
                .field("labels", FieldType::Scalar)
                .search("labels")
                .field("notes", FieldType::Scalar)
                .search_entries("notes", "text"),
        )
        .kind(
            "inbox_item",
            KindSchema::new()
                .field("text", FieldType::Text)
                .search("text"),
        );
    let s = GitRepository::open(&RepositoryOptions::new(&r))?
        .create_with(model::NAME)
        .schema(&schema)
        .build()?;
    let note = |by: &str, text: &str| {
        let mut m = BTreeMap::new();
        m.insert("by".to_string(), Scalar::from(by));
        m.insert("text".to_string(), Scalar::from(text));
        Scalar::Map(m)
    };
    for i in 0..300 {
        s.items().create(
            &Kind::new("task"),
            &Change::new()
                .set("name", format!("the parser {i}"))
                .set(
                    "labels",
                    Scalar::List(vec![Scalar::from("ui"), Scalar::from(format!("area{i}"))]),
                )
                .set(
                    "notes",
                    Scalar::List(vec![
                        note("claudette", &format!("tried the lexer {i}")),
                        note("bo", "handed over"),
                    ]),
                ),
        )?;
        s.items().create(
            &Kind::new("inbox_item"),
            &Change::new().set_text("text", format!("the parser idea {i}")),
        )?;
    }
    let hits = |q: SearchQuery| -> Res<usize> { Ok(s.items().search(&q)?.entries.len()) };
    let t = Instant::now();
    let all = hits(SearchQuery::new("parser").limit(1000))?;
    let all_time = t.elapsed();
    let t = Instant::now();
    let tasks = hits(SearchQuery::new("parser").kind("task").limit(1000))?;
    let task_time = t.elapsed();
    let page = hits(SearchQuery::new("parser").kind("task").limit(50))?;
    println!(
        "- \"parser\": {all} hits of every kind ({all_time:?}); {tasks} of tasks ({task_time:?}); a page of 50 tasks holds {page}"
    );
    println!(
        "- a label in a list (\"area7\"): {}; a note's text (\"lexer\"): {}; a note's author (\"claudette\"): {}; a phrase across two notes (\"7 handed\"): {}",
        hits(SearchQuery::new("area7").kind("task"))?,
        hits(SearchQuery::new("lexer").kind("task").limit(1000))?,
        hits(SearchQuery::new("claudette").kind("task"))?,
        hits(SearchQuery::new("\"7 handed\"").kind("task"))?
    );
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// 19: what 0.4 adds: paged reads (ADR-009), a list by time from an index, an item's history at 1,000 revisions

/// Every page of `q` (`limit` set), each after the one before: the IDs read, in order, and how many pages, with
/// `between` run after the first page (a write meanwhile)
fn every_page(s: &Db, q: &Query, between: impl FnOnce(&Db) -> Res<()>) -> Res<(Vec<ItemId>, u32)> {
    let first = s.items().list(q)?;
    let mut read: Vec<ItemId> = first.entries.iter().map(Item::id).collect();
    between(s)?;
    let (mut next, mut pages) = (first.next, 1);
    while let Some(position) = next {
        let page = s.items().list(&q.clone().after(position))?;
        read.extend(page.entries.iter().map(Item::id));
        next = page.next;
        pages += 1;
    }
    Ok((read, pages))
}

/// An older sidedb's store opened by 0.7: its changelog names no format change, so it opens and reads and writes as
/// before
fn old_store(path: &Path) -> Res<()> {
    println!("\n## 22. A store written by an older sidedb, opened by 0.9");
    let repo = GitRepository::open(&RepositoryOptions::new(path))?;
    let t = Instant::now();
    let s = repo.database(model::NAME)?;
    let all = count(&s, &Query::kind("task"))?;
    println!(
        "- the first open and a count: {all} tasks in {:?}",
        t.elapsed()
    );
    let t = Instant::now();
    let todo = count(&s, &Query::kind("task").eq("status", "todo"))?;
    let latest = s.items().list(
        &Query::kind("task")
            .order(Order::LastUpdateNewestFirst)
            .limit(20),
    )?;
    println!(
        "- then: {todo} to do counted, the 20 last updated listed ({}), in {:?}",
        latest.entries.len(),
        t.elapsed()
    );
    let one = ids(&s, &Query::kind("task").limit(1))?[0];
    let t = Instant::now();
    Draft::update(one).set("status", "done").write(&s)?;
    println!("- a status change: {:?}", t.elapsed());
    let sprints = count(&s, &Query::kind("sprint"))?;
    drop(s);
    let t = Instant::now();
    let s = repo.database(model::NAME)?;
    let again = count(&s, &Query::kind("task"))?;
    println!(
        "- opened again: {again} tasks, {sprints} sprints, in {:?}",
        t.elapsed()
    );
    Ok(())
}

fn pages_section(work: &Path) -> Res<()> {
    println!("\n## 19. Paged reads, a list by time, a long history (0.4)");
    let s = open(&repo(work, "pages")?, &model::schema())?;
    import(&s, &bulk_tasks(10_000, &["todo", "done"]))?;
    let todo = Query::kind("task").eq("status", "todo");
    // A page of 50 of the 5,000 to do, then every page after it
    let t = Instant::now();
    let first = s.items().list(&todo.clone().limit(50))?;
    println!(
        "- the first page of 50 of 5,000 to do, loaded: {:?} (next: {})",
        t.elapsed(),
        first
            .next
            .as_ref()
            .map_or("none".into(), ToString::to_string)
    );
    let t = Instant::now();
    let (read, pages) = every_page(&s, &todo.clone().limit(50), |_| Ok(()))?;
    let took = t.elapsed();
    println!(
        "- every page: {pages} pages, {} tasks, {:?} ({:?} a page)",
        read.len(),
        took,
        took / pages
    );
    let t = Instant::now();
    let whole = s.items().list(&todo)?;
    println!(
        "- the same 5,000 in one list, no limit: {:?}, next {:?}",
        t.elapsed(),
        whole.next.map(|p| p.to_string())
    );
    let t = Instant::now();
    let id_page = s.items().ids(&todo.clone().limit(500))?;
    println!(
        "- a page of 500 IDs: {:?} ({} IDs)",
        t.elapsed(),
        id_page.entries.len()
    );
    // Writes between pages: 10 tasks already read and 10 not read yet leave the filter, 10 new ones join it
    let all = ids(&s, &todo)?;
    let (before, after): (Vec<ItemId>, Vec<ItemId>) =
        (all[..10].to_vec(), all[4000..4010].to_vec());
    let (read, _) = every_page(&s, &todo.clone().limit(100), |s| {
        for id in before.iter().chain(&after) {
            Draft::update(*id).set("status", "done").write(s)?;
        }
        for i in 0..10 {
            Draft::create("task")
                .set("key", format!("NEW-{i}"))
                .set("status", "todo")
                .write(s)?;
        }
        Ok(())
    })?;
    let unique: std::collections::HashSet<ItemId> = read.iter().copied().collect();
    let skipped = all
        .iter()
        .filter(|id| !after.contains(id) && !unique.contains(id))
        .count();
    println!(
        "- writes between pages: {} read, {} twice, {} of the untouched skipped, the 10 left after the position {}, \
         the 10 read before it kept",
        read.len(),
        read.len() - unique.len(),
        skipped,
        if after.iter().any(|id| unique.contains(id)) {
            "READ"
        } else {
            "not read"
        }
    );
    // A position from one kind of query refused by another
    let position = first.next.ok_or("a next position")?;
    let other = s
        .items()
        .ids(&Query::kind("task").limit(10).after(position));
    println!(
        "- a list's position given to an IDs query of another filter: {}",
        match other {
            Ok(page) => format!("taken ({} IDs)", page.entries.len()),
            Err(e) => format!("refused: {e}"),
        }
    );
    // The latest updated, by time from the index, against sorting every task
    let t = Instant::now();
    let latest = s.items().list(
        &Query::kind("task")
            .order(Order::LastUpdateNewestFirst)
            .limit(20),
    )?;
    println!(
        "- the 20 last updated, ordered by the index: {:?} ({} items)",
        t.elapsed(),
        latest.entries.len()
    );
    let t = Instant::now();
    let mut sorted = s.items().list(&Query::kind("task"))?.entries;
    sorted.sort_by_key(|i| std::cmp::Reverse(i.last_updated_at()));
    sorted.truncate(20);
    println!(
        "- the same by loading and sorting every task: {:?}",
        t.elapsed()
    );
    // Search a page at a time
    let t = Instant::now();
    let found = s.items().search(&SearchQuery::new("work").limit(50))?;
    println!(
        "- a search page of 50 (every task matches): {:?}, next {}",
        t.elapsed(),
        if found.next.is_some() {
            "given"
        } else {
            "none"
        }
    );
    // An item's history at 1,000 revisions (0.4's fix: its cost by revisions, not document length)
    let one = Draft::create("task").set("key", "LONG-1").write(&s)?;
    for i in 0..1_000 {
        Draft::update(one)
            .set("name", format!("name {i}"))
            .write(&s)?;
    }
    let t = Instant::now();
    let history = s.items().history(one, &HistoryQuery::new())?;
    println!(
        "- the history of an item written 1,001 times: {} revisions listed, next {}, {:?}",
        history.revisions.entries.len(),
        if history.revisions.next.is_some() {
            "given"
        } else {
            "none"
        },
        t.elapsed()
    );
    // Are quick writes merged into one revision? The same 100 writes, 5 ms apart
    let spaced = Draft::create("task").set("key", "LONG-2").write(&s)?;
    for i in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        Draft::update(spaced)
            .set("name", format!("name {i}"))
            .write(&s)?;
    }
    let quick = Draft::create("task").set("key", "LONG-3").write(&s)?;
    for i in 0..100 {
        Draft::update(quick)
            .set("name", format!("name {i}"))
            .write(&s)?;
    }
    let listed = |id| -> Res<usize> {
        Ok(s.items()
            .history(id, &HistoryQuery::new())?
            .revisions
            .entries
            .len())
    };
    println!(
        "- 101 writes 5 ms apart: {} revisions; 101 writes at once: {} revisions",
        listed(spaced)?,
        listed(quick)?
    );
    let t = Instant::now();
    let newest = s
        .items()
        .history(one, &HistoryQuery::new().newest_first().limit(20))?;
    println!(
        "- its 20 newest revisions: {:?} ({} revisions, next {})",
        t.elapsed(),
        newest.revisions.entries.len(),
        if newest.revisions.next.is_some() {
            "given"
        } else {
            "none"
        }
    );
    Ok(())
}

/// Many changes in one transaction (0.1's `put_all`): the IDs in the order given
fn import(db: &Db, drafts: &[Draft]) -> Res<Vec<ItemId>> {
    let mut lines = String::new();
    for d in drafts {
        lines.push_str(&d.json(db)?.to_string());
        lines.push('\n');
    }
    Ok(db.items().import(&mut lines.as_bytes())?)
}

fn get(db: &Db, id: ItemId) -> Res<Item> {
    Ok(db.items().show(&[id])?.next().ok_or("no item")??)
}

fn exists(db: &Db, id: ItemId) -> bool {
    get(db, id).map(|i| !i.is_deleted()).unwrap_or(false)
}

/// The matches' IDs, by 0.3's `Items::ids` (SDB-IN-8): no item loaded
fn ids(db: &Db, q: &Query) -> Res<Vec<ItemId>> {
    Ok(db.items().ids(q)?.into_iter().collect())
}

/// How many match, by 0.3's `Items::count` (SDB-IN-8): no item loaded
fn count(db: &Db, q: &Query) -> Res<usize> {
    Ok(usize::try_from(db.items().count(q)?)?)
}

/// How many match, the 0.2 way: every match loaded, to compare with `count`
fn count_loaded(db: &Db, q: &Query) -> Res<usize> {
    // 0.4: a list is a page (ADR-009), every entry loaded, with no limit the whole list
    Ok(db.items().list(q)?.entries.len())
}

fn value_str(v: Option<&Value>) -> String {
    match v {
        Some(Value::Text(s)) => s.clone(),
        Some(Value::Scalar(Scalar::String(s))) => s.clone(),
        Some(v) => format!("{v:?}"),
        None => "(none)".into(),
    }
}

fn text(db: &Db, id: ItemId, field: &str) -> Res<String> {
    Ok(value_str(get(db, id)?.field(field)))
}

fn scalar_str(db: &Db, id: ItemId, field: &str) -> Res<String> {
    Ok(match get(db, id)?.field(field) {
        Some(Value::Scalar(Scalar::String(v))) => v.clone(),
        _ => String::new(),
    })
}

fn counter(db: &Db, id: ItemId, field: &str) -> Res<f64> {
    Ok(match get(db, id)?.field(field) {
        Some(Value::Counter(n)) => *n,
        _ => 0.0,
    })
}

fn derived_count(db: &Db, id: ItemId, field: &str) -> Res<String> {
    Ok(match get(db, id)?.derived_field(field) {
        Some(Scalar::Int(n)) => n.to_string(),
        Some(v) => format!("{v:?}"),
        None => "(none)".into(),
    })
}

fn sync(db: &Db) -> Res<sidedb::SyncReport> {
    Ok(db
        .sync_with(&SyncOptions::new().now().message("atm: sync"))?
        .ok_or("a sync asked now synced")?)
}

/// The cursor after everything the database holds now: the last of a read of it all
fn now_cursor(db: &Db) -> Res<Cursor> {
    let mut last = None;
    for u in db.changes(&ChangesQuery::new())? {
        last = Some(u?.cursor());
    }
    Ok(last.ok_or("an empty database gives no cursor")?)
}

/// What changed after `cursor`, read to the end: the items changed and the cursor after them
fn changed_since(db: &Db, cursor: Cursor) -> Res<(Vec<Item>, Cursor)> {
    let mut items = Vec::new();
    let mut last = cursor;
    for u in db.changes(&ChangesQuery::new().since(cursor))? {
        let u = u?;
        last = u.cursor();
        if let Update::Item { item, .. } = u {
            items.push(item);
        }
    }
    Ok((items, last))
}

/// The first item changed after `cursor`, waited for up to `timeout`
fn next_change(db: &Db, cursor: Cursor, timeout: Duration) -> Res<Option<(Item, Cursor)>> {
    for u in db.changes(&ChangesQuery::new().since(cursor).follow().timeout(timeout))? {
        let u = u?;
        let c = u.cursor();
        if let Update::Item { item, .. } = u {
            return Ok(Some((item, c)));
        }
    }
    Ok(None)
}

fn ready(db: &Db) -> Res<Vec<String>> {
    ids(db, &Query::kind("task").eq("ready", true))?
        .into_iter()
        .map(|id| text(db, id, "key"))
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------
// git

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
}

fn git(dir: &Path, args: &[&str]) -> Res<String> {
    let out = Command::new("git").current_dir(dir).args(args).output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// A repository of its own, with one commit, for a section that needs no remote
fn repo(work: &Path, name: &str) -> Res<PathBuf> {
    let r = work.join(name);
    git(work, &["init", "-q", "-b", "main", r.to_str().unwrap()])?;
    git(&r, &["config", "user.name", "Cy"])?;
    git(&r, &["config", "user.email", "cy@example.invalid"])?;
    std::fs::write(r.join("README.md"), "spike\n")?;
    git(&r, &["add", "README.md"])?;
    git(&r, &["commit", "-q", "-m", "start"])?;
    Ok(r)
}

/// A bare remote and two clones of it, each with a commit
fn clones(work: &Path) -> Res<(PathBuf, PathBuf)> {
    let remote = work.join("remote.git");
    git(
        work,
        &[
            "init",
            "-q",
            "--bare",
            "-b",
            "main",
            remote.to_str().unwrap(),
        ],
    )?;
    let a = work.join("a");
    git(work, &["clone", "-q", remote.to_str().unwrap(), "a"])?;
    for (k, v) in [("user.name", "Ada"), ("user.email", "ada@example.invalid")] {
        git(&a, &["config", k, v])?;
    }
    std::fs::write(a.join("README.md"), "spike\n")?;
    git(&a, &["add", "README.md"])?;
    git(&a, &["commit", "-q", "-m", "start"])?;
    git(&a, &["push", "-q", "origin", "main"])?;
    let b = work.join("b");
    git(work, &["clone", "-q", remote.to_str().unwrap(), "b"])?;
    for (k, v) in [("user.name", "Bo"), ("user.email", "bo@example.invalid")] {
        git(&b, &["config", k, v])?;
    }
    Ok((a, b))
}

fn size_of(path: &Path) -> u64 {
    std::fs::read_dir(path).map_or(0, |entries| {
        entries
            .flatten()
            .map(|e| {
                let p = e.path();
                if p.is_dir() {
                    size_of(&p)
                } else {
                    e.metadata().map_or(0, |m| m.len())
                }
            })
            .sum()
    })
}

/// The process's CPU time so far, in ticks of 10 ms, where /proc has it (Linux)
fn cpu_ticks() -> String {
    std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|st| {
            let rest = st
                .rsplit(')')
                .next()?
                .split_whitespace()
                .collect::<Vec<_>>();
            Some(
                (rest.get(11)?.parse::<u64>().ok()? + rest.get(12)?.parse::<u64>().ok()?)
                    .to_string(),
            )
        })
        .unwrap_or_else(|| "-".into())
}

// ---------------------------------------------------------------------------------------------------------------
// 1 to 5: the model, sync, concurrent writes, the change feed, history

struct Ids {
    t1: ItemId,
    t2: ItemId,
}

fn model_section(s: &Db) -> Res<Ids> {
    println!("## 1. atm's kinds as a schema");
    let sprint = Draft::create("sprint")
        .set("name", "Reviews")
        .set("state", "active")
        .write(s)?;
    let t1 = Draft::create("task")
        .set("key", "ATM-1")
        .set("name", "first")
        .set("status", "todo")
        .set_text("description", "The middle.")
        .link("in", sprint)
        .write(s)?;
    let t2 = Draft::create("task")
        .set("key", "ATM-2")
        .set("name", "second, after the first")
        .set("status", "todo")
        .link("depends_on", t1)
        .link("in", sprint)
        .write(s)?;
    Draft::update(t1)
        .push("notes", "a note")
        .push("notes", "another")
        .write(s)?;
    let review = Draft::create("review")
        .set("key", "CR-1")
        .set("state", "waiting")
        .link("about", t1)
        .write(s)?;
    Draft::create("round")
        .set("number", 1i64)
        .set("recipe", "commits a1b2..c3d4")
        .link("of", review)
        .write(s)?;
    let c = Draft::create("comment")
        .set_text("body", "Why this way?")
        .set("path", "src/x.rs")
        .set("lines", "10-12")
        .link("on", review)
        .write(s)?;
    Draft::create("comment")
        .set_text("body", "Because.")
        .link("on", review)
        .link("reply_to", c)
        .write(s)?;
    println!("- ready, with ATM-2 waiting on ATM-1: {:?}", ready(s)?);
    Draft::update(t1).set("status", "done").write(s)?;
    println!(
        "- ready, once ATM-1 is done: {:?} (ATM-2 derived again as ATM-1's neighbor)",
        ready(s)?
    );
    println!("- notes: {}", text(s, t1, "notes")?);
    println!("- search 'middle': {} item(s)", db_search(s, "middle")?);
    println!(
        "- the sprint's derived counts: tasks {}, done {}, open {}",
        derived_count(s, sprint, "tasks")?,
        derived_count(s, sprint, "done")?,
        derived_count(s, sprint, "open")?
    );
    Ok(Ids { t1, t2 })
}

fn db_search(s: &Db, q: &str) -> Res<usize> {
    // 0.4: a search takes a `SearchQuery`, 1,000 matches a page unless given more
    Ok(s.items().search(&SearchQuery::new(q))?.entries.len())
}

fn sync_section(a: &Path, b: &Path, sa: &Db, ids: &Ids) -> Res<Db> {
    println!("\n## 2. Sync through git");
    let t = Instant::now();
    let report = sync(sa)?;
    println!(
        "- a pushes: {} item(s) in {:?}",
        report.pushed.len(),
        t.elapsed()
    );
    let t = Instant::now();
    let sb = open(b, &model::schema())?;
    println!(
        "- b opens the database, pulled with its clone's first sync, in {:?}",
        t.elapsed()
    );
    let report = sync(&sb)?;
    println!("- b syncs again: {} pulled", report.pulled.len());
    println!("- b sees ATM-2 as {}", text(&sb, ids.t2, "status")?);
    println!(
        "- refs on the remote: {}",
        git(a, &["ls-remote", "origin"])?.replace('\n', "; ")
    );
    Ok(sb)
}

fn concurrent_section(sa: &Db, sb: &Db, ids: &Ids) -> Res<()> {
    println!("\n## 3. Writes made apart");
    Draft::update(ids.t2)
        .set("status", "in_progress")
        .write(sa)?;
    Draft::update(ids.t2).set("status", "done").write(sb)?;
    Draft::update(ids.t1)
        .insert_text("description", 0, "Ada's start. ")
        .write(sa)?;
    let len = text(sb, ids.t1, "description")?.chars().count();
    Draft::update(ids.t1)
        .insert_text("description", len, " Bo's end.")
        .write(sb)?;
    // The same field set apart, with no rule: the name
    Draft::update(ids.t1).set("name", "a's name").write(sa)?;
    Draft::update(ids.t1).set("name", "b's name").write(sb)?;
    let ka = Draft::create("task")
        .set("key", "ATM-3")
        .set("name", "a's third")
        .set("status", "todo")
        .write(sa)?;
    let kb = Draft::create("task")
        .set("key", "ATM-3")
        .set("name", "b's third")
        .set("status", "todo")
        .write(sb)?;
    sync(sa)?;
    let report = sync(sb)?;
    println!(
        "- b's merge reports {} clash(es):",
        report.clashes.len()
    );
    for w in &report.clashes {
        let sides: Vec<_> = w.sides.iter().map(|s| &s.value).collect();
        println!("  - {} sides {sides:?} kept {:?}", w.field, w.kept);
    }
    let report = sync(sa)?;
    println!(
        "- a's next sync reports {} clash(es)",
        report.clashes.len()
    );
    println!(
        "- ATM-2's status: a {}, b {} (the resolve rule: the later state in atm's order wins)",
        text(sa, ids.t2, "status")?,
        text(sb, ids.t2, "status")?
    );
    println!(
        "- ATM-1's name: a {:?}, b {:?} (no rule)",
        text(sa, ids.t1, "name")?,
        text(sb, ids.t1, "name")?
    );
    println!(
        "- ATM-1's description on a: {:?}",
        text(sa, ids.t1, "description")?
    );
    println!(
        "- ATM-1's description on b: {:?}",
        text(sb, ids.t1, "description")?
    );
    let clash = ids_of_key(sa, "ATM-3")?;
    println!(
        "- tasks keyed ATM-3 after the merge: {} (a's {ka}, b's {kb}): a clash atm must renumber",
        clash.len()
    );
    let loser = *clash.iter().max().ok_or("no clash")?;
    Draft::update(loser)
        .set("key", "ATM-4")
        .message("renumber a clashing key")
        .write(sa)?;
    sync(sa)?;
    sync(sb)?;
    println!(
        "- after renumbering on a and syncing: b has ATM-3 x{}, ATM-4 x{}",
        ids_of_key(sb, "ATM-3")?.len(),
        ids_of_key(sb, "ATM-4")?.len()
    );
    // The feed's view of a clash: what a reader of the changes since before them sees
    Ok(())
}

fn ids_of_key(s: &Db, key: &str) -> Res<Vec<ItemId>> {
    ids(s, &Query::kind("task").eq("key", key))
}

fn feed_section(a: &Path, sa: &Db) -> Res<()> {
    println!("\n## 4. The change feed, across processes");
    let cursor = now_cursor(sa)?;
    let exe = std::env::current_exe()?;
    let child = std::thread::spawn({
        let a = a.to_path_buf();
        move || Command::new(exe).arg("write").arg(a).output()
    });
    let seen_item = next_change(sa, cursor, Duration::from_secs(10))?;
    let seen = now_ms();
    let out = child.join().unwrap()?;
    let line = String::from_utf8_lossy(&out.stdout);
    let written: u128 = line
        .split_whitespace()
        .next()
        .ok_or_else(|| {
            format!(
                "child wrote nothing: {}",
                String::from_utf8_lossy(&out.stderr)
            )
        })?
        .parse()?;
    println!(
        "- seen {}, {} ms after the other process's write returned",
        seen_item.map_or("nothing".to_string(), |(i, _)| value_str(i.field("key"))),
        seen.saturating_sub(written)
    );
    Ok(())
}

fn history_section(s: &Db, t1: ItemId) -> Res<()> {
    println!("\n## 5. History and revert");
    for name in ["first, renamed", "first, renamed again"] {
        Draft::update(t1).set("name", name).write(s)?;
    }
    let history = s.items().history(t1, &HistoryQuery::new())?;
    println!(
        "- ATM-1 has {} revision(s):",
        history.revisions.entries.len()
    );
    for r in &history.revisions.entries {
        println!(
            "  - {} by {:?}: {:?} ({:?})",
            r.id,
            r.author.as_ref().map(|a| a.to_string()),
            r.changed,
            r.message
        );
    }
    let first = history.revisions.entries.first().ok_or("none")?.id;
    let report = s.items().revert(&[t1], &Revision::Item(first))?;
    println!(
        "- revert to its first revision: changed {}",
        report.changed.len()
    );
    println!(
        "- after it: name {:?}, status {:?}, description {:?}, notes {}",
        text(s, t1, "name")?,
        text(s, t1, "status")?,
        text(s, t1, "description")?,
        text(s, t1, "notes")?
    );
    println!(
        "- history now has {} revision(s)",
        s.items()
            .history(t1, &HistoryQuery::new())?
            .revisions
            .entries
            .len()
    );
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// 8 and 9: a schema upgrade, sync on a schedule

fn upgrade_section(a: &Path, b: &Path, ids: &Ids) -> Res<()> {
    println!("\n## 8. A newer atm on one machine");
    let sa = open(a, &model::schema())?;
    let v1 = sa.schema().update(&model::schema())?;
    let lens = Lens::new()
        .add_field("task", "due", FieldType::Scalar, None)
        .index("task", "due");
    let v2 = sa
        .schema()
        .update(&SchemaChange::new(lens).parent(v1.clone()))?;
    println!("- a's schema: {v1} -> {v2}");
    Draft::update(ids.t2).set("due", "2026-12-31").write(&sa)?;
    sync(&sa)?;
    println!("- a writes `due` with schema 2 and pushes");
    let sb = open(b, &model::schema())?;
    match Draft::update(ids.t2).set("due", "2027-01-01").write(&sb) {
        Ok(_) => println!("- b, before it syncs, writes ATM-2's due: ok"),
        Err(e) => println!("- b, before it syncs, writes ATM-2's due: refused: {e}"),
    }
    let r = sync(&sb);
    println!(
        "- b syncs: {:?}",
        r.map(|r| (r.pulled.len(), r.refused.len()))
    );
    let versions = sb.schema().list()?.count();
    println!("- b's schema versions after it: {versions}");
    println!("- b reads ATM-2's due: {:?}", text(&sb, ids.t2, "due"));
    match Draft::update(ids.t2).set("name", "renamed on b").write(&sb) {
        Ok(_) => println!("- b writes ATM-2's name: ok"),
        Err(e) => println!("- b writes ATM-2's name: refused: {e}"),
    }
    match Draft::update(ids.t2).set("due", "2027-01-02").write(&sb) {
        Ok(_) => println!("- b writes ATM-2's due after the sync: ok"),
        Err(e) => println!("- b writes ATM-2's due after the sync: refused: {e}"),
    }
    if let Ok(r) = sync(&sb) {
        println!("- b pushes: {} item(s)", r.pushed.len());
    }
    sync(&sa)?;
    println!(
        "- a after b's push: ATM-2 is {:?}, due {:?}",
        text(&sa, ids.t2, "name")?,
        text(&sa, ids.t2, "due")?
    );
    println!(
        "- a queries due = 2027-01-02: {}",
        count(&sa, &Query::kind("task").eq("due", "2027-01-02"))?
    );
    Ok(())
}

fn schedule_section(a: &Path, b: &Path, ids: &Ids) -> Res<()> {
    println!("\n## 9. Sync on a schedule");
    let settings = Settings::new()
        .sync_every(Duration::from_secs(5))
        .sync_after_write(Duration::from_secs(1));
    let sa = open(a, &model::schema())?;
    sa.update(&settings)?;
    let sb = open(b, &model::schema())?;
    sb.update(&settings)?;
    Draft::update(ids.t1)
        .set("name", "named on a, synced by schedule")
        .write(&sa)?;
    let r = sa.sync()?;
    println!(
        "- a's sync if due, right after a write: {}",
        r.map_or("none due".to_owned(), |r| format!("{} pushed", r.pushed.len()))
    );
    let start = Instant::now();
    loop {
        sa.sync()?;
        sb.sync()?;
        if text(&sb, ids.t1, "name")? == "named on a, synced by schedule" {
            println!(
                "- b sees a's write after {:?}, each side syncing if due",
                start.elapsed()
            );
            break;
        }
        if start.elapsed() > Duration::from_secs(30) {
            println!("- b didn't see it in 30 s");
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    println!("- b's status: {:?}", sb.status()?);
    // The same with follow: a reader of the changes that syncs when due, and nothing else
    let cursor = now_cursor(&sb)?;
    Draft::update(ids.t1)
        .set("name", "seen by b's feed")
        .write(&sa)?;
    sa.sync()?;
    let start = Instant::now();
    let seen = next_change(&sb, cursor, Duration::from_secs(90))?;
    println!(
        "- b following its changes, a's next write (pushed by a's sync if due): {} after {:?}",
        seen.map_or("nothing".to_string(), |(i, _)| value_str(i.field("name"))),
        start.elapsed()
    );
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// 6, 7 and the pushes: 10,000 tasks, an async server

fn bulk_tasks(n: usize, statuses: &[&'static str]) -> Vec<Draft> {
    (0..n)
        .map(|i| {
            Draft::create("task")
                .set("key", format!("ATM-{i}"))
                .set("name", format!("task number {i}"))
                .set("status", statuses[i % statuses.len()])
                .set("priority", format!("P{}", i % 4))
                .set_text(
                    "description",
                    format!("Describes task {i}: a few words about the work, and why."),
                )
        })
        .collect()
}

/// A bare remote and a clone of it, with one commit
fn remote_and_clone(work: &Path, remote: &str, clone: &str) -> Res<(PathBuf, PathBuf)> {
    let r = work.join(remote);
    git(
        work,
        &["init", "-q", "--bare", "-b", "main", r.to_str().unwrap()],
    )?;
    let c = work.join(clone);
    git(work, &["clone", "-q", r.to_str().unwrap(), clone])?;
    git(&c, &["config", "user.name", "Cy"])?;
    git(&c, &["config", "user.email", "cy@example.invalid"])?;
    std::fs::write(c.join("README.md"), "spike\n")?;
    git(&c, &["add", "README.md"])?;
    git(&c, &["commit", "-q", "-m", "start"])?;
    git(&c, &["push", "-q", "origin", "main"])?;
    Ok((r, c))
}

fn bulk_section(work: &Path) -> Res<()> {
    println!("\n## 6. 10,000 tasks");
    let (remote, c) = remote_and_clone(work, "bulk.git", "c")?;
    let s = open(&c, &model::schema())?;
    let t = Instant::now();
    let ids = import(
        &s,
        &bulk_tasks(10_000, &["todo", "in_progress", "done", "done", "done"]),
    )?;
    println!("- 10,000 written in one import: {:?}", t.elapsed());
    let t = Instant::now();
    for w in ids.chunks(10).take(1000).collect::<Vec<_>>().windows(2) {
        Draft::update(w[1][0])
            .link("depends_on", w[0][0])
            .write(&s)?;
    }
    println!("- 1,000 links, one write each: {:?}", t.elapsed());
    drop(s);
    let t = Instant::now();
    let s = open(&c, &model::schema())?;
    println!("- open again: {:?}", t.elapsed());
    let t = Instant::now();
    let todo = ids_q(&s, Query::kind("task").eq("status", "todo"))?;
    println!("- query status = todo: {} in {:?}", todo, t.elapsed());
    let t = Instant::now();
    let r = ids_q(&s, Query::kind("task").eq("ready", true))?;
    println!("- query ready: {} in {:?}", r, t.elapsed());
    let t = Instant::now();
    let items: Vec<Item> = s
        .items()
        .list(&Query::kind("task").eq("status", "todo"))?
        .entries;
    println!(
        "- list those {} items, loaded: {:?}",
        items.len(),
        t.elapsed()
    );
    let t = Instant::now();
    let found = db_search(&s, "number 4242")?;
    println!("- search: {} in {:?}", found, t.elapsed());
    let t = Instant::now();
    Draft::update(ids[7]).set("status", "done").write(&s)?;
    println!("- one status change: {:?}", t.elapsed());
    let t = Instant::now();
    let report = sync(&s)?;
    println!(
        "- first push: {} item(s) in {:?}",
        report.pushed.len(),
        t.elapsed()
    );
    Draft::update(ids[8]).set("status", "done").write(&s)?;
    let t = Instant::now();
    sync(&s)?;
    println!("- push of one change: {:?}", t.elapsed());
    git(&remote, &["gc", "-q"])?;
    println!(
        "- the remote after gc: {} KB",
        size_of(&remote.join("objects")) / 1024
    );
    println!(
        "- the local store: {} KB",
        size_of(&c.join(".git").join("sidedb")) / 1024
    );
    Ok(())
}

fn ids_q(s: &Db, q: Query) -> Res<usize> {
    count(s, &q)
}

/// A push's phases for a store of `n` tasks: the first push, then one change, then 100; and a new clone's pulls
fn push_section(work: &Path, n: usize) -> Res<()> {
    println!("\n## Pushes: {n} tasks");
    let (_remote, c) = remote_and_clone(work, "push.git", "p")?;
    let s = open(&c, &model::schema())?;
    let drafts: Vec<Draft> = (0..n)
        .map(|i| {
            Draft::create("task")
                .set("key", format!("ATM-{i}"))
                .set("name", format!("task number {i}"))
                .set("status", "todo")
                .set_text(
                    "description",
                    format!("Describes task {i}: a few words about the work, and why."),
                )
        })
        .collect();
    let t = Instant::now();
    let ids = import(&s, &drafts)?;
    println!("- {n} written in one import: {:?}", t.elapsed());
    let t = Instant::now();
    let report = sync(&s)?;
    println!(
        "- first push: {} item(s) in {:?}",
        report.pushed.len(),
        t.elapsed()
    );
    for count in [1, 1, 100] {
        let batch: Vec<Draft> = ids
            .iter()
            .take(count)
            .map(|id| Draft::update(*id).set("status", "done"))
            .collect();
        import(&s, &batch)?;
        let t = Instant::now();
        let report = sync(&s)?;
        println!(
            "- push of {count} change(s): {} item(s) in {:?}",
            report.pushed.len(),
            t.elapsed()
        );
    }
    let t = Instant::now();
    let report = sync(&s)?;
    println!(
        "- sync with nothing new: {} pushed in {:?}",
        report.pushed.len(),
        t.elapsed()
    );
    let remote = work.join("push.git");
    git(work, &["clone", "-q", remote.to_str().unwrap(), "q"])?;
    let d = work.join("q");
    git(&d, &["config", "user.name", "Di"])?;
    git(&d, &["config", "user.email", "di@example.invalid"])?;
    let t = Instant::now();
    let sd = open(&d, &model::schema())?;
    println!("- a new clone opens the database: {:?}", t.elapsed());
    let t = Instant::now();
    let report = sync(&sd)?;
    println!(
        "- its first sync: {} pulled in {:?}",
        report.pulled.len(),
        t.elapsed()
    );
    let t = Instant::now();
    let todo = count(&sd, &Query::kind("task").eq("status", "todo"))?;
    println!("- then a query there: {todo} to do, in {:?}", t.elapsed());
    let t = Instant::now();
    let todo = count(&sd, &Query::kind("task").eq("status", "todo"))?;
    println!("- the same query again: {todo} to do, in {:?}", t.elapsed());
    Draft::update(ids[n - 1]).set("status", "done").write(&s)?;
    sync(&s)?;
    let t = Instant::now();
    let report = sync(&sd)?;
    println!(
        "- a pull of one change: {} item(s) in {:?}",
        report.pulled.len(),
        t.elapsed()
    );
    Ok(())
}

fn server_section(a: &Path) -> Res<()> {
    println!("\n## 7. In an async server");
    let store = Arc::new(Mutex::new(open(a, &model::schema())?));
    // The watch on its own thread, with a database of its own, following its changes
    let stop = Arc::new(AtomicBool::new(false));
    let shown = Arc::new(AtomicUsize::new(0));
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    let watcher = std::thread::spawn({
        let (a, stop, shown) = (a.to_path_buf(), stop.clone(), shown.clone());
        move || -> Result<(), String> {
            let w = open(&a, &model::schema()).map_err(|e| e.to_string())?;
            let mut cursor = now_cursor(&w).map_err(|e| e.to_string())?;
            ready_tx.send(()).ok();
            while !stop.load(Ordering::Relaxed) {
                let q = ChangesQuery::new()
                    .since(cursor)
                    .kind("task")
                    .follow()
                    .timeout(Duration::from_millis(200));
                for u in w.changes(&q).map_err(|e| e.to_string())? {
                    let u = u.map_err(|e| e.to_string())?;
                    cursor = u.cursor();
                    if let Update::Item { .. } = u {
                        shown.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            Ok(())
        }
    });
    ready_rx.recv()?;
    let rt = tokio::runtime::Runtime::new()?;
    let t = Instant::now();
    rt.block_on(async {
        let mut handles = Vec::new();
        for i in 0..200 {
            let store = store.clone();
            handles.push(tokio::task::spawn_blocking(
                move || -> Result<(), String> {
                    let s = store.lock().unwrap();
                    if i % 4 == 0 {
                        Draft::create("task")
                            .set("key", format!("ATM-S{i}"))
                            .set("status", "todo")
                            .write(&s)
                            .map_err(|e| e.to_string())?;
                    } else {
                        count(&s, &Query::kind("task").eq("status", "todo"))
                            .map_err(|e| e.to_string())?;
                    }
                    Ok(())
                },
            ));
        }
        for h in handles {
            h.await.unwrap().unwrap();
        }
    });
    println!(
        "- 200 requests (50 writes, 150 queries) through spawn_blocking and one mutex: {:?}",
        t.elapsed()
    );
    std::thread::sleep(Duration::from_millis(1500));
    stop.store(true, Ordering::Relaxed);
    watcher.join().unwrap()?;
    println!(
        "- the watch thread saw {} task change(s)",
        shown.load(Ordering::Relaxed)
    );
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// 10 and 11: sprint and project stats, many watchers

/// 10. A sprint's counts derived in CEL from the tasks linking to it, and the project's counted by queries
fn stats_section(work: &Path) -> Res<()> {
    println!("\n## 10. Sprint and project stats (derived over neighbors)");
    stats_of(work, "stats", &model::schema())
}

fn stats_of(work: &Path, name: &str, schema: &SchemaChange) -> Res<()> {
    let r = repo(work, name)?;
    let s = open(&r, schema)?;
    let sprints = import(
        &s,
        &(0..5)
            .map(|i| {
                Draft::create("sprint")
                    .set("name", format!("Sprint {i}"))
                    .set("state", "planned")
            })
            .collect::<Vec<_>>(),
    )?;
    let statuses = ["todo", "in_progress", "done", "done", "skipped"];
    let drafts: Vec<Draft> = (0..10_000)
        .map(|i| {
            Draft::create("task")
                .set("key", format!("ATM-{i}"))
                .set("name", format!("task number {i}"))
                .set("status", statuses[(i / 5) % statuses.len()])
                .set("sprint", format!("Sprint {}", i % sprints.len()))
                .link("in", sprints[i % sprints.len()])
        })
        .collect();
    let t = Instant::now();
    let ids = import(&s, &drafts)?;
    println!(
        "- 10,000 tasks in 5 sprints of 2,000, one import: {:?}",
        t.elapsed()
    );
    let t = Instant::now();
    let counts = (
        derived_count(&s, sprints[0], "tasks")?,
        derived_count(&s, sprints[0], "done")?,
        derived_count(&s, sprints[0], "open")?,
    );
    println!(
        "- sprint 0's tasks, done, open: {counts:?}, read in {:?}",
        t.elapsed()
    );
    let t = Instant::now();
    Draft::update(ids[0]).set("status", "done").write(&s)?;
    println!(
        "- one task in it done: {:?}; done, open now {}, {}",
        t.elapsed(),
        derived_count(&s, sprints[0], "done")?,
        derived_count(&s, sprints[0], "open")?
    );
    let t = Instant::now();
    for id in &ids[1..51] {
        Draft::update(*id).set("status", "done").write(&s)?;
    }
    println!(
        "- 50 more status changes in it: {:?} each",
        t.elapsed() / 50
    );
    let t = Instant::now();
    Draft::update(ids[0]).set("name", "renamed").write(&s)?;
    println!("- one task in it renamed: {:?}", t.elapsed());
    let small = Draft::create("sprint")
        .set("name", "Small")
        .set("state", "active")
        .write(&s)?;
    for st in ["done", "done", "skipped"] {
        Draft::create("task")
            .set("status", st)
            .link("in", small)
            .write(&s)?;
    }
    let t = Instant::now();
    let finished = crate::ids(&s, &Query::kind("sprint").eq("open", 0i64))?;
    println!(
        "- query sprints with open = 0: {} found ({}), in {:?}",
        finished.len(),
        finished.contains(&small),
        t.elapsed()
    );
    let t = Instant::now();
    let mut line = Vec::new();
    for st in ["todo", "in_progress", "done", "skipped"] {
        line.push(format!(
            "{st} {}",
            count(&s, &Query::kind("task").eq("status", st))?
        ));
    }
    println!(
        "- the project's counts by status, four queries: {} in {:?}",
        line.join(", "),
        t.elapsed()
    );
    let t = Instant::now();
    let mut line = Vec::new();
    for st in ["todo", "in_progress", "done", "skipped"] {
        line.push(format!(
            "{st} {}",
            count(
                &s,
                &Query::kind("task")
                    .eq("sprint", "Sprint 0")
                    .eq("status", st)
            )?
        ));
    }
    println!(
        "- sprint 0's counts by status, by the task's indexed sprint, four queries: {} in {:?}",
        line.join(", "),
        t.elapsed()
    );
    Ok(())
}

/// The child of the feeds section: a database of its own, a cursor, "ready", then the next write it sees
fn watcher(r: &Path) -> Res<()> {
    let s = open(r, &model::schema())?;
    let cursor = now_cursor(&s)?;
    println!("ready");
    let seen = next_change(&s, cursor, Duration::from_secs(30))?;
    println!(
        "{} {} {}",
        now_ms(),
        usize::from(seen.is_some()),
        cpu_ticks()
    );
    Ok(())
}

/// 11. Many watchers on one database: each agent's review watch is a process of its own
fn feeds_section(work: &Path, n: usize) -> Res<()> {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    println!("\n## 11. {n} watchers, one write");
    let r = repo(work, &format!("feeds-{n}"))?;
    let s = open(&r, &model::schema())?;
    Draft::create("task")
        .set("key", "ATM-1")
        .set("name", "first")
        .write(&s)?;
    let exe = std::env::current_exe()?;
    let t = Instant::now();
    let mut children = Vec::new();
    for _ in 0..n {
        let mut c = Command::new(&exe)
            .arg("watcher")
            .arg(&r)
            .stdout(Stdio::piped())
            .spawn()?;
        let mut out = BufReader::new(c.stdout.take().ok_or("no stdout")?);
        let mut line = String::new();
        out.read_line(&mut line)?;
        if line.trim() != "ready" {
            return Err(format!("a watcher said {line:?}").into());
        }
        children.push((c, out));
    }
    println!("- {n} watchers started and ready in {:?}", t.elapsed());
    let idle = Duration::from_secs(8);
    std::thread::sleep(idle);
    Draft::create("task")
        .set("key", "ATM-2")
        .set("name", "seen by all")
        .write(&s)?;
    let written = now_ms();
    let mut lags = Vec::new();
    let mut ticks = Vec::new();
    for (mut c, mut out) in children {
        let mut line = String::new();
        out.read_line(&mut line)?;
        c.wait()?;
        let parts: Vec<&str> = line.split_whitespace().collect();
        let seen: u128 = parts.first().ok_or("a watcher printed nothing")?.parse()?;
        lags.push(seen.saturating_sub(written));
        ticks.push(parts.get(2).copied().unwrap_or("-").to_string());
    }
    lags.sort();
    println!(
        "- after {:?} idle, each saw the write: fastest {} ms, median {} ms, slowest {} ms",
        idle,
        lags[0],
        lags[lags.len() / 2],
        lags[lags.len() - 1]
    );
    println!(
        "- each watcher's CPU time, start to end, in 10 ms ticks: {}",
        ticks.join(" ")
    );
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// 12: several agents on one task

/// A child of the many-agents section: `count` writes to ATM-77 in the same clone as the others
fn hammer(r: &Path, agent: &str, count: usize) -> Res<()> {
    let s = open(r, &model::schema())?;
    let id = *ids_of_key(&s, "ATM-77")?.first().ok_or("no ATM-77")?;
    for i in 0..count {
        Draft::update(id)
            .push("notes", format!("agent {agent} note {i}"))
            .insert_text("description", 0, agent)
            .set(
                "status",
                if i % 2 == 0 {
                    "in_progress"
                } else {
                    "in_review"
                },
            )
            .write(&s)?;
    }
    println!("ok");
    Ok(())
}

fn count_in(s: &Db, id: ItemId, field: &str, needle: &str) -> Res<usize> {
    Ok(text(s, id, field)?.matches(needle).count())
}

fn many_agents_section(work: &Path) -> Res<()> {
    println!("\n## 12. Several agents on one task");
    let w = work.join("many");
    std::fs::create_dir_all(&w)?;
    let (a, b) = clones(&w)?;
    let sa = open(&a, &model::schema())?;
    let id = Draft::create("task")
        .set("key", "ATM-77")
        .set("name", "shared")
        .set("status", "todo")
        .set_text("description", "Base.")
        .push("notes", "first note")
        .write(&sa)?;
    sync(&sa)?;
    let sb = open(&b, &model::schema())?;
    Draft::update(id)
        .push("notes", "a's note")
        .set("name", "a's name")
        .insert_text("description", 0, "A: ")
        .set("status", "in_review")
        .write(&sa)?;
    Draft::update(id)
        .push("notes", "b's note")
        .set("name", "b's name")
        .insert_text("description", 5, " :B")
        .set("status", "in_progress")
        .write(&sb)?;
    sync(&sa)?;
    let report = sync(&sb)?;
    sync(&sa)?;
    let fields: Vec<&str> = report
        .clashes
        .iter()
        .map(|w| w.field.as_str())
        .collect();
    println!("- b's merge reports clashes on: {fields:?}");
    for (who, s) in [("a", &sa), ("b", &sb)] {
        println!(
            "- on {who}: name {:?}, status {:?}, description {:?}, notes {}",
            text(s, id, "name")?,
            text(s, id, "status")?,
            text(s, id, "description")?,
            text(s, id, "notes")?
        );
    }
    drop(sa);
    let exe = std::env::current_exe()?;
    let t = Instant::now();
    let mut children = Vec::new();
    for agent in ["W", "X", "Y", "Z"] {
        children.push(
            Command::new(&exe)
                .arg("hammer")
                .arg(&a)
                .arg(agent)
                .arg("50")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()?,
        );
    }
    let mut ok = 0;
    for c in children {
        let out = c.wait_with_output()?;
        if out.status.success() {
            ok += 1;
        } else {
            println!(
                "- an agent failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
    }
    let elapsed = t.elapsed();
    let sa = open(&a, &model::schema())?;
    println!(
        "- four processes at once, 50 writes each: {ok} of 4 finished in {elapsed:?}; the task has {} of their 200 notes, and {} of their 200 letters in its description, status {:?}",
        count_in(&sa, id, "notes", "agent ")?,
        ["W", "X", "Y", "Z"]
            .iter()
            .map(|l| count_in(&sa, id, "description", l))
            .sum::<Res<usize>>()?,
        text(&sa, id, "status")?
    );
    sync(&sa)?;
    sync(&sb)?;
    println!(
        "- after a sync, b has {} of the 200 notes",
        count_in(&sb, id, "notes", "agent ")?
    );
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// 13: counts kept as writes go

const COUNTED: [&str; 4] = ["todo", "in_progress", "done", "skipped"];

/// The truth: each sprint's counts by status, by queries
fn truth(s: &Db, names: &[String]) -> Res<Vec<[usize; 4]>> {
    names
        .iter()
        .map(|name| {
            let mut row = [0; 4];
            for (i, st) in COUNTED.iter().enumerate() {
                row[i] = count(
                    s,
                    &Query::kind("task")
                        .eq("sprint", name.as_str())
                        .eq("status", *st),
                )?;
            }
            Ok(row)
        })
        .collect()
}

fn check(s: &Db, sprints: &[ItemId], names: &[String]) -> Res<String> {
    let truth = truth(s, names)?;
    let (mut off, mut by) = (0, 0.0);
    for (sp, row) in sprints.iter().zip(&truth) {
        for (i, st) in COUNTED.iter().enumerate() {
            let d = counter(s, *sp, &format!("n_{st}"))? - row[i] as f64;
            if d != 0.0 {
                off += 1;
                by += d.abs();
            }
        }
    }
    Ok(if off == 0 {
        "right".into()
    } else {
        format!("WRONG: {off} of 20 counters off, by {by} in all")
    })
}

fn repair(s: &Db, sprints: &[ItemId], names: &[String]) -> Res<()> {
    let truth = truth(s, names)?;
    let mut drafts = Vec::new();
    for (sp, row) in sprints.iter().zip(&truth) {
        let mut c = Draft::update(*sp);
        for (i, st) in COUNTED.iter().enumerate() {
            let field = format!("n_{st}");
            let d = row[i] as f64 - counter(s, *sp, &field)?;
            if d != 0.0 {
                c = c.increment(field, d);
            }
        }
        drafts.push(c);
    }
    import(s, &drafts)?;
    Ok(())
}

fn eager_set(s: &Db, task: ItemId, sprint: ItemId, new: &str) -> Res<()> {
    let old = scalar_str(s, task, "counted")?;
    import(
        s,
        &[
            Draft::update(task).set("status", new).set("counted", new),
            Draft::update(sprint)
                .increment(format!("n_{old}"), -1.0)
                .increment(format!("n_{new}"), 1.0),
        ],
    )?;
    Ok(())
}

fn lazy_set(s: &Db, task: ItemId, new: &str) -> Res<()> {
    Draft::update(task)
        .set("status", new)
        .set("dirty", true)
        .write(s)?;
    Ok(())
}

fn sweep(s: &Db, sprint_of: &HashMap<String, ItemId>) -> Res<usize> {
    let dirty = ids(s, &Query::kind("task").eq("dirty", true))?;
    let mut drafts = Vec::new();
    for t in &dirty {
        let (old, new) = (scalar_str(s, *t, "counted")?, scalar_str(s, *t, "status")?);
        let sp = sprint_of[&scalar_str(s, *t, "sprint")?];
        drafts.push(
            Draft::update(*t)
                .set("counted", new.as_str())
                .set("dirty", false),
        );
        if old != new {
            drafts.push(
                Draft::update(sp)
                    .increment(format!("n_{old}"), -1.0)
                    .increment(format!("n_{new}"), 1.0),
            );
        }
    }
    if !drafts.is_empty() {
        import(s, &drafts)?;
    }
    Ok(dirty.len())
}

/// Way 3: counts kept by this process alone, never synced: built once, then moved by the change feed
struct LocalView {
    of_task: HashMap<ItemId, (String, String)>,
    counts: HashMap<(String, String), i64>,
    cursor: Cursor,
}

fn item_str(item: &Item, field: &str) -> String {
    match item.field(field) {
        Some(Value::Scalar(Scalar::String(v))) => v.clone(),
        _ => String::new(),
    }
}

impl LocalView {
    /// Built from one read of the feed: every item as it is now, and the cursor after them
    fn build(s: &Db) -> Res<Self> {
        let mut view = LocalView {
            of_task: Default::default(),
            counts: Default::default(),
            cursor: now_cursor(s)?,
        };
        for item in s.items().list(&Query::kind("task"))? {
            let key = (item_str(&item, "sprint"), item_str(&item, "status"));
            *view.counts.entry(key.clone()).or_default() += 1;
            view.of_task.insert(item.id(), key);
        }
        Ok(view)
    }

    fn catch_up(&mut self, s: &Db) -> Res<usize> {
        let (items, cursor) = changed_since(s, self.cursor)?;
        self.cursor = cursor;
        let mut moved = 0;
        for item in items {
            if item.kind().as_str() != "task" || item.is_deleted() {
                continue;
            }
            let key = (item_str(&item, "sprint"), item_str(&item, "status"));
            if let Some(old) = self.of_task.insert(item.id(), key.clone()) {
                *self.counts.entry(old).or_default() -= 1;
            }
            *self.counts.entry(key).or_default() += 1;
            moved += 1;
        }
        Ok(moved)
    }

    fn check(&self, s: &Db, names: &[String]) -> Res<String> {
        let truth = truth(s, names)?;
        let mut off = 0;
        for (name, row) in names.iter().zip(&truth) {
            for (i, st) in COUNTED.iter().enumerate() {
                let have = self
                    .counts
                    .get(&(name.clone(), st.to_string()))
                    .copied()
                    .unwrap_or(0);
                if have != row[i] as i64 {
                    off += 1;
                }
            }
        }
        Ok(if off == 0 {
            "right".into()
        } else {
            format!("WRONG: {off} of 20 off")
        })
    }
}

fn incremental_section(work: &Path) -> Res<()> {
    println!("\n## 13. Counts kept as writes go");
    let w = work.join("incr");
    std::fs::create_dir_all(&w)?;
    let (a, b) = clones(&w)?;
    let sa = open(&a, &model::schema_lean())?;
    let names: Vec<String> = (0..5).map(|i| format!("Sprint {i}")).collect();
    let sprints = import(
        &sa,
        &names
            .iter()
            .map(|n| {
                Draft::create("sprint")
                    .set("name", n.as_str())
                    .set("state", "active")
            })
            .collect::<Vec<_>>(),
    )?;
    let sprint_of: HashMap<String, ItemId> =
        names.iter().cloned().zip(sprints.iter().copied()).collect();
    let mut drafts = Vec::new();
    let mut totals = vec![[0.0; 4]; 5];
    for i in 0..10_000 {
        let st = (i / 5) % 4;
        totals[i % 5][st] += 1.0;
        drafts.push(
            Draft::create("task")
                .set("key", format!("ATM-{i}"))
                .set("status", COUNTED[st])
                .set("counted", COUNTED[st])
                .set("dirty", false)
                .set("sprint", names[i % 5].as_str())
                .link("in", sprints[i % 5]),
        );
    }
    for (sp, row) in sprints.iter().zip(&totals) {
        let mut c = Draft::update(*sp);
        for (i, st) in COUNTED.iter().enumerate() {
            c = c.increment(format!("n_{st}"), row[i]);
        }
        drafts.push(c);
    }
    let t = Instant::now();
    let ids = import(&sa, &drafts)?;
    println!(
        "- 10,000 tasks and their sprints' counters, one import: {:?}; {}",
        t.elapsed(),
        check(&sa, &sprints, &names)?
    );
    let tasks = &ids[..10_000];
    let next = |i: usize| COUNTED[(i / 5 + 1) % 4];

    let t = Instant::now();
    for st in COUNTED {
        counter(&sa, sprints[0], &format!("n_{st}"))?;
    }
    let read_counters = t.elapsed();
    let t = Instant::now();
    truth(&sa, &names[..1])?;
    println!(
        "- reading a sprint's counts: counters {read_counters:?}, queries {:?}",
        t.elapsed()
    );

    let t = Instant::now();
    for i in 0..100 {
        Draft::update(tasks[i]).set("status", next(i)).write(&sa)?;
    }
    println!("- 100 plain status changes: {:?} each", t.elapsed() / 100);
    for i in 0..100 {
        Draft::update(tasks[i])
            .set("status", COUNTED[(i / 5) % 4])
            .write(&sa)?;
    }

    let t = Instant::now();
    for i in 100..200 {
        eager_set(&sa, tasks[i], sprints[i % 5], "done")?;
    }
    println!(
        "- way 1, eager: 100 changes, {:?} each; {}",
        t.elapsed() / 100,
        check(&sa, &sprints, &names)?
    );

    let t = Instant::now();
    for i in 200..300 {
        lazy_set(&sa, tasks[i], "skipped")?;
    }
    let writes = t.elapsed() / 100;
    let before = check(&sa, &sprints, &names)?;
    let t = Instant::now();
    let n = sweep(&sa, &sprint_of)?;
    println!(
        "- way 2, marker and sweep: 100 changes, {writes:?} each ({before} before the sweep); a sweep of {n} in {:?}; {}",
        t.elapsed(),
        check(&sa, &sprints, &names)?
    );
    let t = Instant::now();
    let n = sweep(&sa, &sprint_of)?;
    println!("- a sweep with nothing marked ({n}): {:?}", t.elapsed());

    let t = Instant::now();
    let mut view = LocalView::build(&sa)?;
    println!(
        "- way 3, a local view: built from 10,000 tasks in {:?}; {}",
        t.elapsed(),
        view.check(&sa, &names)?
    );
    for i in 300..400 {
        Draft::update(tasks[i])
            .set("status", "in_progress")
            .write(&sa)?;
    }
    let t = Instant::now();
    let moved = view.catch_up(&sa)?;
    println!(
        "- 100 plain changes later, the view caught up on {moved} in {:?}; {}",
        t.elapsed(),
        view.check(&sa, &names)?
    );
    for i in 300..400 {
        Draft::update(tasks[i])
            .set("status", COUNTED[(i / 5) % 4])
            .write(&sa)?;
    }
    view.catch_up(&sa)?;

    sync(&sa)?;
    let sb = open(&b, &model::schema_lean())?;
    let mut vb = LocalView::build(&sb)?;
    println!(
        "\n- two clones, each with all of it; b {}",
        check(&sb, &sprints, &names)?
    );
    let sync_both = |sa: &Db, sb: &Db| -> Res<()> {
        sync(sa)?;
        sync(sb)?;
        sync(sa)?;
        Ok(())
    };
    let (t1, sp1) = (tasks[1000], sprints[0]);
    eager_set(&sa, t1, sp1, "done")?;
    eager_set(&sb, t1, sp1, "in_progress")?;
    sync_both(&sa, &sb)?;
    println!(
        "- way 1, the same task changed on both: status {:?}, counted as {:?}; a {}; b {}",
        scalar_str(&sa, t1, "status")?,
        scalar_str(&sa, t1, "counted")?,
        check(&sa, &sprints, &names)?,
        check(&sb, &sprints, &names)?
    );
    let t = Instant::now();
    repair(&sa, &sprints, &names)?;
    let took = t.elapsed();
    sync_both(&sa, &sb)?;
    println!(
        "- a repair from queries on a alone ({took:?}), then a sync: a {}; b {}",
        check(&sa, &sprints, &names)?,
        check(&sb, &sprints, &names)?
    );
    let t2 = tasks[1005];
    lazy_set(&sa, t2, "done")?;
    lazy_set(&sb, t2, "skipped")?;
    sweep(&sa, &sprint_of)?;
    sweep(&sb, &sprint_of)?;
    sync_both(&sa, &sb)?;
    println!(
        "- way 2, the same task marked on both, each clone sweeping it: a {}; b {}",
        check(&sa, &sprints, &names)?,
        check(&sb, &sprints, &names)?
    );
    repair(&sa, &sprints, &names)?;
    sync_both(&sa, &sb)?;
    let t3 = tasks[1010];
    lazy_set(&sa, t3, "done")?;
    sync_both(&sa, &sb)?;
    sweep(&sb, &sprint_of)?;
    sweep(&sa, &sprint_of)?;
    sync_both(&sa, &sb)?;
    println!(
        "- way 2, one change on a, pulled by b before a swept, both sweeping it: a {}; b {}",
        check(&sa, &sprints, &names)?,
        check(&sb, &sprints, &names)?
    );
    repair(&sa, &sprints, &names)?;
    repair(&sb, &sprints, &names)?;
    sync_both(&sa, &sb)?;
    println!(
        "- a repair from queries run on both clones before they sync: a {}; b {}",
        check(&sa, &sprints, &names)?,
        check(&sb, &sprints, &names)?
    );
    view.catch_up(&sa)?;
    vb.catch_up(&sb)?;
    println!(
        "- way 3, each clone's view after all of it: a {}; b {}",
        view.check(&sa, &names)?,
        vb.check(&sb, &names)?
    );
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// 14: a link to a big item

fn links_section(work: &Path) -> Res<()> {
    println!("\n## 14. A link to a big item");
    for (name, schema, linked, per_sprint) in [
        (
            "linked to a sprint of 2,000, no counts on it",
            model::schema_lean(),
            true,
            2_000,
        ),
        (
            "linked to a sprint of 200, no counts on it",
            model::schema_lean(),
            true,
            200,
        ),
        (
            "not linked, sprint as a field",
            model::schema_lean(),
            false,
            2_000,
        ),
        (
            "linked to a sprint of 2,000 counting it by neighbors",
            model::schema(),
            true,
            2_000,
        ),
        (
            "linked to a sprint of 2,000 counting it by aggregates",
            model::schema_aggregates(),
            true,
            2_000,
        ),
    ] {
        let r = repo(work, &format!("links-{}", name.replace([' ', ','], "-")))?;
        let s = open(&r, &schema)?;
        let n_sprints = 10_000 / per_sprint;
        let sprints = import(
            &s,
            &(0..n_sprints)
                .map(|i| Draft::create("sprint").set("name", format!("S{i}")))
                .collect::<Vec<_>>(),
        )?;
        let drafts: Vec<Draft> = (0..10_000)
            .map(|i| {
                let c = Draft::create("task")
                    .set("key", format!("ATM-{i}"))
                    .set("status", "todo")
                    .set("sprint", format!("S{}", i % n_sprints));
                if linked {
                    c.link("in", sprints[i % n_sprints])
                } else {
                    c
                }
            })
            .collect();
        let t = Instant::now();
        let ids = import(&s, &drafts)?;
        let load = t.elapsed();
        let t = Instant::now();
        for id in &ids[..50] {
            Draft::update(*id).set("status", "done").write(&s)?;
        }
        let status = t.elapsed() / 50;
        let t = Instant::now();
        for id in &ids[50..100] {
            Draft::update(*id).set("name", "renamed").write(&s)?;
        }
        println!(
            "- {name}: 10,000 written in {load:?}; a status change {status:?}; a rename {:?}",
            t.elapsed() / 50
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// 15: counts derived as events, grouped by sprint

fn derived_events_section(work: &Path) -> Res<()> {
    println!("\n## 15. Counts derived as events, grouped by sprint");
    for (name, expr) in [
        ("its own earlier derived value", "has(item.derived) ? 1 : 0"),
        ("a previous value", "has(previous) ? 1 : 0"),
        ("an unknown name", "zzz"),
    ] {
        let r = repo(
            work,
            &format!("probe-{}", name.replace(' ', "-").replace('\'', "")),
        )?;
        let schema = SchemaChange::first().kind(
            "task",
            KindSchema::new()
                .field("status", FieldType::Scalar)
                .derived("x", expr),
        );
        let said = match GitRepository::open(&RepositoryOptions::new(&r))
            .and_then(|repo| repo.create_with("probe").schema(&schema).build())
        {
            Err(e) => format!("refused: {e}"),
            Ok(db) => match db
                .items()
                .create(&Kind::new("task"), &Change::new().set("status", "todo"))
            {
                Ok(id) => format!("taken; derived {:?}", get(&db, id)?.derived_field("x")),
                Err(e) => format!("a write refused: {e}"),
            },
        };
        println!("- probe, {name} ({expr}): {said}");
    }
    let mut statuses = KindSchema::new()
        .field("status", FieldType::Scalar)
        .index("status")
        .field("sprint", FieldType::Scalar)
        .index("sprint")
        .field("at", FieldType::Scalar);
    for st in COUNTED {
        statuses = statuses.event(
            st,
            EventRule::new(
                format!("has(item.fields.status) && item.fields.status == '{st}'"),
                "has(item.fields.at) ? item.fields.at : 0",
            )
            .group("has(item.fields.sprint) ? item.fields.sprint : ''"),
        );
    }
    let schema = SchemaChange::first().kind("task", statuses.clone());
    let w = work.join("events");
    std::fs::create_dir_all(&w)?;
    let (a, b) = clones(&w)?;
    let sa = open(&a, &schema)?;
    let names: Vec<String> = (0..5).map(|i| format!("Sprint {i}")).collect();
    let drafts: Vec<Draft> = (0..10_000)
        .map(|i| {
            Draft::create("task")
                .set("status", COUNTED[(i / 5) % 4])
                .set("sprint", names[i % 5].as_str())
                .set("at", i as i64)
        })
        .collect();
    let t = Instant::now();
    let ids = import(&sa, &drafts)?;
    println!("- 10,000 tasks, each deriving its event: {:?}", t.elapsed());
    let all = Width::from_millis(std::num::NonZeroU64::new(u64::MAX / 4).unwrap());
    let project = |s: &Db| -> Res<Vec<u64>> {
        COUNTED
            .iter()
            .map(|st| {
                Ok(s.events()
                    .count(&EventQuery::new().kind(*st), all)?
                    .iter()
                    .map(|c| c.count)
                    .sum())
            })
            .collect()
    };
    // The sprints' counts by events().count by group: one call per status
    let by_group = |s: &Db| -> Res<BTreeMap<(String, String), usize>> {
        let mut m = BTreeMap::new();
        for st in COUNTED {
            for c in s
                .events()
                .count(&EventQuery::new().kind(st).by_group(), all)?
            {
                *m.entry((c.group.clone(), st.to_string())).or_insert(0) += c.count as usize;
            }
        }
        Ok(m)
    };
    let agree = |s: &Db| -> Res<String> {
        let ev = by_group(s)?;
        let truth = truth(s, &names)?;
        let mut off = 0;
        for (name, row) in names.iter().zip(&truth) {
            for (i, st) in COUNTED.iter().enumerate() {
                if ev
                    .get(&(name.clone(), st.to_string()))
                    .copied()
                    .unwrap_or(0)
                    != row[i]
                {
                    off += 1;
                }
            }
        }
        Ok(if off == 0 {
            "right".into()
        } else {
            format!("WRONG: {off} of 20 off")
        })
    };
    let t = Instant::now();
    let p = project(&sa)?;
    println!(
        "- the project's counts from events().count: {p:?} in {:?}",
        t.elapsed()
    );
    let t = Instant::now();
    let m = by_group(&sa)?;
    println!(
        "- the sprints' counts, events().count by group: {} groups in {:?}; {}",
        m.len(),
        t.elapsed(),
        agree(&sa)?
    );
    let t = Instant::now();
    let one = sa
        .events()
        .count(&EventQuery::new().kind("done").group("Sprint 0"), all)?;
    println!(
        "- one sprint's done, by group: {:?} in {:?}",
        one.iter().map(|c| c.count).sum::<u64>(),
        t.elapsed()
    );
    let t = Instant::now();
    for id in &ids[..100] {
        Draft::update(*id).set("status", "done").write(&sa)?;
    }
    println!(
        "- 100 status changes: {:?} each; counts after: {:?}; {}",
        t.elapsed() / 100,
        project(&sa)?,
        agree(&sa)?
    );
    sync(&sa)?;
    let sb = open(&b, &schema)?;
    let t1 = ids[1000];
    Draft::update(t1).set("status", "done").write(&sa)?;
    Draft::update(t1).set("status", "in_progress").write(&sb)?;
    sync(&sa)?;
    sync(&sb)?;
    sync(&sa)?;
    println!(
        "- the same task changed on two clones apart, then synced: a {}; b {}",
        agree(&sa)?,
        agree(&sb)?
    );
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// 16 and 17: what 0.2 adds: aggregates, database revisions

/// 16. The sprint's counts as aggregates (ADR-008), on the same data as section 10
fn aggregates_section(work: &Path) -> Res<()> {
    println!("\n## 16. Sprint counts as aggregates");
    stats_of(work, "aggregates", &model::schema_aggregates())?;
    // Two clones setting one task's status apart: does each sprint's aggregate agree once they sync?
    let w = work.join("agg-clones");
    std::fs::create_dir_all(&w)?;
    let (a, b) = clones(&w)?;
    let sa = open(&a, &model::schema_aggregates())?;
    let sprint = Draft::create("sprint").set("name", "S").write(&sa)?;
    let tasks = import(
        &sa,
        &(0..10)
            .map(|i| {
                Draft::create("task")
                    .set("key", format!("ATM-{i}"))
                    .set("status", "todo")
                    .link("in", sprint)
            })
            .collect::<Vec<_>>(),
    )?;
    sync(&sa)?;
    let sb = open(&b, &model::schema_aggregates())?;
    Draft::update(tasks[0]).set("status", "done").write(&sa)?;
    Draft::update(tasks[0])
        .set("status", "in_progress")
        .write(&sb)?;
    Draft::update(tasks[1])
        .set("status", "blocked")
        .write(&sb)?;
    // A task moved to another sprint on b
    let other = Draft::create("sprint").set("name", "T").write(&sb)?;
    Draft::create("task")
        .set("key", "ATM-X")
        .set("status", "done")
        .link("in", other)
        .write(&sb)?;
    sync(&sa)?;
    sync(&sb)?;
    sync(&sa)?;
    for (who, s) in [("a", &sa), ("b", &sb)] {
        println!(
            "- on {who} after the sync: S tasks {}, done {}, open {}, in_progress {}, blocked {}; T tasks {}",
            derived_count(s, sprint, "tasks")?,
            derived_count(s, sprint, "done")?,
            derived_count(s, sprint, "open")?,
            derived_count(s, sprint, "in_progress")?,
            derived_count(s, sprint, "blocked")?,
            derived_count(s, other, "tasks")?,
        );
    }
    Ok(())
}

fn ids_only(s: &Db) -> Res<usize> {
    count(s, &Query::kind("task"))
}

/// 100 status changes, one write each: the time of one
fn status_changes(s: &Db, ids: &[ItemId], status: &str) -> Res<Duration> {
    let t = Instant::now();
    for id in &ids[..100] {
        Draft::update(*id).set("status", status).write(s)?;
    }
    Ok(t.elapsed() / 100)
}

/// 18. What one write costs, and where: by the database's size, its sync mode, and on disk or in memory
fn write_cost_section(work: &Path) -> Res<()> {
    use sidedb::{InMemoryRepository, SyncMode};
    println!("\n## 18. What a write costs");
    for n in [100, 1_000, 10_000] {
        let r = repo(work, &format!("writes-{n}"))?;
        let s = open(&r, &model::schema_lean())?;
        let ids = import(&s, &bulk_tasks(n, &["todo"]))?;
        println!(
            "- {n} tasks on disk, sync scheduled (the default): a status change {:?}",
            status_changes(&s, &ids, "done")?
        );
        s.update(&Settings::new().sync(SyncMode::Manual))?;
        println!(
            "- the same, sync manual: {:?}",
            status_changes(&s, &ids, "in_progress")?
        );
        // Whether the gap is the mode or the change: manual again, back to the first change's value
        println!(
            "- sync manual again, back to done: {:?}",
            status_changes(&s, &ids, "done")?
        );
        let t = Instant::now();
        for id in &ids[..100] {
            get(&s, *id)?;
        }
        println!("- reading one item: {:?}", t.elapsed() / 100);
        // A query yields whole items: its cost grows with the matches, whatever the caller needs of them
        let t = Instant::now();
        let one = count(&s, &Query::kind("task").eq("key", "ATM-42"))?;
        println!("- a query matching {one}: {:?}", t.elapsed());
        let t = Instant::now();
        let all = ids_only(&s)?;
        println!("- a query matching {all}, counted: {:?}", t.elapsed());
        let t = Instant::now();
        let all = count_loaded(&s, &Query::kind("task"))?;
        println!(
            "- the same, every match loaded (0.2's way): {all} in {:?}",
            t.elapsed()
        );
        let t = Instant::now();
        let listed = crate::ids(&s, &Query::kind("task"))?.len();
        println!("- the same, its IDs: {listed} in {:?}", t.elapsed());
        let t = Instant::now();
        let limited = count(&s, &Query::kind("task").limit(10))?;
        println!("- the same with limit 10: {limited} in {:?}", t.elapsed());
    }
    // Manual from the start, on a fresh database: is the gap above the mode, or the items' third change?
    let r = repo(work, "writes-manual")?;
    let s = open(&r, &model::schema_lean())?;
    let ids = import(&s, &bulk_tasks(10_000, &["todo"]))?;
    s.update(&Settings::new().sync(SyncMode::Manual))?;
    println!(
        "- 10,000 tasks, sync manual from the start: a first status change {:?}",
        status_changes(&s, &ids, "done")?
    );
    println!(
        "- then a second, and a third: {:?}, {:?}",
        status_changes(&s, &ids, "in_progress")?,
        status_changes(&s, &ids, "done")?
    );
    let mem = InMemoryRepository::new();
    let s = mem
        .create_with(model::NAME)
        .schema(&model::schema_lean())
        .build()?;
    let ids = import(&s, &bulk_tasks(10_000, &["todo"]))?;
    println!(
        "- 10,000 tasks in memory: a status change {:?}",
        status_changes(&s, &ids, "done")?
    );
    let t = Instant::now();
    let n = ids_only(&s)?;
    println!(
        "- in memory, a query of 10,000 matches, counted: {n} in {:?}",
        t.elapsed()
    );
    Ok(())
}

/// 18b. Where a call's cost comes from (CR-447 c1): every call checks whether a sync is due, which scans the change
/// log since the last push, and reconciles deletions, which reads every item's version. A push moves the first; only
/// the number of items moves the second
fn per_call_probe(work: &Path) -> Res<()> {
    println!("\n## 18b. Where a call's cost comes from");
    for n in [1_000, 10_000, 30_000] {
        let (_remote, c) =
            remote_and_clone(work, &format!("probe-{n}.git"), &format!("probe-{n}"))?;
        let s = open(&c, &model::schema_lean())?;
        let ids = import(&s, &bulk_tasks(n, &["todo"]))?;
        let reads = |label: &str| -> Res<()> {
            let t = Instant::now();
            for id in &ids[..200] {
                get(&s, *id)?;
            }
            println!(
                "- {n} tasks, {label}: a read of one item {:?}",
                t.elapsed() / 200
            );
            Ok(())
        };
        reads("never pushed")?;
        sync(&s)?;
        reads("just pushed")?;
        s.update(&Settings::new().sync(sidedb::SyncMode::Manual))?;
        reads("pushed, sync manual")?;
    }
    Ok(())
}

/// 17. A database's revisions: its log, reading it at a revision, and reverting it to one
fn revisions_section(work: &Path) -> Res<()> {
    println!("\n## 17. Database revisions");
    let w = work.join("revs");
    std::fs::create_dir_all(&w)?;
    let (_a, _) = clones(&w)?;
    let s = open(&w.join("a"), &model::schema())?;
    let t = Draft::create("task")
        .set("key", "ATM-1")
        .set("name", "before")
        .set("status", "todo")
        .write(&s)?;
    sync(&s)?;
    let before = s
        .status()?
        .status
        .last_revision
        .ok_or("no revision after a sync")?;
    Draft::update(t)
        .set("name", "after")
        .set("status", "done")
        .write(&s)?;
    let u = Draft::create("task")
        .set("key", "ATM-2")
        .set("name", "new")
        .write(&s)?;
    sync(&s)?;
    println!("- the log:");
    for r in s.log(&LogQuery::new().limit(10))? {
        println!(
            "  - {} at {}: {:?}, {} item(s)",
            &r.id[..r.id.len().min(12)],
            r.time,
            r.message,
            r.items.len()
        );
    }
    let then = s.at(&Revision::Database(before.clone()))?;
    println!(
        "- read at the first revision: ATM-1 {:?} {:?}; ATM-2 there: {}",
        text(&then, t, "name")?,
        text(&then, t, "status")?,
        exists(&then, u)
    );
    match Draft::update(t)
        .set("name", "written in the past")
        .write(&then)
    {
        Ok(_) => println!("- a write to it: taken"),
        Err(e) => println!("- a write to it: refused: {e}"),
    }
    let report = s.revert(&Revision::Database(before))?;
    println!(
        "- the database reverted to it: changed {}, deleted {}, unchanged {}",
        report.changed.len(),
        report.deleted.len(),
        report.unchanged.len()
    );
    println!(
        "- after: ATM-1 {:?} {:?}; ATM-2 there: {}",
        text(&s, t, "name")?,
        text(&s, t, "status")?,
        exists(&s, u)
    );
    Ok(())
}
