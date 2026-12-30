use std::path::Path;

use atm_common::PathText;

use atm_common::home::write_text_atomic;
use atm_common::ids::{KEYS_FORMAT, task_key};
use atm_common::json_text::to_json;
use atm_common::{Collection, Error, Hlc, Progress, Result, Vocabulary};
use serde_json::{Map, Value, json};

use crate::jsongit::files::read_json;
use crate::jsongit::quoted_value;
use crate::jsongit::stored::{as_text, file_format, kind_of, vocabulary_of};

const PROGRESS_FIELDS: [&str; 21] = [
    "status",
    "updated_at",
    "started_at",
    "completed_at",
    "skipped_at",
    "last_failure",
    "agent",
    "started_by",
    "worker",
    "completed_by",
    "started_by_person",
    "completed_by_person",
    "updated_by",
    "commit",
    "review_requested_at",
    "review_state",
    "reviewed_at",
    "sprint_review",
    "waiting_on",
    "questions",
    "blocked_at",
];

fn merge_vocabulary(ours: &Value, theirs: &Value) -> Vocabulary {
    vocabulary_of(ours)
        .or_else(|_| vocabulary_of(theirs))
        .unwrap_or_default()
}

fn merge_value(
    base: Option<&Value>,
    ours: Option<&Value>,
    theirs: Option<&Value>,
) -> (Option<Value>, bool) {
    if ours == theirs || theirs == base {
        return (ours.cloned(), false);
    }
    if ours == base {
        return (theirs.cloned(), false);
    }
    (ours.cloned(), true)
}

fn text_of(value: Option<&Value>) -> String {
    value.map(as_text).unwrap_or_default()
}

fn progress_winner<'t>(
    ours: &'t Map<String, Value>,
    theirs: &'t Map<String, Value>,
    vocab: &Vocabulary,
) -> &'t Map<String, Value> {
    let rank = |task: &Map<String, Value>| Progress::of(kind_of(vocab, task.get("status")));
    let (rank_o, rank_t) = (rank(ours), rank(theirs));
    if rank_o != rank_t {
        return if rank_o > rank_t { ours } else { theirs };
    }
    if text_of(theirs.get("updated_at")) > text_of(ours.get("updated_at")) {
        theirs
    } else {
        ours
    }
}

fn list(value: Option<&Value>) -> Vec<Value> {
    value.and_then(Value::as_array).cloned().unwrap_or_default()
}

fn sorted_by(mut items: Vec<Value>, key: &str) -> Vec<Value> {
    items.sort_by_cached_key(|i| text_of(i.get(key)));
    items
}

fn merge_notes(ours: Option<&Value>, theirs: Option<&Value>) -> Value {
    let ours = list(ours);
    let mut merged = ours.clone();
    merged.extend(list(theirs).into_iter().filter(|n| !ours.contains(n)));
    Value::Array(sorted_by(merged, "at"))
}

fn merge_intervals(ours: Option<&Value>, theirs: Option<&Value>) -> Value {
    let ours = list(ours);
    let starts: Vec<Option<Value>> = ours
        .iter()
        .filter(|i| i.is_object())
        .map(|i| i.get("from").cloned())
        .collect();
    let mut merged = ours.clone();
    merged.extend(
        list(theirs)
            .into_iter()
            .filter(|i| i.is_object() && !starts.contains(&i.get("from").cloned())),
    );
    Value::Array(sorted_by(merged, "from"))
}

fn merge_history(ours: Option<&Value>, theirs: Option<&Value>) -> Value {
    let mut by_start: Vec<(Option<Value>, Value)> = Vec::new();
    for entry in list(ours)
        .into_iter()
        .chain(list(theirs))
        .filter(Value::is_object)
    {
        let start = entry.get("from").cloned();
        match by_start.iter_mut().find(|(s, _)| *s == start) {
            None => by_start.push((start, entry)),
            Some((_, known)) => {
                if entry.get("to").is_some() && known.get("to").is_none() {
                    *known = entry;
                }
            }
        }
    }
    Value::Array(sorted_by(
        by_start.into_iter().map(|(_, e)| e).collect(),
        "from",
    ))
}

