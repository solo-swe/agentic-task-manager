//! ATM-1065: a throwaway spike. Does Loro carry the item store (docs/git-ref-store-design.md)?
//! Part 1 checks the five behaviors the design needs; part 2 measures 10k items with a SQLite index.

use loro::{
    ExportMode, JsonMapOp, JsonOpContent, LoroDoc, LoroValue, ValueOrContainer, VersionVector,
};
use rusqlite::{params, Connection};
use std::collections::BTreeMap;
use std::time::Instant;

fn main() {
    println!("loro {}", loro::LORO_VERSION);
    let mut failed = 0;
    for (name, check) in [
        ("concurrent writes found", concurrent_writes as fn() -> Result<String, String>),
        ("text merged", text_merged),
        ("deletion merged", deletion_merged),
        ("shallow snapshot, then sync", shallow_snapshot),
        ("corrupt blob refused", corrupt_blob),
    ] {
        match check() {
            Ok(detail) => println!("PASS  {name}: {detail}"),
            Err(why) => {
                failed += 1;
                println!("FAIL  {name}: {why}")
            }
        }
    }
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(10_000);
    measure(n);
    std::process::exit(if failed == 0 { 0 } else { 1 });
}

// ---------- an item: a Loro document with a `fields` map and a `description` text ----------

fn new_item(peer: u64, title: &str, status: &str, description: &str) -> LoroDoc {
    let doc = LoroDoc::new();
    doc.set_peer_id(peer).unwrap();
    let fields = doc.get_map("fields");
    fields.insert("kind", "task").unwrap();
    fields.insert("title", title).unwrap();
    fields.insert("status", status).unwrap();
    doc.get_text("description").insert(0, description).unwrap();
    doc.commit();
    doc
}

/// A replica of `doc` on another peer, from its snapshot
fn replica(doc: &LoroDoc, peer: u64) -> LoroDoc {
    let copy = LoroDoc::new();
    copy.import(&doc.export(ExportMode::snapshot()).unwrap()).unwrap();
    copy.set_peer_id(peer).unwrap();
    copy
}

fn field(doc: &LoroDoc, key: &str) -> Option<LoroValue> {
    match doc.get_map("fields").get(key) {
        Some(ValueOrContainer::Value(v)) => Some(v),
        _ => None,
    }
}

/// Every (container, map key) the changes in `end` but not in `start` wrote, with the value written (None: deleted)
fn map_writes(doc: &LoroDoc, start: &VersionVector, end: &VersionVector) -> BTreeMap<(String, String), Option<LoroValue>> {
    let mut writes = BTreeMap::new();
    let json = doc.export_json_updates_without_peer_compression(start, end).unwrap();
    for change in json.changes {
        for op in change.ops {
            if let JsonOpContent::Map(map_op) = op.content {
                let (key, value) = match map_op {
                    JsonMapOp::Insert { key, value } => (key, Some(value)),
                    JsonMapOp::Delete { key } => (key, None),
                };
                writes.insert((op.container.to_string(), key), value);
            }
        }
    }
    writes
}

/// A concurrent write the sync found: a key both sides wrote since they last agreed
#[derive(Debug)]
struct ConcurrentWrite {
    container: String,
    key: String,
    ours: Option<LoroValue>,
    theirs: Option<LoroValue>,
    kept: Option<LoroValue>,
}

/// Both ways: `a` takes `b`'s changes and `b` takes `a`'s, then the concurrent writes, as §3.3 finds them
fn sync(a: &LoroDoc, b: &LoroDoc) -> Vec<ConcurrentWrite> {
    let (before_a, before_b) = (a.oplog_vv(), b.oplog_vv());
    a.import(&b.export(ExportMode::updates(&before_a)).unwrap()).unwrap();
    b.import(&a.export(ExportMode::updates(&before_b)).unwrap()).unwrap();
    let ours = map_writes(a, &before_b, &before_a);
    let theirs = map_writes(a, &before_a, &before_b);
    ours.iter()
        .filter_map(|((container, key), our)| {
            let their = theirs.get(&(container.clone(), key.clone()))?;
            Some(ConcurrentWrite {
                container: container.clone(),
                key: key.clone(),
                ours: our.clone(),
                theirs: their.clone(),
                kept: field(a, key),
            })
        })
        .collect()
}

