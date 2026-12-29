//! Section 24: what 0.7 adds (its ADR-012) for atm: `Database::cursor`, the cursor after the latest change without
//! reading an item (SDB-IN-16, what ATM-1257's page stamp waits for), against 0.6's way of reading every change;
//! `Database::batch`, several writes with one sync; and a handle that syncs only when asked (`SyncControl::Manual`)

use std::path::Path;
use std::time::{Duration, Instant};

use sidedb::{Database, Repository, RepositoryOptions, Settings, SyncControl, SyncOptions};

use super::{
    Db, Draft, GitRepository, Res, bulk_tasks, changed_since, git, import, model, now_cursor, open,
    remote_and_clone,
};

pub fn section(work: &Path) -> Res<()> {
    println!("\n## 24. What 0.7 adds: the cursor without a read, batch, a handle that syncs only when asked");
    for n in [5_000, 10_000] {
        cursor_part(work, n)?;
    }
    batch_part(work)?;
    manual_part(work)?;
    Ok(())
}

/// The least of `runs` timings of `f`
fn fastest(runs: u32, mut f: impl FnMut() -> Res<()>) -> Res<Duration> {
    let mut best = Duration::MAX;
    for _ in 0..runs {
        let t = Instant::now();
        f()?;
        best = best.min(t.elapsed());
    }
    Ok(best)
}

fn cursor_part(work: &Path, n: usize) -> Res<()> {
    println!("\n### The latest cursor at {n} tasks");
    let (_, c) = remote_and_clone(work, &format!("cursor-{n}.git"), &format!("cursor-{n}"))?;
    let s = open(&c, &model::schema())?;
    let ids = import(&s, &bulk_tasks(n, &["todo", "in_progress", "done"]))?;
    let full = fastest(3, || now_cursor(&s).map(|_| ()))?;
    let head = fastest(1_000, || s.cursor().map(|_| ()).map_err(Into::into))?;
    println!("- 0.6's way, every change read for the last cursor: {full:?}");
    println!("- `Database::cursor()`: {head:?}");
    let before = s.cursor()?;
    println!(
        "- the same cursor both ways: {}",
        now_cursor(&s)? == before
    );
    let (since, _) = changed_since(&s, before)?;
    println!("- changes after it: {}", since.len());
    Draft::update(ids[3]).set("status", "done").write(&s)?;
    let after = s.cursor()?;
    let (since, _) = changed_since(&s, before)?;
    println!(
        "- after one write: the cursor moved {}, {} change after the old one, the new one is the feed's last: {}",
        after != before,
        since.len(),
        now_cursor(&s)? == after
    );
    // Another handle on the same clone, as another atm process writes: the server's stamp must move
    let other = open(&c, &model::schema())?;
    Draft::update(ids[4]).set("status", "done").write(&other)?;
    println!(
        "- a write by another handle moves this one's cursor: {}",
        s.cursor()? != after
    );
    Ok(())
}

/// The remote's commits, all refs: one more for each push
fn commits(remote: &Path) -> Res<usize> {
    Ok(git(remote, &["rev-list", "--all", "--count"])?.parse()?)
}

/// A sync due right after each write, so a write pays for a push: the case batch is for
fn due_after_each_write(s: &Db) -> Res<()> {
    s.update(
        &Settings::new()
            .sync_every(Duration::from_secs(600))
            .sync_after_write(Duration::ZERO),
    )?;
    Ok(())
}

fn batch_part(work: &Path) -> Res<()> {
    println!("\n### Batch: 100 status changes, a sync due after each write");
    let (remote, c) = remote_and_clone(work, "batch.git", "batch")?;
    let s = open(&c, &model::schema())?;
    let ids = import(&s, &bulk_tasks(1_000, &["todo"]))?;
    super::sync(&s)?;
    due_after_each_write(&s)?;
    let pushes = commits(&remote)?;
    let t = Instant::now();
    for id in &ids[..100] {
        Draft::update(*id).set("status", "done").write(&s)?;
    }
    let one_by_one = t.elapsed();
    let one_by_one_pushes = commits(&remote)? - pushes;
    println!("- one write at a time: {one_by_one:?}, {one_by_one_pushes} pushes");
    let pushes = commits(&remote)?;
    let t = Instant::now();
    s.batch(|db| {
        for id in &ids[100..200] {
            Draft::update(*id)
                .set("status", "done")
                .write(db)
                .map_err(|e| sidedb::Error::InvalidArgument(e.to_string()))?;
        }
        Ok::<(), sidedb::Error>(())
    })?;
    let batched = t.elapsed();
    println!(
        "- in one batch: {batched:?}, {} pushes",
        commits(&remote)? - pushes
    );
    Ok(())
}

fn manual_part(work: &Path) -> Res<()> {
    println!("\n### A handle that syncs only when asked, a sync due after each write");
    let (remote, c) = remote_and_clone(work, "manual.git", "manual")?;
    let ids = {
        let s = open(&c, &model::schema())?;
        let ids = import(&s, &bulk_tasks(100, &["todo"]))?;
        super::sync(&s)?;
        due_after_each_write(&s)?;
        ids
    };
    let repo = GitRepository::open(&RepositoryOptions::new(&c))?;
    let s = repo
        .database_with(model::NAME)
        .sync(SyncControl::Manual)
        .build()?;
    let pushes = commits(&remote)?;
    let t = Instant::now();
    for id in &ids[..20] {
        Draft::update(*id).set("status", "done").write(&s)?;
    }
    println!(
        "- 20 writes: {:?}, {} pushes",
        t.elapsed(),
        commits(&remote)? - pushes
    );
    let t = Instant::now();
    let report = s.sync()?;
    println!(
        "- then `sync()`, the sync due: {} in {:?}, {} pushes",
        report.map_or("none".to_owned(), |r| format!("{} pushed", r.pushed.len())),
        t.elapsed(),
        commits(&remote)? - pushes
    );
    let report = s.sync()?;
    println!(
        "- `sync()` again, nothing written since: {}",
        report.map_or("none due".to_owned(), |r| format!("{} pushed", r.pushed.len()))
    );
    Draft::update(ids[30]).set("status", "done").write(&s)?;
    let report = s.sync_with(&SyncOptions::new().now())?;
    println!(
        "- `sync_with(now)` after one more write: {}",
        report.map_or("none".to_owned(), |r| format!("{} pushed", r.pushed.len()))
    );
    drop(s);
    println!(
        "- dropped: no push of its own ({} in all)",
        commits(&remote)? - pushes
    );
    Ok(())
}
