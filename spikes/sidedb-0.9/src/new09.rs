//! Section 26: what 0.9 adds for atm: `Repository::status` no longer syncs (SDB-IN-25, what ATM-1402 found), and OR
//! in queries (`Query::any_of`, its ADR-019), what atm's filters with several values could ask in one query

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

use sidedb::{Condition, GitRepository, ItemId, Query, Repository, RepositoryOptions, SyncControl, SyncOptions};

use super::{Draft, Res, count, git, ids, import, model, open, remote_and_clone};

pub fn section(work: &Path) -> Res<()> {
    println!("\n## 26. What 0.9 adds: a status that never syncs, OR in queries");
    status_part(work)?;
    any_of_part(work)?;
    Ok(())
}

fn remote_ref(remote: &Path) -> Res<String> {
    Ok(git(remote, &["for-each-ref", "--format=%(objectname) %(refname)", "refs/"])?
        .lines()
        .filter(|line| !line.ends_with("refs/heads/main"))
        .collect::<Vec<_>>()
        .join(", "))
}

fn status_part(work: &Path) -> Res<()> {
    println!("\n### Repository::status and a write a manual handle left waiting");
    let (remote, c) = remote_and_clone(work, "status.git", "status")?;
    {
        let s = open(&c, &model::schema())?;
        import(&s, &bulk_tasks(3))?;
        s.sync_with(&SyncOptions::new().now())?;
    }
    let pushed = remote_ref(&remote)?;
    println!("- the remote after the first sync: {pushed}");
    let repo = GitRepository::open(&RepositoryOptions::new(&c))?;
    let manual = repo.database_with(model::NAME).sync(SyncControl::Manual).build()?;
    Draft::create("task").set("key", "ATM-100").set("name", "written by hand").write(&manual)?;
    println!("- a write through a manual handle: the remote moved {}", remote_ref(&remote)? != pushed);
    let t = Instant::now();
    let kept: Vec<String> = repo.status()?.filter_map(Result::ok).map(|s| s.name).collect();
    println!(
        "- Repository::status listed {kept:?} in {:?}: the remote moved {}",
        t.elapsed(),
        remote_ref(&remote)? != pushed
    );
    for _ in 0..3 {
        repo.status()?.for_each(drop);
    }
    println!("- three more listings: the remote moved {}", remote_ref(&remote)? != pushed);
    drop(manual);
    println!("- the manual handle dropped: the remote moved {}", remote_ref(&remote)? != pushed);
    let manual = repo.database_with(model::NAME).sync(SyncControl::Manual).build()?;
    manual.sync_with(&SyncOptions::new().now())?;
    println!("- an explicit sync: the remote moved {}", remote_ref(&remote)? != pushed);
    Ok(())
}

const SPRINTS: [&str; 5] = ["S1", "S2", "S3", "S4", "S5"];

fn bulk_tasks(n: usize) -> Vec<Draft> {
    (0..n)
        .map(|i| {
            let draft = Draft::create("task")
                .set("key", format!("ATM-{i}"))
                .set("name", format!("task number {i}"))
                .set("status", ["todo", "in_progress", "done"][i % 3])
                .set("priority", format!("P{}", i % 4));
            match i % 6 {
                5 => draft,
                k => draft.set("sprint", SPRINTS[k]),
            }
        })
        .collect()
}

fn median(mut run: impl FnMut() -> Res<()>) -> Res<std::time::Duration> {
    let mut times = Vec::with_capacity(50);
    for _ in 0..50 {
        let t = Instant::now();
        run()?;
        times.push(t.elapsed());
    }
    times.sort();
    Ok(times[times.len() / 2])
}

fn set(found: Vec<ItemId>) -> BTreeSet<String> {
    found.into_iter().map(|id| id.to_string()).collect()
}