// ---------- part 1: what the design needs ----------

fn concurrent_writes() -> Result<String, String> {
    let a = new_item(1, "Sign-in page", "todo", "");
    let b = replica(&a, 2);
    // Both set status; only a sets title, only b sets priority: one concurrent write, two clean ones
    a.get_map("fields").insert("status", "in_progress").unwrap();
    a.get_map("fields").insert("title", "The sign-in page").unwrap();
    a.commit();
    b.get_map("fields").insert("status", "done").unwrap();
    b.get_map("fields").insert("priority", "P1").unwrap();
    b.commit();
    let found = sync(&a, &b);
    if a.get_deep_value() != b.get_deep_value() {
        return Err("the replicas didn't converge".into());
    }
    let keys: Vec<_> = found.iter().map(|w| w.key.as_str()).collect();
    if keys != ["status"] {
        return Err(format!("expected only status, found {found:?}"));
    }
    let w = &found[0];
    let kept_is_one = w.kept == w.ours || w.kept == w.theirs;
    let editor = a.get_map("fields").get_last_editor("status");
    // Which side wins at the same Lamport time: the same edits with the peers swapped
    let e = new_item(2, "Sign-in page", "todo", "");
    let f = replica(&e, 1);
    e.get_map("fields").insert("status", "in_progress").unwrap();
    e.commit();
    f.get_map("fields").insert("status", "done").unwrap();
    f.commit();
    let swapped = sync(&e, &f);
    let tie = format!("with the peers swapped, kept {:?}", swapped.first().and_then(|w| w.kept.clone()));
    // A write of the same value on both sides is no write at all (Loro records none): checked too
    let c = replica(&a, 3);
    let d = replica(&a, 4);
    let same = w.kept.clone().unwrap();
    c.get_map("fields").insert("status", same.clone()).unwrap();
    c.commit();
    d.get_map("fields").insert("status", same).unwrap();
    d.commit();
    let none_found = sync(&c, &d).is_empty();
    // And after a sync, nothing is concurrent any more
    a.get_map("fields").insert("status", "todo").unwrap();
    a.commit();
    let after = sync(&a, &b);
    if !kept_is_one || !none_found || !after.is_empty() {
        return Err(format!("kept one side: {kept_is_one}; same value found none: {none_found}; after: {after:?}"));
    }
    Ok(format!(
        "status in {}: ours (peer 1) {:?}, theirs (peer 2) {:?}, kept {:?} (last editor peer {:?}); {tie}; title and priority clean; a same-value write and a later one not reported",
        w.container,
        w.ours,
        w.theirs,
        w.kept,
        editor
    ))
}

fn text_merged() -> Result<String, String> {
    let a = new_item(1, "T", "todo", "The page signs people in.");
    let b = replica(&a, 2);
    a.get_text("description").insert(0, "Design: ").unwrap();
    a.commit();
    let t = b.get_text("description");
    t.insert(t.len_unicode(), " With a password.").unwrap();
    b.commit();
    let found = sync(&a, &b);
    let (ta, tb) = (a.get_text("description").to_string(), b.get_text("description").to_string());
    if ta != tb || ta != "Design: The page signs people in. With a password." || !found.is_empty() {
        return Err(format!("a {ta:?}, b {tb:?}, concurrent {found:?}"));
    }
    Ok(format!("{ta:?}, no concurrent write reported for text"))
}

fn deletion_merged() -> Result<String, String> {
    let a = new_item(1, "T", "todo", "Old text.");
    let b = replica(&a, 2);
    a.get_map("fields").insert("deleted", true).unwrap();
    a.commit();
    b.get_map("fields").insert("title", "Renamed").unwrap();
    b.get_text("description").insert(0, "New. ").unwrap();
    b.commit();
    let found = sync(&a, &b);
    let deleted = field(&a, "deleted") == Some(LoroValue::from(true));
    let edit_kept = field(&a, "title") == Some(LoroValue::from("Renamed"))
        && a.get_text("description").to_string() == "New. Old text.";
    if !deleted || !edit_kept || !found.is_empty() || a.get_deep_value() != b.get_deep_value() {
        return Err(format!("deleted {deleted}, edit kept {edit_kept}, concurrent {found:?}"));
    }
    Ok("the tombstone and the other side's edit both kept; nothing concurrent (different fields)".into())
}