fn commits_of(task: &Map<String, Value>) -> Vec<Value> {
    let commits = list(task.get("commits"));
    if commits.is_empty() {
        task.get("commit").cloned().into_iter().collect()
    } else {
        commits
    }
}

fn merge_commits(ours: &Map<String, Value>, theirs: &Map<String, Value>) -> Vec<Value> {
    let mut merged = commits_of(ours);
    for commit in commits_of(theirs) {
        if !merged.contains(&commit) {
            merged.push(commit);
        }
    }
    merged
}

fn merge_set(base: Option<&Value>, ours: Option<&Value>, theirs: Option<&Value>) -> Option<Value> {
    let (base, ours, theirs) = (list(base), list(ours), list(theirs));
    let removed: Vec<&Value> = base
        .iter()
        .filter(|v| !ours.contains(v) || !theirs.contains(v))
        .collect();
    let mut merged: Vec<Value> = ours
        .iter()
        .filter(|v| !removed.contains(v))
        .cloned()
        .collect();
    for v in theirs {
        if !removed.contains(&&v) && !merged.contains(&v) {
            merged.push(v);
        }
    }
    (!merged.is_empty()).then_some(Value::Array(merged))
}

fn clock_of(value: Option<&Value>) -> Option<Hlc> {
    value.and_then(Value::as_str).and_then(Hlc::parse)
}

fn later_clock(ours: Option<&Value>, theirs: Option<&Value>) -> Option<Value> {
    clock_of(ours)
        .max(clock_of(theirs))
        .map(|clock| Value::String(clock.to_string()))
}

fn merge_clocks(ours: Option<&Value>, theirs: Option<&Value>) -> Option<Value> {
    let fields =
        |side: Option<&Value>| side.and_then(Value::as_object).cloned().unwrap_or_default();
    let (ours, theirs) = (fields(ours), fields(theirs));
    let mut merged = Map::new();
    for field in keys_of(&Map::new(), &ours, &theirs) {
        if let Some(clock) = later_clock(ours.get(&field), theirs.get(&field)) {
            merged.insert(field, clock);
        }
    }
    (!merged.is_empty()).then_some(Value::Object(merged))
}

fn keys_of(
    base: &Map<String, Value>,
    ours: &Map<String, Value>,
    theirs: &Map<String, Value>,
) -> Vec<String> {
    let mut keys: Vec<String> = ours.keys().cloned().collect();
    keys.extend(theirs.keys().filter(|k| !ours.contains_key(*k)).cloned());
    keys.extend(
        base.keys()
            .filter(|k| !ours.contains_key(*k) && !theirs.contains_key(*k))
            .cloned(),
    );
    keys
}

fn merge_task(
    base: &Map<String, Value>,
    ours: &Map<String, Value>,
    theirs: &Map<String, Value>,
    vocab: &Vocabulary,
) -> (Map<String, Value>, Vec<String>) {
    let changed =
        |side: &Map<String, Value>| PROGRESS_FIELDS.iter().any(|f| side.get(*f) != base.get(*f));
    let progress = if !changed(theirs) {
        ours
    } else if !changed(ours) {
        theirs
    } else {
        progress_winner(ours, theirs, vocab)
    };
    let (mut merged, mut conflicts) = (Map::new(), Vec::new());
    for key in keys_of(base, ours, theirs) {
        let (b, o, t) = (base.get(&key), ours.get(&key), theirs.get(&key));
        let value = if key == "commits" {
            continue;
        } else if PROGRESS_FIELDS.contains(&key.as_str()) {
            progress.get(&key).cloned()
        } else if key == "notes" {
            Some(merge_notes(o, t))
        } else if key == "blocks" || key == "reviews" || key == "attempts" {
            Some(merge_intervals(o, t))
        } else if key == "sprint_history" {
            Some(merge_history(o, t))
        } else if key == "related" {
            merge_set(b, o, t)
        } else if key == "clocks" {
            merge_clocks(o, t)
        } else if key == "deleted" {
            later_clock(o, t)
        } else {
            let (mut value, mut conflict) = merge_value(b, o, t);
            if conflict
                && key == "phase"
                && (ours.contains_key("sprint") || theirs.contains_key("sprint"))
            {
                (value, conflict) = (None, false);
            }
            if conflict {
                conflicts.push(key.clone());
            }
            value
        };
        if let Some(value) = value {
            merged.insert(key, value);
        }
    }
    let commits = merge_commits(ours, theirs);
    if ours.contains_key("commits") || theirs.contains_key("commits") {
        if let Some(latest) = commits.last() {
            merged.insert("commit".into(), latest.clone());
        }
        merged.insert("commits".into(), Value::Array(commits));
    }
    (merged, conflicts)
}

