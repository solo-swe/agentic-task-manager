use std::collections::{HashMap, HashSet};

use atm_common::ids::{KEYS_FORMAT, suggested_key, valid_project_key};
use atm_common::sha256::sha256;
use serde_json::{Map, Value, json};

/// What the migration did, for `atm db migrate` to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeysReport {
    /// The project's key (`meta.key`) the tasks' keys start with.
    pub key: String,
    /// The old IDs' prefix kept in `meta.key_history` (`T`), if they had one in the `PREFIX-NUMBER` form.
    pub old_prefix: Option<String>,
    /// How many working tasks, and archived ones, it gave a UUID and a number.
    pub tasks: usize,
    /// How many archived ones.
    pub archived: usize,
    /// Old IDs that didn't fit the file's prefix (or took a number another had), and the number each got; they keep
    /// their old ID as an alias.
    pub renumbered: Vec<(String, u64)>,
}

/// The UUID a task with this old ID gets in this project: the same in every clone (see the module's doc).
#[must_use]
pub fn migrated_uuid(project: &str, old_id: &str) -> String {
    let digest = sha256(format!("atm task keys migration\0{project}\0{old_id}").as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    uuid::Builder::from_custom_bytes(bytes)
        .into_uuid()
        .hyphenated()
        .to_string()
}

fn split(id: &str) -> Option<(&str, u64)> {
    let (prefix, number) = id.split_at(id.trim_end_matches(|c: char| c.is_ascii_digit()).len());
    Some((prefix, number.parse().ok()?))
}

fn tasks_of(document: &mut Value) -> Vec<&mut Map<String, Value>> {
    document
        .get_mut("tasks")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object_mut)
        .collect()
}

