//! ATM-1108's spike: does sidedb 0.1 carry atm's data? Each section prints what it found; the report is
//! docs/sidedb-0.1-spike.md. Run: `cargo run --release -- <an empty work folder>`

mod model;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sidedb::{
    Change, FieldType, GitTransport, ItemId, Lens, Query, Scalar, Since, Store, SyncPolicy, Update,
    Value,
};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> Res<()> {
    let args: Vec<String> = std::env::args().collect();
    // The child process of the change-feed section: one write, then the time it was made
    if args.get(1).map(String::as_str) == Some("write") {
        let mut store =
            Store::open_in_repository(PathBuf::from(&args[2]), model::NAME, model::schema())?;
        let id = store.put(
            Change::create("task")
                .set("key", "ATM-900")
                .set("name", "from another process"),
        )?;
        println!("{} {id}", now_ms());
        return Ok(());
    }
    // `push <folder> <tasks>`: only the push's cost, for a store of that many tasks
    if args.get(1).map(String::as_str) == Some("push") {
        let work = PathBuf::from(args.get(2).ok_or("give an empty work folder")?);
        std::fs::create_dir_all(&work)?;
        let n: usize = args.get(3).map_or(Ok(10_000), |s| s.parse())?;
        files_section(&work, n)?;
        push_section(&work, n)?;
        return Ok(());
    }
    // A watcher of the feeds section: ready, then the time it saw the next write, and its CPU time
    if args.get(1).map(String::as_str) == Some("watcher") {
        return watcher(Path::new(&args[2]));
    }
    // An agent of the many-agents section: `hammer <repo> <agent> <writes>`
    if args.get(1).map(String::as_str) == Some("hammer") {
        return hammer(Path::new(&args[2]), &args[3], args[4].parse()?);
    }
    // `stats <folder>` and `feeds <folder> <watchers>`: those sections alone
    if let (Some(mode), Some(folder)) = (args.get(1), args.get(2)) {
        let work = PathBuf::from(folder);
        std::fs::create_dir_all(&work)?;
        match mode.as_str() {
            "stats" => return stats_section(&work),
            "agents" => return many_agents_section(&work),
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

    let mut sa = Store::open_in_repository(&a, model::NAME, model::schema())?;
    let ids = model_section(&mut sa)?;
    let mut sb = Store::open_in_repository(&b, model::NAME, model::schema())?;
    sync_section(&a, &b, &mut sa, &mut sb, &ids)?;
    concurrent_section(&a, &b, &mut sa, &mut sb, &ids)?;
    feed_section(&a, &mut sa)?;
    history_section(&mut sa, ids.t1)?;
    drop((sa, sb));
    upgrade_section(&a, &b, &ids)?;
    schedule_section(&a, &b, &ids)?;
    bulk_section(&work)?;
    server_section(&a)?;
    stats_section(&work)?;
    feeds_section(&work, 20)?;
    many_agents_section(&work)?;
    Ok(())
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

fn derived_count(s: &Store, id: ItemId, field: &str) -> Res<String> {
    Ok(match s.derived(id)?.get(field) {
        Some(Scalar::Int(n)) => n.to_string(),
        Some(v) => format!("{v:?}"),
        None => "(none)".into(),
    })
}

/// 10. A sprint's counts derived in CEL from the tasks linking to it, and the project's counted by queries
fn stats_section(work: &Path) -> Res<()> {
    println!("\n## 10. Sprint and project stats");
    let r = repo(work, "stats")?;
    let mut s = Store::open_in_repository(&r, model::NAME, model::schema())?;
    let sprints: Vec<ItemId> = (0..5)
        .map(|i| {
            s.put(
                Change::create("sprint")
                    .set("name", format!("Sprint {i}"))
                    .set("state", "planned"),
            )
        })
        .collect::<Result<_, _>>()?;
    let statuses = ["todo", "in_progress", "done", "done", "skipped"];
    let changes: Vec<Change> = (0..10_000)
        .map(|i| {
            Change::create("task")
                .set("key", format!("ATM-{i}"))
                .set("name", format!("task number {i}"))
                .set("status", statuses[(i / 5) % statuses.len()])
                .set("sprint", format!("Sprint {}", i % sprints.len()))
                .link("in", sprints[i % sprints.len()])
        })
        .collect();
    let t = Instant::now();
    let ids = s.put_all(changes)?;
    println!(
        "- 10,000 tasks in 5 sprints of 2,000, one put_all: {:?}",
        t.elapsed()
    );
    let t = Instant::now();
    let counts = (
        derived_count(&s, sprints[0], "tasks")?,
        derived_count(&s, sprints[0], "done")?,
        derived_count(&s, sprints[0], "open")?,
    );
    println!(
        "- sprint 0's derived tasks, done, open: {counts:?}, read in {:?}",
        t.elapsed()
    );
    // ids[0] is in sprint 0, status todo
    let t = Instant::now();
    s.put(Change::update(ids[0]).set("status", "done"))?;
    println!(
        "- one task in it done: {:?}; done, open now {}, {}",
        t.elapsed(),
        derived_count(&s, sprints[0], "done")?,
        derived_count(&s, sprints[0], "open")?
    );
    let t = Instant::now();
    s.put(Change::update(ids[0]).set("name", "renamed"))?;
    println!("- one task in it renamed: {:?}", t.elapsed());
    // A sprint of three tasks, all finished: found by a query on its derived `open`
    let small = s.put(
        Change::create("sprint")
            .set("name", "Small")
            .set("state", "active"),
    )?;
    for st in ["done", "done", "skipped"] {
        s.put(Change::create("task").set("status", st).link("in", small))?;
    }
    let t = Instant::now();
    let finished = s.query(&Query::kind("sprint").eq("open", 0))?;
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
            s.query(&Query::kind("task").eq("status", st))?.len()
        ));
    }
    println!(
        "- the project's counts by status, four queries: {} in {:?}",
        line.join(", "),
        t.elapsed()
    );
    // The other way: the sprint as an indexed field of the task, and its counts by queries, with no derived field
    let t = Instant::now();
    let mut line = Vec::new();
    for st in ["todo", "in_progress", "done", "skipped"] {
        line.push(format!(
            "{st} {}",
            s.query(
                &Query::kind("task")
                    .eq("sprint", "Sprint 0")
                    .eq("status", st)
            )?
            .len()
        ));
    }
    println!(
        "- sprint 0's counts by status, by the task's indexed sprint, four queries: {} in {:?}",
        line.join(", "),
        t.elapsed()
    );
    Ok(())
}