fn state_rank(name: &str) -> Option<&'static [(&'static str, u8)]> {
    match name {
        "sprints" => Some(&[("planned", 0), ("active", 1), ("closed", 2)]),
        "releases" => Some(&[("planned", 0), ("released", 1), ("archived", 2)]),
        _ => None,
    }
}

const META_LISTS: [&str; 4] = ["sprints", "releases", "components", "deleted"];

fn item_key(name: &str, item: &Map<String, Value>) -> Value {
    match item.get("id") {
        Some(Value::String(id)) if name == "sprints" => json!(id.to_lowercase()),
        other => other.cloned().unwrap_or(Value::Null),
    }
}

fn keyed(name: &str, items: Option<&Value>) -> Vec<(Value, Map<String, Value>)> {
    let mut out: Vec<(Value, Map<String, Value>)> = Vec::new();
    for item in items
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
    {
        let key = item_key(name, item);
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1.clone_from(item),
            None => out.push((key, item.clone())),
        }
    }
    out
}

fn find<'a>(
    items: &'a [(Value, Map<String, Value>)],
    key: &Value,
) -> Option<&'a Map<String, Value>> {
    items.iter().find(|(k, _)| k == key).map(|(_, i)| i)
}

fn merge_item(
    base: &Map<String, Value>,
    ours: &Map<String, Value>,
    theirs: &Map<String, Value>,
    rank: Option<&[(&str, u8)]>,
) -> (Map<String, Value>, Vec<String>) {
    let mut winner = None;
    if let Some(rank) = rank
        && ours.get("state") != base.get("state")
        && theirs.get("state") != base.get("state")
    {
        let of = |item: &Map<String, Value>| {
            let state = item.get("state").and_then(Value::as_str);
            rank.iter()
                .find(|(s, _)| Some(*s) == state)
                .map_or(0, |(_, r)| *r)
        };
        let (o, t) = (of(ours), of(theirs));
        if o != t {
            winner = Some(if o > t { ours } else { theirs });
        }
    }
    let (mut merged, mut conflicts) = (Map::new(), Vec::new());
    for key in keys_of(base, ours, theirs) {
        let (mut value, mut conflict) =
            merge_value(base.get(&key), ours.get(&key), theirs.get(&key));
        if conflict && let Some(winner) = winner {
            (value, conflict) = (winner.get(&key).cloned(), false);
        }
        if conflict {
            conflicts.push(key.clone());
        }
        if let Some(value) = value {
            merged.insert(key, value);
        }
    }
    (merged, conflicts)
}

fn merge_items(
    name: &str,
    base: Option<&Value>,
    ours: Option<&Value>,
    theirs: Option<&Value>,
) -> (Value, Vec<String>) {
    let (b, o, t) = (keyed(name, base), keyed(name, ours), keyed(name, theirs));
    let (mut items, mut conflicts) = (Vec::new(), Vec::new());
    let id = |item: &Map<String, Value>| quoted_value(item.get("id").unwrap_or(&Value::Null));
    for (key, item) in &o {
        match (find(&b, key), find(&t, key)) {
            (None, other) => {
                if other.is_some_and(|other| other != item) {
                    conflicts.push(format!(
                        "meta.{name}: {} was added on both branches, differently",
                        id(item)
                    ));
                }
                items.push(Value::Object(item.clone()));
            }
            (Some(base_item), None) => {
                if item != base_item {
                    conflicts.push(format!(
                        "meta.{name}: {} changed on this branch, deleted on the other",
                        id(item)
                    ));
                    items.push(Value::Object(item.clone()));
                }
            }
            (Some(base_item), Some(other)) => {
                let (merged, fields) = merge_item(base_item, item, other, state_rank(name));
                items.push(Value::Object(merged));
                if !fields.is_empty() {
                    conflicts.push(format!(
                        "meta.{name}: both branches changed {} ({})",
                        id(item),
                        fields.join(", ")
                    ));
                }
            }
        }
    }
    for (key, item) in &t {
        let in_base = find(&b, key);
        if find(&o, key).is_none() && in_base.is_none_or(|base_item| item != base_item) {
            if in_base.is_some() {
                conflicts.push(format!(
                    "meta.{name}: {} deleted on this branch, changed on the other",
                    id(item)
                ));
            }
            items.push(Value::Object(item.clone()));
        }
    }
    (Value::Array(items), conflicts)
}