fn shallow_snapshot() -> Result<String, String> {
    let a = new_item(1, "T", "todo", "");
    // A long history: 2,000 edits
    for i in 0..2000 {
        a.get_text("description").insert(0, &format!("{} ", i % 10)).unwrap();
        a.get_map("fields").insert("n", i as i64).unwrap();
        a.commit();
    }
    let b = replica(&a, 2);
    let full = a.export(ExportMode::snapshot()).unwrap().len();
    // Trimmed behind every replica's version: both are at a's frontiers now
    let f = a.oplog_frontiers();
    let shallow = a.export(ExportMode::shallow_snapshot(&f)).unwrap();
    let c = LoroDoc::new();
    c.import(&shallow).map_err(|e| format!("importing the shallow snapshot: {e}"))?;
    c.set_peer_id(3).unwrap();
    let is_shallow = c.is_shallow();
    // Edits after it, on all three, sync with c both ways
    a.get_map("fields").insert("status", "in_progress").unwrap();
    a.commit();
    b.get_text("description").insert(0, "B ").unwrap();
    b.commit();
    c.get_map("fields").insert("priority", "P0").unwrap();
    c.commit();
    sync(&a, &c);
    sync(&b, &c);
    sync(&a, &b);
    if a.get_deep_value() != c.get_deep_value() || b.get_deep_value() != c.get_deep_value() {
        return Err("the replicas didn't converge after the shallow snapshot".into());
    }
    // The catch (§4.2): edits anchored before the trim. d forks a's state from before f's last 500 changes...
    let old = LoroDoc::new();
    old.import(&a.export(ExportMode::updates_till(&{
        let mut vv = VersionVector::new();
        vv.insert(1, 1000);
        vv
    })).unwrap()).unwrap();
    old.set_peer_id(4).unwrap();
    old.get_map("fields").insert("status", "blocked").unwrap();
    old.commit();
    let stale = old.export(ExportMode::updates(&VersionVector::new())).unwrap();
    let before = c.get_deep_value();
    let refused = c.import(&stale);
    let unchanged = c.get_deep_value() == before;
    Ok(format!(
        "full snapshot {full} B, shallow {} B; c.is_shallow() = {is_shallow}; a, b and c converge after it; an edit anchored before the trim: {} (c unchanged: {unchanged})",
        shallow.len(),
        match refused {
            Ok(status) => format!("accepted, pending {:?}", status.pending.is_some()),
            Err(e) => format!("refused, {e}"),
        }
    ))
}

fn corrupt_blob() -> Result<String, String> {
    let a = new_item(1, "T", "todo", "Some text to carry.");
    let b = replica(&a, 2);
    b.get_map("fields").insert("status", "done").unwrap();
    b.commit();
    let good = b.export(ExportMode::updates(&a.oplog_vv())).unwrap();
    let mut results = Vec::new();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("one byte flipped in the middle", {
            let mut bad = good.clone();
            let mid = bad.len() / 2;
            bad[mid] ^= 0xff;
            bad
        }),
        ("cut in half", good[..good.len() / 2].to_vec()),
        ("garbage", vec![0x6c, 0x6f, 0x72, 0x6f, 1, 2, 3, 4, 5, 6, 7, 8]),
        ("empty", vec![]),
    ];
    for (name, bad) in cases {
        let before = (a.get_deep_value(), a.oplog_vv());
        let meta = LoroDoc::decode_import_blob_meta(&bad, true);
        let imported = a.import(&bad);
        let after = (a.get_deep_value(), a.oplog_vv());
        if imported.is_ok() || before != after {
            return Err(format!("{name}: import {:?}, unchanged {}", imported.map(|s| s.pending.is_some()), before == after));
        }
        results.push(format!("{name}: meta check {}, import refused, unchanged", if meta.is_err() { "refused" } else { "passed" }));
    }
    a.import(&good).map_err(|e| format!("the good blob after them: {e}"))?;
    if field(&a, "status") != Some(LoroValue::from("done")) {
        return Err("the good blob didn't apply after the bad ones".into());
    }
    results.push("the good blob still applies".into());
    Ok(results.join("; "))
}