fn old_ids(document: &Value) -> Vec<String> {
    document["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.get("id").and_then(Value::as_str))
        .map(String::from)
        .collect()
}

fn common_prefix(ids: &[String]) -> Option<String> {
    let mut counts: HashMap<&str, (usize, usize)> = HashMap::new();
    for (i, id) in ids.iter().enumerate() {
        if let Some((prefix, _)) = split(id) {
            let entry = counts.entry(prefix).or_insert((0, 0));
            entry.0 += 1;
            entry.1 = i;
        }
    }
    counts
        .into_iter()
        .max_by_key(|(_, (count, last))| (*count, *last))
        .map(|(prefix, _)| prefix.to_string())
}

fn rewrite_list(value: &mut Value, map: &HashMap<String, String>) {
    for item in value.as_array_mut().into_iter().flatten() {
        if let Some(uuid) = item.as_str().and_then(|s| map.get(s)) {
            *item = json!(uuid);
        }
    }
}

fn rekeyed(
    task: &Map<String, Value>,
    uuid: &str,
    number: u64,
    alias: Option<&str>,
) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("id".into(), json!(uuid));
    out.insert("number".into(), json!(number));
    let mut aliases: Vec<Value> = task
        .get("aliases")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if let Some(alias) = alias
        && !aliases.iter().any(|a| a == alias)
    {
        aliases.push(json!(alias));
    }
    if !aliases.is_empty() {
        out.insert("aliases".into(), Value::Array(aliases));
    }
    for (k, v) in task {
        if !matches!(k.as_str(), "id" | "number" | "key_final" | "aliases") {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

type Numbering = (Vec<(u64, bool)>, Vec<(String, u64)>, u64);

fn assign_numbers(
    all: &[String],
    prefix: Option<&str>,
    has_history: bool,
    given: u64,
) -> Numbering {
    let mut own: Vec<Option<u64>> = Vec::with_capacity(all.len());
    let mut taken: HashSet<u64> = HashSet::new();
    for id in all {
        let n = split(id)
            .filter(|(p, n)| Some(*p) == prefix && *n >= 1 && !taken.contains(n))
            .map(|(_, n)| n);
        if let Some(n) = n {
            taken.insert(n);
        }
        own.push(n);
    }
    let mut next = (taken.iter().max().copied().unwrap_or(0) + 1).max(given);
    let mut renumbered = Vec::new();
    let numbers = all
        .iter()
        .zip(own)
        .map(|(id, own)| {
            own.map_or_else(
                || {
                    let n = next;
                    next += 1;
                    renumbered.push((id.clone(), n));
                    (n, true)
                },
                |n| (n, !has_history),
            )
        })
        .collect();
    (numbers, renumbered, next)
}

fn rewrite_reports(document: &mut Value, map: &HashMap<String, String>) {
    if let Some(sprints) = document
        .get_mut("meta")
        .and_then(|m| m.get_mut("sprints"))
        .and_then(Value::as_array_mut)
    {
        for report in sprints.iter_mut().filter_map(|s| s.get_mut("report")) {
            for list in ["done", "carried"] {
                if let Some(v) = report.get_mut(list) {
                    rewrite_list(v, map);
                }
            }
        }
    }
}

fn rewrite_claims(claims: &mut Map<String, Value>, map: &HashMap<String, String>) {
    for section in ["claims", "completed", "waiting", "resolved"] {
        let Some(entries) = claims.get_mut(section).and_then(Value::as_object_mut) else {
            continue;
        };
        let old: Vec<(String, Value)> = std::mem::take(entries).into_iter().collect();
        for (k, mut v) in old {
            if let Some(uuid) = v
                .get("task")
                .and_then(Value::as_str)
                .and_then(|t| map.get(t))
            {
                v["task"] = json!(uuid);
            }
            let k = map.get(&k).cloned().unwrap_or(k);
            entries.insert(k, v);
        }
    }
}

fn keyed_meta(meta: &mut Map<String, Value>, key: &str, old_prefix: Option<&str>, next: u64) {
    meta.shift_remove("next_id");
    meta.insert("format".into(), json!(KEYS_FORMAT));
    meta.insert("key".into(), json!(key));
    let mut history: Vec<Value> = meta
        .get("key_history")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if let Some(p) = old_prefix
        && !p.eq_ignore_ascii_case(key)
        && !history
            .iter()
            .any(|h| h.as_str().is_some_and(|h| h.eq_ignore_ascii_case(p)))
    {
        history.push(json!(p));
    }
    if history.is_empty() {
        meta.shift_remove("key_history");
    } else {
        meta.insert("key_history".into(), Value::Array(history));
    }
    meta.insert("next_number".into(), json!(next));
}

fn rekey_tasks(
    documents: [&mut Value; 2],
    numbers: &[(u64, bool)],
    map: &HashMap<String, String>,
    project: &str,
) -> usize {
    let mut used: HashSet<String> = HashSet::new();
    let mut i = 0;
    for doc in documents {
        for task in tasks_of(doc) {
            let id = task
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let (number, alias) = numbers[i];
            i += 1;
            let mut uuid = map[&id].clone();
            if !used.insert(uuid.clone()) {
                uuid = migrated_uuid(project, &format!("{id}\0{number}"));
                used.insert(uuid.clone());
            }
            let mut new = rekeyed(task, &uuid, number, alias.then_some(id.as_str()));
            for field in ["dependencies", "related"] {
                if let Some(v) = new.get_mut(field) {
                    rewrite_list(v, map);
                }
            }
            if let Some(uuid) = new
                .get("duplicate_of")
                .and_then(Value::as_str)
                .and_then(|d| map.get(d))
            {
                new.insert("duplicate_of".into(), json!(uuid));
            }
            *task = new;
        }
    }
    i
}

/// Turn a format-1 task file, its archive and the claims store into format 2 (ADR-007 §6): every task (working, then
/// archived) gets its UUID and a number (its ID's digits when the ID has the file's prefix and the number is free,
/// else the next free number, with its old ID kept as an alias), every task is final (they are on the base branch, or
/// on branches made from it, which migrate to the same), references become UUIDs (`dependencies`, `related`,
/// `duplicate_of`, the sprints' reports, the claims' keys and their `task`), and `meta` gets `format`, `key` (kept if
/// the file names a valid one), `key_history` and `next_number` (`next_id` goes). None, changing nothing, for a file
/// that isn't format 1.
pub fn to_keys_format(
    document: &mut Value,
    archive: &mut Value,
    claims: &mut Map<String, Value>,
) -> Option<KeysReport> {
    if crate::jsongit::stored::file_format(document) != Some(atm_common::ids::LEGACY_FORMAT) {
        return None;
    }
    let meta = document
        .get("meta")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let project = meta
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let working_ids = old_ids(document);
    let archived_ids = old_ids(archive);
    let all: Vec<String> = working_ids.iter().chain(&archived_ids).cloned().collect();
    let prefix = common_prefix(&all);
    let old_prefix = prefix
        .as_deref()
        .and_then(|p| p.strip_suffix('-'))
        .filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric()))
        .map(String::from);
    let key = meta
        .get("key")
        .and_then(Value::as_str)
        .filter(|k| valid_project_key(k))
        .map_or_else(
            || {
                suggested_key(
                    meta.get("project")
                        .and_then(Value::as_str)
                        .unwrap_or_default(),
                    old_prefix.as_deref(),
                )
            },
            String::from,
        );
    let (numbers, renumbered, next) = assign_numbers(
        &all,
        prefix.as_deref(),
        old_prefix.is_some(),
        meta.get("next_id").and_then(Value::as_u64).unwrap_or(0),
    );
    let map: HashMap<String, String> = all
        .iter()
        .map(|id| (id.clone(), migrated_uuid(&project, id)))
        .collect();
    let total = rekey_tasks([&mut *document, &mut *archive], &numbers, &map, &project);
    rewrite_reports(document, &map);
    rewrite_claims(claims, &map);
    if !document.get("meta").is_some_and(Value::is_object) {
        document["meta"] = json!({});
    }
    if let Some(meta) = document["meta"].as_object_mut() {
        keyed_meta(meta, &key, old_prefix.as_deref(), next);
    }
    if archive
        .get("tasks")
        .and_then(Value::as_array)
        .is_some_and(|t| !t.is_empty())
    {
        if !archive.get("meta").is_some_and(Value::is_object) {
            archive["meta"] = json!({});
        }
        archive["meta"]["format"] = json!(KEYS_FORMAT);
    }
    Some(KeysReport {
        key,
        old_prefix,
        tasks: total,
        archived: archived_ids.len(),
        renumbered,
    })
}

#[cfg(test)]
mod tests;
