//! Section 25: what 0.8 adds for atm: updates that name the item version they were made from (its ADR-016), what
//! ATM-1376's conflict refusals wait for, and the health checks (its ADR-017), what atm's doctor could report

use std::path::Path;
use std::str::FromStr;
use std::time::Instant;

use sidedb::{Change, Error, GitRepository, ItemVersion, Repository, RepositoryOptions};

use super::{Draft, Res, bulk_tasks, get, import, model, open, remote_and_clone, scalar_str, sync};

pub fn section(work: &Path) -> Res<()> {
    println!("\n## 25. What 0.8 adds: updates from a version, health checks");
    versions_part(work)?;
    clones_part(work)?;
    import_part(work)?;
    cost_part(work)?;
    health_part(work)?;
    Ok(())
}

fn outcome(result: sidedb::Result<ItemVersion>) -> String {
    match result {
        Ok(v) => format!("written, version {v}"),
        Err(Error::Conflict { clashes, .. }) => {
            let fields: Vec<String> = clashes.iter().map(|c| format!("{c:?}")).collect();
            format!("refused: Conflict, {} clash(es): {}", clashes.len(), fields.join("; "))
        }
        Err(Error::UnknownVersion { version, .. }) => format!("refused: UnknownVersion {version}"),
        Err(e) => format!("refused: {e}"),
    }
}

fn versions_part(work: &Path) -> Res<()> {
    println!("\n### One clone: a late update");
    let (_, c) = remote_and_clone(work, "versions.git", "versions")?;
    let s = open(&c, &model::schema())?;
    let ids = import(&s, &bulk_tasks(3, &["todo"]))?;
    let id = ids[0];
    let v1 = get(&s, id)?.version().clone();
    println!("- the version as text: {v1}, read back the same: {}", ItemVersion::from_str(&v1.to_string())? == v1);
    let items = s.items();
    let v2 = items.update(id, &v1, &Change::new().set("status", "in_progress"))?;
    println!("- an update from the latest: returns {v2}, the item's version now: {}", get(&s, id)?.version() == &v2);
    println!(
        "- from v1, another field (name): {}",
        outcome(items.update(id, &v1, &Change::new().set("name", "renamed late")))
    );
    let before = get(&s, id)?.version().clone();
    println!(
        "- from v1, name again to another value (no rule settles name): {}; name still {:?}, version unchanged {}",
        outcome(items.update(id, &v1, &Change::new().set("name", "renamed again"))),
        super::text(&s, id, "name")?,
        get(&s, id)?.version() == &before
    );
    println!(
        "- from v1, name to the value it has: {}",
        outcome(items.update(id, &v1, &Change::new().set("name", "renamed late")))
    );
    println!(
        "- from v1, status to another value (atm's resolve rule settles status): {}; status {}",
        outcome(items.update(id, &v1, &Change::new().set("status", "done"))),
        scalar_str(&s, id, "status")?
    );
    println!(
        "- from v1, a note pushed to a list: {}",
        outcome(items.update(id, &v1, &Change::new().push("notes", "late note")))
    );
    let made_up = ItemVersion::from_str("1:1")?;
    println!(
        "- a version text never written (1:1): {}",
        outcome(items.update(id, &made_up, &Change::new().set("name", "x")))
    );
    let (_, c2) = remote_and_clone(work, "versions-other.git", "versions-other")?;
    let s2 = open(&c2, &model::schema())?;
    let foreign = import(&s2, &bulk_tasks(1, &["todo"]))?;
    let foreign = get(&s2, foreign[0])?.version().clone();
    println!(
        "- a version from another database: {}",
        outcome(items.update(id, &foreign, &Change::new().set("name", "y")))
    );
    println!("- a malformed version text: {}", ItemVersion::from_str("not a version").is_err());
    Ok(())
}