fn split_id(id: &str) -> Option<(&str, &str)> {
    let digits = id.len() - id.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    (digits > 0).then(|| id.split_at(id.len() - digits))
}

fn next_free_id(task_id: &str, used: &[String]) -> String {
    let Some((prefix, digits)) = split_id(task_id) else {
        let mut n = 2;
        while used.contains(&format!("{task_id}-{n}")) {
            n += 1;
        }
        return format!("{task_id}-{n}");
    };
    let highest = used
        .iter()
        .filter_map(|x| x.strip_prefix(prefix))
        .filter(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|rest| rest.parse::<u128>().ok())
        .max()
        .unwrap_or(0);
    format!("{prefix}{:0width$}", highest + 1, width = digits.len())
}

fn tasks_of(document: &Value) -> Vec<Map<String, Value>> {
    document
        .get("tasks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .cloned()
        .collect()
}

fn id_of(task: &Map<String, Value>) -> Value {
    task.get("id").cloned().unwrap_or(Value::Null)
}

fn by_id(tasks: &[Map<String, Value>]) -> Vec<(Value, &Map<String, Value>)> {
    let mut out: Vec<(Value, &Map<String, Value>)> = Vec::new();
    for task in tasks {
        let id = id_of(task);
        match out.iter_mut().find(|(k, _)| *k == id) {
            Some(slot) => slot.1 = task,
            None => out.push((id, task)),
        }
    }
    out
}

fn lookup<'a>(
    tasks: &[(Value, &'a Map<String, Value>)],
    id: &Value,
) -> Option<&'a Map<String, Value>> {
    tasks.iter().find(|(k, _)| k == id).map(|(_, t)| *t)
}

fn keys_format(document: &Value) -> bool {
    file_format(document) == Some(KEYS_FORMAT)
}

fn project_key(document: &Value) -> Option<&str> {
    document
        .get("meta")
        .and_then(|m| m.get("key"))
        .and_then(Value::as_str)
}

fn collection_of(document: &Value) -> Collection {
    document
        .get("meta")
        .and_then(|m| m.get("collection"))
        .and_then(|c| serde_json::from_value(c.clone()).ok())
        .unwrap_or(Collection::Tasks)
}

fn key_prefix(document: &Value) -> String {
    let key = project_key(document).filter(|k| !k.is_empty());
    match (key, collection_of(document).key_infix()) {
        (Some(key), Some(infix)) => format!("{key}-{infix}"),
        (Some(key), None) => key.to_owned(),
        (None, Some(infix)) => infix.to_owned(),
        (None, None) => String::new(),
    }
}

fn same_format(base: &Value, ours: &Value, theirs: &Value) -> [Value; 3] {
    let mut sides = [base.clone(), ours.clone(), theirs.clone()];
    if sides.iter().any(keys_format) {
        for side in &mut sides {
            let mut archive = json!({"tasks": []});
            let _ = super::migrate::to_keys_format(side, &mut archive, &mut Map::new());
        }
    }
    sides
}

fn newer(a: &Value, b: &Value) -> Option<bool> {
    let v7 = |t: &Value| {
        t.get("id")
            .and_then(Value::as_str)
            .filter(|id| id.len() == 36 && id.as_bytes()[14] == b'7')
            .map(str::to_ascii_lowercase)
    };
    Some(v7(a)? > v7(b)?)
}

fn renumber_clashes(
    tasks: &mut [Value],
    key: &str,
    stored_next: u64,
    on_base: &dyn Fn(&str) -> bool,
) -> (u64, Vec<(String, String)>) {
    let number = |t: &Value| t.get("number").and_then(Value::as_u64);
    let based = |t: &Value| t.get("id").and_then(Value::as_str).is_some_and(on_base);
    let mut renumbered = Vec::new();
    let mut next = tasks
        .iter()
        .filter_map(number)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
        .max(stored_next);
    let mut seen: Vec<(u64, usize)> = Vec::new();
    for i in 0..tasks.len() {
        let Some(n) = number(&tasks[i]) else {
            continue;
        };
        let Some(&(_, j)) = seen.iter().find(|(m, _)| *m == n) else {
            seen.push((n, i));
            continue;
        };
        let (a, b) = (&tasks[j], &tasks[i]);
        let mover = match (based(a), based(b)) {
            (true, false) => i,
            (false, true) => j,
            _ => match newer(a, b) {
                Some(true) => j,
                Some(false) | None => i,
            },
        };
        if mover == j
            && let Some(slot) = seen.iter_mut().find(|(m, _)| *m == n)
        {
            slot.1 = i;
        }
        let task = &mut tasks[mover];
        let old = task_key(key, n);
        let mut aliases: Vec<Value> = task
            .get("aliases")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if !aliases.iter().any(|a| a == old.as_str()) {
            aliases.push(json!(old));
        }
        task["number"] = json!(next);
        task["aliases"] = Value::Array(aliases);
        renumbered.push((old, task_key(key, next)));
        seen.push((next, mover));
        next += 1;
    }
    (next, renumbered)
}

fn tombstones(document: &Value) -> Vec<(String, Option<u64>)> {
    document
        .get("meta")
        .and_then(|m| m.get("deleted"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let id = t.get("id").and_then(Value::as_str)?.to_string();
            let number = t
                .get("key")
                .and_then(Value::as_str)
                .and_then(|k| k.rsplit_once('-'))
                .and_then(|(_, n)| n.parse().ok());
            Some((id, number))
        })
        .collect()
}

fn off_deleted_numbers(
    tasks: &mut [Value],
    deleted: &[(String, Option<u64>)],
    key: &str,
    mut next: u64,
) -> (u64, Vec<(String, String)>) {
    let mut moved = Vec::new();
    for task in tasks.iter_mut() {
        let Some(n) = task.get("number").and_then(Value::as_u64) else {
            continue;
        };
        let id = task.get("id").and_then(Value::as_str).unwrap_or_default();
        if !deleted
            .iter()
            .any(|(d, number)| *number == Some(n) && d != id)
        {
            continue;
        }
        let old = task_key(key, n);
        let mut aliases: Vec<Value> = task
            .get("aliases")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if !aliases.iter().any(|a| a == old.as_str()) {
            aliases.push(json!(old));
        }
        task["number"] = json!(next);
        task["aliases"] = Value::Array(aliases);
        moved.push((old, task_key(key, next)));
        next += 1;
    }
    (next, moved)
}

/// Merge three versions of tasks.json: the merged document, and the conflicts in words (ours was kept for each). A
/// side in the old format is migrated first when another is in the keys format ([`same_format`]); in the keys
/// format, tasks match by UUID and numbers that clash are settled ([`renumber_clashes`]).
#[must_use]
pub fn merge_task_files(base: &Value, ours: &Value, theirs: &Value) -> (Value, Vec<String>) {
    merge_task_files_with(base, ours, theirs, &|_| false)
}

/// [`merge_task_files`], with which task UUIDs are on the project's base branch (`on_base`, read from git by the
/// driver): a clash moves the task that isn't (ADR-009). What moved is kept in `meta.renumbered` (`[{from, to}]`),
/// which the next `atm db migrate` says once.
#[must_use]
pub fn merge_task_files_with(
    base: &Value,
    ours: &Value,
    theirs: &Value,
    on_base: &dyn Fn(&str) -> bool,
) -> (Value, Vec<String>) {
    let [base, ours, theirs] = same_format(base, ours, theirs);
    let (mut merged, mut conflicts) = merge_same_format(&base, &ours, &theirs);
    let deleted = tombstones(&merged);
    if !deleted.is_empty() {
        merged
            .get_mut("tasks")
            .and_then(Value::as_array_mut)
            .into_iter()
            .for_each(|tasks| {
                tasks.retain(|t| {
                    !t.get("id")
                        .and_then(Value::as_str)
                        .is_some_and(|id| deleted.iter().any(|(d, _)| d == id))
                });
            });
        conflicts.retain(|c| {
            !deleted
                .iter()
                .any(|(id, _)| c.starts_with(&format!("{id}: ")))
        });
    }
    if keys_format(&merged) || collection_of(&merged).key_infix().is_some() {
        let key = key_prefix(&merged);
        let stored = |d: &Value| {
            d.get("meta")
                .and_then(|m| m.get("next_number"))
                .and_then(Value::as_u64)
                .unwrap_or(0)
        };
        let stored_next = stored(&ours).max(stored(&theirs));
        let (next, mut moved) = merged
            .get_mut("tasks")
            .and_then(Value::as_array_mut)
            .map_or((stored_next, Vec::new()), |tasks| {
                renumber_clashes(tasks, &key, stored_next, on_base)
            });
        let (next, off_tombstones) = merged
            .get_mut("tasks")
            .and_then(Value::as_array_mut)
            .map_or((next, Vec::new()), |tasks| {
                off_deleted_numbers(tasks, &deleted, &key, next)
            });
        moved.extend(off_tombstones);
        let meta = &mut merged["meta"];
        meta["next_number"] = json!(next);
        if !moved.is_empty() {
            let mut renumbered = list(meta.get("renumbered"));
            renumbered.extend(
                moved
                    .into_iter()
                    .map(|(from, to)| json!({"from": from, "to": to})),
            );
            meta["renumbered"] = Value::Array(renumbered);
        }
    }
    (merged, conflicts)
}

#[allow(clippy::too_many_lines, reason = "one pass per side, then meta")]
fn merge_same_format(base: &Value, ours: &Value, theirs: &Value) -> (Value, Vec<String>) {
    let keyed = keys_format(ours);
    let vocab = merge_vocabulary(ours, theirs);
    let (base_list, our_list, their_list) = (tasks_of(base), tasks_of(ours), tasks_of(theirs));
    let (base_tasks, our_tasks, their_tasks) =
        (by_id(&base_list), by_id(&our_list), by_id(&their_list));
    let mut used: Vec<String> = base_tasks
        .iter()
        .chain(&our_tasks)
        .chain(&their_tasks)
        .map(|(id, _)| as_text(id))
        .collect();
    let (mut conflicts, mut merged_tasks, mut renamed, mut theirs_new) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for task in &our_list {
        let id = id_of(task);
        match (lookup(&base_tasks, &id), lookup(&their_tasks, &id)) {
            (None, _) => merged_tasks.push(Value::Object(task.clone())),
            (Some(b), None) => {
                if task != b {
                    conflicts.push(format!(
                        "{}: changed on this branch, deleted on the other",
                        as_text(&id)
                    ));
                    merged_tasks.push(Value::Object(task.clone()));
                }
            }
            (Some(b), Some(t)) => {
                let (merged, fields) = merge_task(b, task, t, &vocab);
                merged_tasks.push(Value::Object(merged));
                if !fields.is_empty() {
                    conflicts.push(format!(
                        "{}: both branches changed {}",
                        as_text(&id),
                        fields.join(", ")
                    ));
                }
            }
        }
    }
    for task in &their_list {
        let id = id_of(task);
        if let Some(b) = lookup(&base_tasks, &id) {
            if lookup(&our_tasks, &id).is_none() && task != b {
                conflicts.push(format!(
                    "{}: deleted on this branch, changed on the other",
                    as_text(&id)
                ));
                merged_tasks.push(Value::Object(task.clone()));
            }
            continue;
        }
        let mut task = task.clone();
        if let Some(ours_task) = lookup(&our_tasks, &id) {
            if *ours_task == task {
                continue;
            }
            if keyed {
                conflicts.push(format!(
                    "{}: added on both branches with different fields",
                    as_text(&id)
                ));
                continue;
            }
            let new_id = next_free_id(&as_text(&id), &used);
            used.push(new_id.clone());
            renamed.push((id.clone(), json!(new_id)));
            task.insert("id".into(), json!(new_id));
        }
        theirs_new.push(task);
    }
    for mut task in theirs_new {
        if !renamed.is_empty()
            && let Some(Value::Array(deps)) = task.get("dependencies")
        {
            let deps: Vec<Value> = deps
                .iter()
                .map(|d| {
                    renamed
                        .iter()
                        .find(|(old, _)| old == d)
                        .map_or_else(|| d.clone(), |(_, new)| new.clone())
                })
                .collect();
            task.insert("dependencies".into(), Value::Array(deps));
        }
        merged_tasks.push(Value::Object(task));
    }
    let empty = Map::new();
    let (ours_doc, theirs_doc) = (
        ours.as_object().unwrap_or(&empty),
        theirs.as_object().unwrap_or(&empty),
    );
    let mut result = Map::new();
    let mut keys: Vec<String> = ours_doc.keys().cloned().collect();
    keys.extend(
        theirs_doc
            .keys()
            .filter(|k| !ours_doc.contains_key(*k))
            .cloned(),
    );
    for key in keys {
        if key == "tasks" {
            result.insert(key, Value::Array(merged_tasks.clone()));
        } else if let (true, Some(o), Some(t)) = (
            key == "meta",
            ours_doc.get(&key).and_then(Value::as_object),
            theirs_doc.get(&key).and_then(Value::as_object),
        ) {
            let b = base
                .get(&key)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut meta = Map::new();
            let mut meta_keys: Vec<String> = o.keys().cloned().collect();
            meta_keys.extend(t.keys().filter(|k| !o.contains_key(*k)).cloned());
            let mut both = Vec::new();
            for k in meta_keys {
                let value = if META_LISTS.contains(&k.as_str()) {
                    let (value, item_conflicts) = merge_items(&k, b.get(&k), o.get(&k), t.get(&k));
                    conflicts.extend(item_conflicts);
                    Some(value)
                } else {
                    let (value, conflicted) = merge_value(b.get(&k), o.get(&k), t.get(&k));
                    if conflicted {
                        both.push(k.clone());
                    }
                    value
                };
                if let Some(value) = value {
                    meta.insert(k, value);
                }
            }
            if !both.is_empty() {
                conflicts.push(format!("meta: both branches changed {}", both.join(", ")));
            }
            if meta.contains_key("sprints") {
                meta.shift_remove("phases");
            }
            result.insert(key, Value::Object(meta));
        } else {
            let value = ours_doc
                .get(&key)
                .or_else(|| theirs_doc.get(&key))
                .cloned()
                .unwrap_or(Value::Null);
            result.insert(key, value);
        }
    }
    (Value::Object(result), conflicts)
}

/// What git's merge driver does (`atm db merge-driver %O %A %B`): merge the three versions task by task and write the
/// result over `ours`. Returns the conflicts (this branch's version was kept for each).
///
/// # Errors
/// A version that isn't task data (resolve the conflict by hand), or one that can't be written.
pub fn merge_files(base: &Path, ours: &Path, theirs: &Path) -> Result<Vec<String>> {
    merge_files_with(base, ours, theirs, &|_| false)
}

/// [`merge_files`], with which task UUIDs are on the base branch ([`merge_task_files_with`]).
///
/// # Errors
/// As [`merge_files`].
pub fn merge_files_with(
    base: &Path,
    ours: &Path,
    theirs: &Path,
    on_base: &dyn Fn(&str) -> bool,
) -> Result<Vec<String>> {
    let mut versions = [base, ours, theirs].map(read_json);
    if versions[0].is_none() && std::fs::metadata(base).is_ok_and(|m| m.len() == 0) {
        versions[0] = Some(json!({"tasks": []}));
    }
    let usable = |v: &Value| v.is_object() && v.get("tasks").is_none_or(Value::is_array);
    let [Some(b), Some(o), Some(t)] = versions.map(|v| v.filter(usable)) else {
        return Err(Error::failed(
            "tasks.json merge: one side is not valid JSON; resolve the conflict by hand",
        ));
    };
    let (merged, conflicts) = merge_task_files_with(&b, &o, &t, on_base);
    write_text_atomic(ours, &(to_json(&merged) + "\n"))
        .map_err(|e| Error::failed(format!("{}: {e}", ours.shown())))?;
    Ok(conflicts)
}

#[cfg(test)]
mod tests;