fn any_of_part(work: &Path) -> Res<()> {
    println!("\n### OR in queries, at 10,000 tasks");
    let (_, c) = remote_and_clone(work, "anyof.git", "anyof")?;
    let s = open(&c, &model::schema())?;
    let t = Instant::now();
    import(&s, &bulk_tasks(10_000))?;
    println!("- 10,000 tasks imported in {:?}, a sixth in no sprint", t.elapsed());

    let todo = || Query::kind("task").eq("status", "todo");
    let two_sprints_or_backlog = || {
        todo().any_of([
            Condition::is_in("sprint", ["S3".into(), "S4".into()]),
            Condition::empty("sprint"),
        ])
    };
    let one_query = set(ids(&s, &two_sprints_or_backlog())?);
    let both_queries = || -> Res<BTreeSet<String>> {
        let mut merged = set(ids(&s, &todo().is_in("sprint", ["S3".into(), "S4".into()]))?);
        merged.extend(set(ids(&s, &todo().empty("sprint"))?));
        Ok(merged)
    };
    let merged = both_queries()?;
    let once = median(|| ids(&s, &two_sprints_or_backlog()).map(drop))?;
    let twice = median(|| both_queries().map(drop))?;
    println!(
        "- to do, in S3 or S4 or no sprint: {} in one query ({once:?}), {} from two queries merged ({twice:?}), the same {}",
        one_query.len(),
        merged.len(),
        one_query == merged
    );
    let counted = count(&s, &two_sprints_or_backlog())?;
    let counting = median(|| count(&s, &two_sprints_or_backlog()).map(drop))?;
    let counting_two = median(|| {
        count(&s, &todo().is_in("sprint", ["S3".into(), "S4".into()]))?;
        count(&s, &todo().empty("sprint")).map(drop)
    })?;
    println!("- counted: {counted} in {counting:?}; two counts added: {counting_two:?}");
    let page = s.items().list(&two_sprints_or_backlog().limit(50))?;
    let paging = median(|| s.items().list(&two_sprints_or_backlog().limit(50)).map(drop).map_err(Into::into))?;
    println!("- its first page of 50: {} in {paging:?}", page.entries.len());

    let across = set(ids(
        &s,
        &Query::kind("task").any_of([Condition::eq("priority", "P0"), Condition::eq("sprint", "S1")]),
    )?);
    let mut by_hand = set(ids(&s, &Query::kind("task").eq("priority", "P0"))?);
    by_hand.extend(set(ids(&s, &Query::kind("task").eq("sprint", "S1"))?));
    println!(
        "- P0 or in S1, two fields: {} items, each once, as two queries merged give {}",
        across.len(),
        across == by_hand
    );

    let both = set(ids(
        &s,
        &Query::kind("task")
            .any_of([Condition::eq("priority", "P0"), Condition::eq("priority", "P1")])
            .any_of([Condition::eq("sprint", "S2"), Condition::empty("sprint")]),
    )?);
    let p01: BTreeSet<String> = set(ids(&s, &Query::kind("task").is_in("priority", ["P0".into(), "P1".into()]))?);
    let mut s2_or_none = set(ids(&s, &Query::kind("task").eq("sprint", "S2"))?);
    s2_or_none.extend(set(ids(&s, &Query::kind("task").empty("sprint"))?));
    let expected: BTreeSet<String> = p01.intersection(&s2_or_none).cloned().collect();
    println!("- two any_of together are both required: {} items, as expected {}", both.len(), both == expected);

    let with_null = set(ids(&s, &todo().is_in("sprint", ["S3".into(), "S4".into(), sidedb::Scalar::Null]))?);
    let null_asking = median(|| ids(&s, &todo().is_in("sprint", ["S3".into(), "S4".into(), sidedb::Scalar::Null])).map(drop))?;
    println!(
        "- atm's way today, is_in with Null for none: {} items ({null_asking:?}), the same as the any_of {}",
        with_null.len(),
        with_null == one_query
    );

    let nothing = count(&s, &Query::kind("task").any_of(Vec::<Condition>::new()))?;
    println!("- an any_of of no conditions: {nothing} items");
    let unindexed = count(
        &s,
        &Query::kind("task").any_of([Condition::eq("sprint", "S1"), Condition::eq("labels", "ux")]),
    )?;
    let s1 = count(&s, &Query::kind("task").eq("sprint", "S1"))?;
    println!("- with a condition on labels, which tasks don't index: {unindexed} against S1's {s1}");
    Ok(())
}