// ---------- part 2: 10k items ----------

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[(self.next() as usize) % from.len()]
    }
}

const WORDS: &[&str] = &[
    "the", "page", "sign", "review", "sprint", "task", "agent", "commit", "branch", "merge", "status", "claim", "remote",
    "project", "dashboard", "timeline", "document", "render", "window", "server", "index", "query", "search", "build",
    "release", "test", "suite", "cache", "loro", "store", "item", "field", "link", "history", "snapshot", "replica",
];
const STATUSES: &[&str] = &["todo", "in_progress", "in_review", "blocked", "done", "done", "done", "done"];
const SPRINTS: &[&str] = &["S1", "S2", "S3", "S4", "S5", "S6", "S7", "S8", "S9", "S10"];

fn ms(t: Instant) -> String {
    format!("{:.1} ms", t.elapsed().as_secs_f64() * 1000.0)
}

fn measure(n: usize) {
    println!("\n{n} items");
    let dir = std::env::temp_dir().join(format!("loro-spike-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("items.sqlite");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "PRAGMA journal_mode = WAL;
         CREATE TABLE items (id INTEGER PRIMARY KEY, snapshot BLOB NOT NULL, version BLOB NOT NULL);
         CREATE TABLE fields (id INTEGER PRIMARY KEY, kind TEXT, status TEXT, sprint TEXT, deleted INTEGER);
         CREATE INDEX fields_status_sprint ON fields (status, sprint);
         CREATE VIRTUAL TABLE search USING fts5 (title, description);",
    )
    .unwrap();

    let mut rng = Rng(7);
    let t = Instant::now();
    let mut docs = Vec::with_capacity(n);
    for i in 0..n {
        let title: Vec<_> = (0..6).map(|_| rng.pick(WORDS)).collect();
        let description: Vec<_> = (0..80).map(|_| rng.pick(WORDS)).collect();
        let doc = new_item(1, &title.join(" "), rng.pick(STATUSES), &description.join(" "));
        doc.get_map("fields").insert("sprint", rng.pick(SPRINTS)).unwrap();
        // A few edits each, as a task's life has
        for status in ["in_progress", "in_review"] {
            doc.get_map("fields").insert("status", status).unwrap();
            doc.commit();
        }
        doc.get_map("fields").insert("status", rng.pick(STATUSES)).unwrap();
        doc.commit();
        docs.push((i as i64, doc));
    }
    println!("create {n} documents: {}", ms(t));

    let t = Instant::now();
    let mut snapshot_bytes = 0;
    {
        let tx = db.unchecked_transaction().unwrap();
        for (id, doc) in &docs {
            let snapshot = doc.export(ExportMode::snapshot()).unwrap();
            snapshot_bytes += snapshot.len();
            tx.execute("INSERT INTO items VALUES (?1, ?2, ?3)", params![id, snapshot, doc.oplog_vv().encode()]).unwrap();
            index(&tx, *id, doc);
        }
        tx.commit().unwrap();
    }
    println!("write snapshots and index, one transaction: {}", ms(t));
    db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    println!(
        "sizes: snapshots {:.1} MB in all ({} B each on average); the SQLite file {:.1} MB",
        snapshot_bytes as f64 / 1e6,
        snapshot_bytes / n,
        std::fs::metadata(&path).unwrap().len() as f64 / 1e6
    );

    let t = Instant::now();
    let mut loaded = 0;
    {
        let mut stmt = db.prepare("SELECT snapshot FROM items").unwrap();
        let mut rows = stmt.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let bytes: Vec<u8> = row.get(0).unwrap();
            let doc = LoroDoc::new();
            doc.import(&bytes).unwrap();
            loaded += 1;
        }
    }
    println!("load all {loaded} documents from SQLite: {}", ms(t));
    let t = Instant::now();
    let bytes: Vec<u8> = db.query_row("SELECT snapshot FROM items WHERE id = ?1", [n as i64 / 2], |r| r.get(0)).unwrap();
    let one = LoroDoc::new();
    one.import(&bytes).unwrap();
    let _ = one.get_deep_value();
    println!("load one document: {}", ms(t));

    let t = Instant::now();
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM fields WHERE kind = 'task' AND status IN ('todo', 'in_progress') AND sprint = 'S3' AND deleted = 0",
            [],
            |r| r.get(0),
        )
        .unwrap();
    println!("query by field (todo or in progress in S3): {count} items, {}", ms(t));
    let t = Instant::now();
    let found: i64 = db
        .query_row("SELECT count(*) FROM search WHERE search MATCH 'loro AND replica'", [], |r| r.get(0))
        .unwrap();
    println!("full-text query (loro AND replica): {found} items, {}", ms(t));

    // Sync: a replica of every item on another peer; 20 items changed on each side; then a sync that finds the
    // changed items by their stored versions, exchanges only their updates, and reindexes them
    let replica_docs: Vec<_> = docs.iter().map(|(_, d)| replica(d, 2)).collect();
    let their_versions: Vec<Vec<u8>> = replica_docs.iter().map(|d| d.oplog_vv().encode()).collect();
    // 20 items changed here, 20 there, 5 of them on both sides: the same field, so 5 concurrent writes
    for k in 0..20 {
        let i = (k * 487) % n;
        docs[i].1.get_map("fields").insert("sprint", format!("here-{k}")).unwrap();
        docs[i].1.commit();
        let j = if k < 5 { i } else { (k * 911 + 3) % n };
        replica_docs[j].get_map("fields").insert("sprint", format!("there-{k}")).unwrap();
        replica_docs[j].get_text("description").insert(0, "Remote edit. ").unwrap();
        replica_docs[j].commit();
    }
    let t = Instant::now();
    let mut exchanged = (0, 0);
    let mut concurrent = 0;
    let tx = db.unchecked_transaction().unwrap();
    for (i, (id, doc)) in docs.iter().enumerate() {
        let theirs_before = VersionVector::decode(&their_versions[i]).unwrap();
        let theirs_now = replica_docs[i].oplog_vv();
        let ours = doc.oplog_vv();
        let we_have_new = !theirs_before.includes_vv(&ours);
        let they_have_new = theirs_now != theirs_before;
        if !we_have_new && !they_have_new {
            continue;
        }
        concurrent += sync(doc, &replica_docs[i]).len();
        if we_have_new {
            exchanged.0 += 1;
        }
        if they_have_new {
            exchanged.1 += 1;
        }
        tx.execute(
            "UPDATE items SET snapshot = ?2, version = ?3 WHERE id = ?1",
            params![id, doc.export(ExportMode::snapshot()).unwrap(), doc.oplog_vv().encode()],
        )
        .unwrap();
        tx.execute("DELETE FROM fields WHERE id = ?1", [id]).unwrap();
        tx.execute("DELETE FROM search WHERE rowid = ?1", [id]).unwrap();
        index(&tx, *id, doc);
    }
    tx.commit().unwrap();
    println!(
        "sync {n} items, {} changed here and {} there: {} ({concurrent} concurrent writes)",
        exchanged.0,
        exchanged.1,
        ms(t)
    );
    std::fs::remove_dir_all(&dir).ok();
}

fn index(tx: &rusqlite::Transaction, id: i64, doc: &LoroDoc) {
    let text = |key: &str| match field(doc, key) {
        Some(LoroValue::String(s)) => s.to_string(),
        _ => String::new(),
    };
    let deleted = field(doc, "deleted") == Some(LoroValue::from(true));
    tx.execute(
        "INSERT INTO fields VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, text("kind"), text("status"), text("sprint"), deleted as i64],
    )
    .unwrap();
    tx.execute(
        "INSERT INTO search (rowid, title, description) VALUES (?1, ?2, ?3)",
        params![id, text("title"), doc.get_text("description").to_string()],
    )
    .unwrap();
}