/// The child of the feeds section: a store of its own, a cursor, "ready", then the next write it sees
fn watcher(r: &Path) -> Res<()> {
    let mut s = Store::open_in_repository(r, model::NAME, model::schema())?;
    let cursor = s.changes(Since::Now, Duration::ZERO)?.cursor;
    println!("ready");
    let ch = s.changes(Since::After(cursor), Duration::from_secs(30))?;
    println!("{} {} {}", now_ms(), ch.items.len(), cpu_ticks());
    Ok(())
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

/// 11. Many watchers on one database: each agent's review watch is a process of its own
fn feeds_section(work: &Path, n: usize) -> Res<()> {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    println!("\n## 11. {n} watchers, one write");
    let r = repo(work, &format!("feeds-{n}"))?;
    let mut s = Store::open_in_repository(&r, model::NAME, model::schema())?;
    s.put(
        Change::create("task")
            .set("key", "ATM-1")
            .set("name", "first"),
    )?;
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
    s.put(
        Change::create("task")
            .set("key", "ATM-2")
            .set("name", "seen by all"),
    )?;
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

struct Ids {
    t1: ItemId,
    t2: ItemId,
}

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

/// A bare remote and two clones of it, each with a commit
fn clones(work: &Path) -> Res<(PathBuf, PathBuf)> {
    let remote = work.join("remote.git");
    git(
        work,
        &["init", "--bare", "-b", "main", remote.to_str().unwrap()],
    )?;
    let a = work.join("a");
    git(work, &["clone", remote.to_str().unwrap(), "a"])?;
    for (k, v) in [("user.name", "Ada"), ("user.email", "ada@example.invalid")] {
        git(&a, &["config", k, v])?;
    }
    std::fs::write(a.join("README.md"), "spike\n")?;
    git(&a, &["add", "README.md"])?;
    git(&a, &["commit", "-m", "start"])?;
    git(&a, &["push", "origin", "main"])?;
    let b = work.join("b");
    git(work, &["clone", remote.to_str().unwrap(), "b"])?;
    for (k, v) in [("user.name", "Bo"), ("user.email", "bo@example.invalid")] {
        git(&b, &["config", k, v])?;
    }
    Ok((a, b))
}

fn text(store: &Store, id: ItemId, field: &str) -> Res<String> {
    let item = store.get(id)?.ok_or("no item")?;
    Ok(match item.field(field) {
        Some(Value::Text(s)) => s.clone(),
        Some(Value::Scalar(Scalar::String(s))) => s.clone(),
        Some(v) => format!("{v:?}"),
        None => "(none)".into(),
    })
}

fn ready(store: &Store) -> Res<Vec<String>> {
    let ids = store.query(&Query::kind("task").eq("ready", true))?;
    ids.into_iter().map(|id| text(store, id, "key")).collect()
}

fn model_section(s: &mut Store) -> Res<Ids> {
    println!("## 1. atm's kinds as a schema");
    let sprint = s.put(
        Change::create("sprint")
            .set("name", "Reviews")
            .set("state", "active"),
    )?;
    let t1 = s.put(
        Change::create("task")
            .set("key", "ATM-1")
            .set("name", "first")
            .set("status", "todo")
            .set_text("description", "The middle.")
            .link("in", sprint),
    )?;
    let t2 = s.put(
        Change::create("task")
            .set("key", "ATM-2")
            .set("name", "second, after the first")
            .set("status", "todo")
            .link("depends_on", t1)
            .link("in", sprint),
    )?;
    s.put(
        Change::update(t1)
            .push("notes", "a note")
            .push("notes", "another"),
    )?;
    let review = s.put(
        Change::create("review")
            .set("key", "CR-1")
            .set("state", "waiting")
            .link("about", t1),
    )?;
    s.put(
        Change::create("round")
            .set("number", 1)
            .set("recipe", "commits a1b2..c3d4")
            .link("of", review),
    )?;
    let c = s.put(
        Change::create("comment")
            .set_text("body", "Why this way?")
            .set("path", "src/x.rs")
            .set("lines", "10-12")
            .link("on", review),
    )?;
    s.put(
        Change::create("comment")
            .set_text("body", "Because.")
            .link("on", review)
            .link("reply_to", c),
    )?;
    println!("- ready, with ATM-2 waiting on ATM-1: {:?}", ready(s)?);
    s.put(Change::update(t1).set("status", "done"))?;
    println!(
        "- ready, once ATM-1 is done: {:?} (ATM-2 re-derived as ATM-1's neighbor)",
        ready(s)?
    );
    println!("- notes: {}", text(s, t1, "notes")?);
    println!("- search 'middle': {} item(s)", s.search("middle")?.len());
    Ok(Ids { t1, t2 })
}

fn transport(repo: &Path) -> Res<GitTransport> {
    Ok(GitTransport::for_database(repo, model::NAME)?.with_message("atm: sync"))
}

fn sync_section(a: &Path, b: &Path, sa: &mut Store, sb: &mut Store, ids: &Ids) -> Res<()> {
    println!("\n## 2. Sync through git");
    let t = Instant::now();
    let report = sa.sync(&mut transport(a)?)?;
    println!(
        "- a pushes: {} item(s) in {:?}",
        report.pushed.len(),
        t.elapsed()
    );
    let t = Instant::now();
    let report = sb.sync(&mut transport(b)?)?;
    println!(
        "- b pulls: {} item(s) in {:?}",
        report.pulled.len(),
        t.elapsed()
    );
    println!("- b sees ATM-2 as {}", text(sb, ids.t2, "status")?);
    println!(
        "- refs on the remote: {}",
        git(a, &["ls-remote", "origin"])?.replace('\n', "; ")
    );
    Ok(())
}

fn concurrent_section(a: &Path, b: &Path, sa: &mut Store, sb: &mut Store, ids: &Ids) -> Res<()> {
    println!("\n## 3. Writes made apart");
    sa.put(Change::update(ids.t2).set("status", "in_progress"))?;
    sb.put(Change::update(ids.t2).set("status", "done"))?;
    sa.put(Change::update(ids.t1).insert_text("description", 0, "Ada's start. "))?;
    let len = text(sb, ids.t1, "description")?.chars().count();
    sb.put(Change::update(ids.t1).insert_text("description", len, " Bo's end."))?;
    let ka = sa.put(
        Change::create("task")
            .set("key", "ATM-3")
            .set("name", "a's third")
            .set("status", "todo"),
    )?;
    let kb = sb.put(
        Change::create("task")
            .set("key", "ATM-3")
            .set("name", "b's third")
            .set("status", "todo"),
    )?;
    sa.sync(&mut transport(a)?)?;
    let report = sb.sync(&mut transport(b)?)?;
    println!(
        "- b's merge reports {} concurrent write(s): {:?}",
        report.concurrent_writes.len(),
        report.concurrent_writes
    );
    sa.sync(&mut transport(a)?)?;
    println!(
        "- ATM-2's status: a {}, b {} (the rule: done wins)",
        text(sa, ids.t2, "status")?,
        text(sb, ids.t2, "status")?
    );
    println!(
        "- ATM-1's description on a: {:?}",
        text(sa, ids.t1, "description")?
    );
    println!(
        "- ATM-1's description on b: {:?}",
        text(sb, ids.t1, "description")?
    );
    let clash = sa.query(&Query::kind("task").eq("key", "ATM-3"))?;
    println!(
        "- tasks keyed ATM-3 after the merge: {} (a's {ka}, b's {kb}): a clash atm must renumber",
        clash.len()
    );
    // ADR-009's renumbering, by a rule every replica applies alike: the higher ID takes the next free number
    let loser = *clash.iter().max().ok_or("no clash")?;
    sa.put(
        Change::update(loser)
            .set("key", "ATM-4")
            .message("renumber a clashing key"),
    )?;
    sa.sync(&mut transport(a)?)?;
    sb.sync(&mut transport(b)?)?;
    println!(
        "- after renumbering on a and syncing: b has ATM-3 x{}, ATM-4 x{}",
        sb.query(&Query::kind("task").eq("key", "ATM-3"))?.len(),
        sb.query(&Query::kind("task").eq("key", "ATM-4"))?.len()
    );
    Ok(())
}

/// A child of the many-agents section: `count` writes to ATM-77 in the same clone as the others
fn hammer(r: &Path, agent: &str, count: usize) -> Res<()> {
    let mut s = Store::open_in_repository(r, model::NAME, model::schema())?;
    let id = *s
        .query(&Query::kind("task").eq("key", "ATM-77"))?
        .first()
        .ok_or("no ATM-77")?;
    for i in 0..count {
        s.put(
            Change::update(id)
                .push("notes", format!("agent {agent} note {i}"))
                .insert_text("description", 0, agent)
                .set(
                    "status",
                    if i % 2 == 0 {
                        "in_progress"
                    } else {
                        "in_review"
                    },
                ),
        )?;
    }
    println!("ok");
    Ok(())
}

fn count_in(s: &Store, id: ItemId, field: &str, needle: &str) -> Res<usize> {
    Ok(text(s, id, field)?.matches(needle).count())
}

/// 12. Several agents on one task: two clones writing apart, then four processes at once in one clone
fn many_agents_section(work: &Path) -> Res<()> {
    println!("\n## 12. Several agents on one task");
    let w = work.join("many");
    std::fs::create_dir_all(&w)?;
    let (a, b) = clones(&w)?;
    let mut sa = Store::open_in_repository(&a, model::NAME, model::schema())?;
    let mut sb = Store::open_in_repository(&b, model::NAME, model::schema())?;
    let id = sa.put(
        Change::create("task")
            .set("key", "ATM-77")
            .set("name", "shared")
            .set("status", "todo")
            .set_text("description", "Base.")
            .push("notes", "first note"),
    )?;
    sa.sync(&mut transport(&a)?)?;
    sb.sync(&mut transport(&b)?)?;
    // Apart: each clone adds a note, renames, edits the description and sets a status
    sa.put(
        Change::update(id)
            .push("notes", "a's note")
            .set("name", "a's name")
            .insert_text("description", 0, "A: ")
            .set("status", "in_review"),
    )?;
    sb.put(
        Change::update(id)
            .push("notes", "b's note")
            .set("name", "b's name")
            .insert_text("description", 5, " :B")
            .set("status", "in_progress"),
    )?;
    sa.sync(&mut transport(&a)?)?;
    let report = sb.sync(&mut transport(&b)?)?;
    sa.sync(&mut transport(&a)?)?;
    let fields: Vec<&str> = report
        .concurrent_writes
        .iter()
        .map(|w| w.field.as_str())
        .collect();
    println!("- b's merge reports concurrent writes on: {fields:?}");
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
    // At once, in one clone: four agents' processes, 50 writes each to the same task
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
    let mut sa = Store::open_in_repository(&a, model::NAME, model::schema())?;
    println!(
        "- four processes at once, 50 writes each: {ok} of 4 finished in {elapsed:?}; the task has {} of their 200 notes, and {} of their 200 letters in its description, status {:?}",
        count_in(&sa, id, "notes", "agent ")?,
        ["W", "X", "Y", "Z"]
            .iter()
            .map(|l| count_in(&sa, id, "description", l))
            .sum::<Res<usize>>()?,
        text(&sa, id, "status")?
    );
    sa.sync(&mut transport(&a)?)?;
    sb.sync(&mut transport(&b)?)?;
    println!(
        "- after a sync, b has {} of the 200 notes",
        count_in(&sb, id, "notes", "agent ")?
    );
    Ok(())
}

fn feed_section(a: &Path, sa: &mut Store) -> Res<()> {
    println!("\n## 4. The change feed, across processes");
    let cursor = sa.changes(Since::Now, Duration::ZERO)?.cursor;
    let exe = std::env::current_exe()?;
    let child = std::thread::spawn({
        let a = a.to_path_buf();
        move || Command::new(exe).arg("write").arg(a).output()
    });
    let changes = sa.changes(Since::After(cursor), Duration::from_secs(10))?;
    let seen = now_ms();
    let out = child.join().unwrap()?;
    let line = String::from_utf8_lossy(&out.stdout);
    let written: u128 = line
        .split_whitespace()
        .next()
        .ok_or("child wrote nothing")?
        .parse()?;
    println!(
        "- seen {} item(s), {} ms after the other process's write returned",
        changes.items.len(),
        seen.saturating_sub(written)
    );
    Ok(())
}

fn history_section(s: &mut Store, t1: ItemId) -> Res<()> {
    println!("\n## 5. History and undo");
    for name in ["first, renamed", "first, renamed again"] {
        s.put(Change::update(t1).set("name", name))?;
    }
    let history = s.history(t1)?.ok_or("no history")?;
    println!("- ATM-1 has {} commit(s):", history.commits.len());
    for c in &history.commits {
        println!("  - {c:?}");
    }
    let first = history.commits.first().ok_or("none")?.id.clone();
    s.revert_item(t1, first)?;
    println!(
        "- after reverting to its first commit: name {:?}, status {:?}, description {:?}, notes {}",
        text(s, t1, "name")?,
        text(s, t1, "status")?,
        text(s, t1, "description")?,
        text(s, t1, "notes")?
    );
    Ok(())
}

/// One machine on a newer atm: its schema adds a field by a lens; the other still opens with the old one
fn upgrade_section(a: &Path, b: &Path, ids: &Ids) -> Res<()> {
    println!("\n## 8. A newer atm on one machine");
    let v2 = model::schema().lens(
        Lens::new()
            .add_field("task", "due", FieldType::Scalar, None)
            .index("task", "due"),
    );
    let mut sa = Store::open_in_repository(a, model::NAME, v2)?;
    sa.put(Change::update(ids.t2).set("due", "2026-12-31"))?;
    sa.sync(&mut transport(a)?)?;
    println!("- a writes `due` with schema 2 and pushes");
    match Store::open_in_repository(b, model::NAME, model::schema()) {
        Err(e) => println!("- b, still on schema 1, opening: refused: {e}"),
        Ok(mut sb) => {
            let report = sb.sync(&mut transport(b)?);
            println!(
                "- b, still on schema 1, syncs: {:?}",
                report.map(|r| r.pulled.len())
            );
            println!("- b reads ATM-2's due: {:?}", text(&sb, ids.t2, "due"));
            let write = sb.put(Change::update(ids.t2).set("name", "renamed on the old schema"));
            println!("- b writes ATM-2's name: {:?}", write.map(|_| "ok"));
            match sb.put(Change::update(ids.t2).set("due", "2027-01-01")) {
                Ok(_) => println!("- b writes ATM-2's due: ok"),
                Err(e) => println!("- b writes ATM-2's due: refused: {e}"),
            }
            if let Ok(r) = sb.sync(&mut transport(b)?) {
                println!("- b pushes: {} item(s)", r.pushed.len());
            }
        }
    }
    let mut sa = Store::open_in_repository(
        a,
        model::NAME,
        model::schema().lens(
            Lens::new()
                .add_field("task", "due", FieldType::Scalar, None)
                .index("task", "due"),
        ),
    )?;
    sa.sync(&mut transport(a)?)?;
    println!(
        "- a after b's push: ATM-2 is {:?}, due {:?}",
        text(&sa, ids.t2, "name")?,
        text(&sa, ids.t2, "due")?
    );
    let late = sa.query(&Query::kind("task").eq("due", "2026-12-31"))?;
    println!("- a queries due = 2026-12-31: {}", late.len());
    Ok(())
}

/// Sync by sidedb's schedule: attached once, run by whoever calls the store
fn schedule_section(a: &Path, b: &Path, ids: &Ids) -> Res<()> {
    println!("\n## 9. Sync on a schedule");
    let policy = SyncPolicy::default()
        .every(Duration::from_secs(5))
        .after_write(Duration::from_secs(1));
    let mut sa = Store::open_in_repository(a, model::NAME, model::schema())?;
    sa.sync_through(transport(a)?, policy.clone())?;
    let mut sb = Store::open_in_repository(b, model::NAME, model::schema())?;
    sb.sync_through(transport(b)?, policy)?;
    sa.put(Change::update(ids.t1).set("name", "named on a, synced by schedule"))?;
    let status = sa.sync_if_due()?;
    println!("- a's sync_if_due right after a write: {status:?}");
    let start = Instant::now();
    loop {
        let status = sa.sync_if_due()?;
        let _ = status;
        sb.sync_if_due()?;
        if text(&sb, ids.t1, "name")? == "named on a, synced by schedule" {
            println!(
                "- b sees a's write after {:?}, each side calling sync_if_due",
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
    println!("- b's status: {:?}", sb.sync_if_due()?);
    Ok(())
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

/// What creating `n` small files costs on its own, as a push of `n` items writes one each before git hashes them
fn files_section(work: &Path, n: usize) -> Res<()> {
    println!("## Files alone: {n}");
    let dir = work.join("files");
    std::fs::create_dir_all(&dir)?;
    let body = vec![b'x'; 1300];
    let t = Instant::now();
    for i in 0..n {
        std::fs::write(dir.join(format!("{i}.tmp")), &body)?;
    }
    println!("- {n} files of 1.3 KB written: {:?}", t.elapsed());
    let t = Instant::now();
    std::fs::remove_dir_all(&dir)?;
    println!("- and removed: {:?}", t.elapsed());
    Ok(())
}

/// A push's phases for a store of `n` tasks: the first push, then one change, then 100
fn push_section(work: &Path, n: usize) -> Res<()> {
    println!("\n## Pushes: {n} tasks");
    let remote = work.join("push.git");
    git(
        work,
        &["init", "--bare", "-b", "main", remote.to_str().unwrap()],
    )?;
    let c = work.join("p");
    git(work, &["clone", remote.to_str().unwrap(), "p"])?;
    git(&c, &["config", "user.name", "Cy"])?;
    git(&c, &["config", "user.email", "cy@example.invalid"])?;
    std::fs::write(c.join("README.md"), "push\n")?;
    git(&c, &["add", "README.md"])?;
    git(&c, &["commit", "-m", "start"])?;
    git(&c, &["push", "origin", "main"])?;
    let mut s = Store::open_in_repository(&c, model::NAME, model::schema())?;
    let changes: Vec<Change> = (0..n)
        .map(|i| {
            Change::create("task")
                .set("key", format!("ATM-{i}"))
                .set("name", format!("task number {i}"))
                .set("status", "todo")
                .set_text(
                    "description",
                    format!("Describes task {i}: a few words about the work, and why."),
                )
        })
        .collect();
    let ids = s.put_all(changes)?;
    let t = Instant::now();
    let report = s.sync(&mut transport(&c)?)?;
    println!(
        "- first push: {} item(s) in {:?}",
        report.pushed.len(),
        t.elapsed()
    );
    for count in [1, 1, 100] {
        let batch: Vec<Change> = ids
            .iter()
            .take(count)
            .map(|id| Change::update(*id).set("status", "done"))
            .collect();
        s.put_all(batch)?;
        let t = Instant::now();
        let report = s.sync(&mut transport(&c)?)?;
        println!(
            "- push of {count} change(s): {} item(s) in {:?}",
            report.pushed.len(),
            t.elapsed()
        );
    }
    let t = Instant::now();
    let report = s.sync(&mut transport(&c)?)?;
    println!(
        "- sync with nothing new: {} pushed in {:?}",
        report.pushed.len(),
        t.elapsed()
    );
    // A new machine: a fresh clone's first pull of the whole database, then a pull of one change
    let d = work.join("q");
    git(work, &["clone", "-q", remote.to_str().unwrap(), "q"])?;
    git(&d, &["config", "user.name", "Di"])?;
    git(&d, &["config", "user.email", "di@example.invalid"])?;
    let t = Instant::now();
    let mut sd = Store::open_in_repository(&d, model::NAME, model::schema())?;
    let report = sd.sync(&mut transport(&d)?)?;
    println!(
        "- a new clone's first pull: {} item(s) in {:?}, open included",
        report.pulled.len(),
        t.elapsed()
    );
    let t = Instant::now();
    let todo = sd.query(&Query::kind("task").eq("status", "todo"))?.len();
    println!("- then a query there: {todo} to do, in {:?}", t.elapsed());
    s.put(Change::update(ids[n - 1]).set("status", "done"))?;
    s.sync(&mut transport(&c)?)?;
    let t = Instant::now();
    let report = sd.sync(&mut transport(&d)?)?;
    println!(
        "- a pull of one change: {} item(s) in {:?}",
        report.pulled.len(),
        t.elapsed()
    );
    Ok(())
}

fn bulk_section(work: &Path) -> Res<()> {
    println!("\n## 6. 10,000 tasks");
    let remote = work.join("bulk.git");
    git(
        work,
        &["init", "--bare", "-b", "main", remote.to_str().unwrap()],
    )?;
    let c = work.join("c");
    git(work, &["clone", remote.to_str().unwrap(), "c"])?;
    git(&c, &["config", "user.name", "Cy"])?;
    git(&c, &["config", "user.email", "cy@example.invalid"])?;
    std::fs::write(c.join("README.md"), "bulk\n")?;
    git(&c, &["add", "README.md"])?;
    git(&c, &["commit", "-m", "start"])?;
    git(&c, &["push", "origin", "main"])?;
    let mut s = Store::open_in_repository(&c, model::NAME, model::schema())?;
    let statuses = ["todo", "in_progress", "done", "done", "done"];
    let changes: Vec<Change> = (0..10_000)
        .map(|i| {
            Change::create("task")
                .set("key", format!("ATM-{i}"))
                .set("name", format!("task number {i}"))
                .set("status", statuses[i % statuses.len()])
                .set("priority", format!("P{}", i % 4))
                .set_text(
                    "description",
                    format!("Describes task {i}: a few words about the work, and why."),
                )
        })
        .collect();
    let t = Instant::now();
    let ids = s.put_all(changes)?;
    println!("- 10,000 written in one put_all: {:?}", t.elapsed());
    // Dependencies on a tenth of them: a chain of 1,000
    let t = Instant::now();
    for w in ids.chunks(10).take(1000).collect::<Vec<_>>().windows(2) {
        s.put(Change::update(w[1][0]).link("depends_on", w[0][0]))?;
    }
    println!("- 1,000 links, one put each: {:?}", t.elapsed());
    drop(s);
    let t = Instant::now();
    let mut s = Store::open_in_repository(&c, model::NAME, model::schema())?;
    println!("- open again: {:?}", t.elapsed());
    let t = Instant::now();
    let todo = s.query(&Query::kind("task").eq("status", "todo"))?;
    println!("- query status = todo: {} in {:?}", todo.len(), t.elapsed());
    let t = Instant::now();
    let r = s.query(&Query::kind("task").eq("ready", true))?;
    println!("- query ready: {} in {:?}", r.len(), t.elapsed());
    let t = Instant::now();
    let items: Vec<_> = todo
        .iter()
        .filter_map(|id| s.get(*id).ok().flatten())
        .collect();
    println!("- load those {} items: {:?}", items.len(), t.elapsed());
    let t = Instant::now();
    let found = s.search("number 4242")?;
    println!("- search: {} in {:?}", found.len(), t.elapsed());
    let t = Instant::now();
    s.put(Change::update(ids[7]).set("status", "done"))?;
    println!("- one status change: {:?}", t.elapsed());
    let t = Instant::now();
    let report = s.sync(&mut transport(&c)?)?;
    println!(
        "- first push: {} item(s) in {:?}",
        report.pushed.len(),
        t.elapsed()
    );
    s.put(Change::update(ids[8]).set("status", "done"))?;
    let t = Instant::now();
    s.sync(&mut transport(&c)?)?;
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

fn server_section(a: &Path) -> Res<()> {
    println!("\n## 7. In an async server");
    let store = Arc::new(Mutex::new(Store::open_in_repository(
        a,
        model::NAME,
        model::schema(),
    )?));
    // The watch on its own thread, with a store of its own
    let stop = Arc::new(AtomicBool::new(false));
    let shown = Arc::new(AtomicUsize::new(0));
    let watcher = std::thread::spawn({
        let (a, stop, shown) = (a.to_path_buf(), stop.clone(), shown.clone());
        move || -> Result<(), String> {
            let mut w = Store::open_in_repository(&a, model::NAME, model::schema())
                .map_err(|e| e.to_string())?;
            w.watching()
                .kinds(["task"])
                .until(&stop)
                .watch(|u| {
                    if let Update::Show { .. } = u {
                        shown.fetch_add(1, Ordering::Relaxed);
                    }
                })
                .map_err(|e| e.to_string())
        }
    });
    std::thread::sleep(Duration::from_millis(300));
    let before = shown.load(Ordering::Relaxed);
    let rt = tokio::runtime::Runtime::new()?;
    let t = Instant::now();
    rt.block_on(async {
        let mut handles = Vec::new();
        for i in 0..200 {
            let store = store.clone();
            handles.push(tokio::task::spawn_blocking(
                move || -> Result<(), String> {
                    let mut s = store.lock().unwrap();
                    if i % 4 == 0 {
                        s.put(
                            Change::create("task")
                                .set("key", format!("ATM-S{i}"))
                                .set("status", "todo"),
                        )
                        .map_err(|e| e.to_string())?;
                    } else {
                        s.query(&Query::kind("task").eq("status", "todo"))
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
    std::thread::sleep(Duration::from_millis(500));
    stop.store(true, Ordering::Relaxed);
    watcher.join().unwrap()?;
    println!(
        "- the watch thread saw {} new task(s) shown",
        shown.load(Ordering::Relaxed) - before
    );
    Ok(())
}