fn clones_part(work: &Path) -> Res<()> {
    println!("\n### Two clones: a write that came by sync");
    let (_, a) = remote_and_clone(work, "clones.git", "clones-a")?;
    let sa = open(&a, &model::schema())?;
    let ids = import(&sa, &bulk_tasks(2, &["todo"]))?;
    sync(&sa)?;
    let b = work.join("clones-b");
    super::git(work, &["clone", "-q", &work.join("clones.git").to_string_lossy(), &b.to_string_lossy()])?;
    super::git(&b, &["config", "user.name", "Di"])?;
    super::git(&b, &["config", "user.email", "di@example.invalid"])?;
    let sb = open(&b, &model::schema())?;
    let id = ids[0];
    let read_on_a = get(&sa, id)?.version().clone();
    let on_b = get(&sb, id)?.version().clone();
    println!("- the same item read on both clones, the same version: {}", read_on_a == on_b);
    sb.items().update(id, &on_b, &Change::new().set("name", "named on b"))?;
    sync(&sb)?;
    sync(&sa)?;
    println!("- b's write pulled into a: name {:?}", super::text(&sa, id, "name")?);
    println!(
        "- a, from what it read before the pull, name to another value: {}; name {:?}",
        outcome(sa.items().update(id, &read_on_a, &Change::new().set("name", "named on a"))),
        super::text(&sa, id, "name")?
    );
    let read_on_a = get(&sa, ids[1])?.version().clone();
    let on_b = get(&sb, ids[1])?.version().clone();
    sa.items().update(ids[1], &read_on_a, &Change::new().set("name", "apart on a"))?;
    sb.items().update(ids[1], &on_b, &Change::new().set("name", "apart on b"))?;
    sync(&sa)?;
    sync(&sb)?;
    sync(&sa)?;
    println!(
        "- both wrote name apart, then synced: a {:?}, b {:?}, clashes on a {}",
        super::text(&sa, ids[1], "name")?,
        super::text(&sb, ids[1], "name")?,
        sa.clashes().list(&sidedb::ClashQuery::new())?.entries.len()
    );
    Ok(())
}

fn import_part(work: &Path) -> Res<()> {
    println!("\n### Import lines with read_at");
    let (_, c) = remote_and_clone(work, "import.git", "import")?;
    let s = open(&c, &model::schema())?;
    let ids = import(&s, &bulk_tasks(3, &["todo"]))?;
    let stale = get(&s, ids[0])?.version().to_string();
    Draft::update(ids[0]).set("name", "renamed").write(&s)?;
    let lines = format!(
        "{{\"update\":\"{}\",\"read_at\":\"{}\",\"ops\":[{{\"op\":\"set\",\"field\":\"name\",\"value\":\"stale\"}}]}}\n{{\"update\":\"{}\",\"read_at\":\"{}\",\"ops\":[{{\"op\":\"set\",\"field\":\"status\",\"value\":\"done\"}}]}}\n",
        ids[0],
        stale,
        ids[1],
        get(&s, ids[1])?.version()
    );
    let result = s.items().import(&mut lines.as_bytes());
    println!(
        "- two lines, the first stale on name: {}; the second line's item, status {}",
        match result {
            Ok(written) => format!("written, {}", written.len()),
            Err(Error::Conflict { .. }) => "refused: Conflict".to_owned(),
            Err(e) => format!("refused: {e}"),
        },
        scalar_str(&s, ids[1], "status")?
    );
    let no_read_at = format!(
        "{{\"update\":\"{}\",\"ops\":[{{\"op\":\"set\",\"field\":\"status\",\"value\":\"done\"}}]}}\n",
        ids[2]
    );
    println!(
        "- a line without read_at: {}",
        match s.items().import(&mut no_read_at.as_bytes()) {
            Ok(_) => "written".to_owned(),
            Err(e) => format!("refused: {e}"),
        }
    );
    Ok(())
}

fn cost_part(work: &Path) -> Res<()> {
    println!("\n### What an update costs at 5,000 tasks");
    let (_, c) = remote_and_clone(work, "cost.git", "cost")?;
    let s = open(&c, &model::schema())?;
    let ids = import(&s, &bulk_tasks(5_000, &["todo"]))?;
    let mut held = Vec::new();
    for id in &ids[..200] {
        held.push(get(&s, *id)?.version().clone());
    }
    let t = Instant::now();
    for (id, v) in ids[..200].iter().zip(&held) {
        s.items().update(*id, v, &Change::new().set("status", "done"))?;
    }
    println!("- from a version already held: {:?} each", t.elapsed() / 200);
    let t = Instant::now();
    for id in &ids[200..400] {
        Draft::update(*id).set("status", "done").write(&s)?;
    }
    println!("- read, then update from what was read: {:?} each", t.elapsed() / 200);
    Ok(())
}

fn health_part(work: &Path) -> Res<()> {
    println!("\n### Health checks");
    let (_, c) = remote_and_clone(work, "health.git", "health")?;
    {
        let s = open(&c, &model::schema())?;
        import(&s, &bulk_tasks(1_000, &["todo", "done"]))?;
    }
    let repo = GitRepository::open(&RepositoryOptions::new(&c))?;
    let t = Instant::now();
    let report = repo.check(model::NAME)?;
    println!(
        "- check of a sound database of 1,000 tasks: sound {}, {} findings, {} checks, in {:?}",
        report.is_sound(),
        report.findings.len(),
        report.checks.len(),
        t.elapsed()
    );
    println!("- its text:\n{report}");
    println!("- check_all: {} report(s)", repo.check_all()?.count());
    println!("- check of a database the clone doesn't have: {}", match repo.check("none") {
        Ok(r) => format!("sound {}, {} findings", r.is_sound(), r.findings.len()),
        Err(e) => format!("error: {e}"),
    });
    Ok(())
}
